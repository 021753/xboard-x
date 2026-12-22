//! Oracle 服务名、SID、schema 与查询。

use crate::database::connection::{db_name, host, DRIVER_CONNECT_TIMEOUT};
use crate::database::drivers::split_schema_table;
use crate::database::task::is_query_statement;
use crate::database::types::{
    empty_schema, exec_result, nullable_result, ColumnInfo, DatabaseConfig, SchemaObjects,
    SqlResult, MAX_QUERY_ROWS,
};

pub(super) fn ora_err(e: oracle::Error) -> String {
    let text = e.to_string();
    if text.contains("DPI-1047") || text.contains("Cannot locate") || text.contains("oci.dll") {
        "连接 Oracle 失败：未找到 Instant Client。请安装 64 位 Oracle Instant Client，并将其目录加入 PATH 后重试。".into()
    } else {
        format!("连接 Oracle 失败: {text}")
    }
}

fn ora_retryable(err: &str) -> bool {
    err.contains("12514") || err.contains("12505") || err.contains("12154")
}

fn ora_fatal(err: &str) -> bool {
    err.contains("DPI-1047")
        || err.contains("Cannot locate")
        || err.contains("oci.dll")
        || err.contains("01017")
        || err.contains("28000")
        || err.contains("01045")
}

fn ora_safe_token(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '#' | '$' | '.' | '-'))
}

fn ora_tns_name(cfg: &DatabaseConfig) -> Option<String> {
    cfg.service
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| db_name(cfg).map(|s| s.to_string()))
}

fn ora_is_explicit_connect_string(name: &str) -> bool {
    let t = name.trim();
    t.starts_with('(') || t.contains("://") || t.contains('/') || t.matches(':').count() >= 2
}

fn ora_connect_targets(cfg: &DatabaseConfig) -> Vec<String> {
    let host = host(cfg);
    let port = cfg.port;
    let mut targets = Vec::new();
    let mut push = |value: String| {
        if !targets.iter().any(|existing| existing == &value) {
            targets.push(value);
        }
    };

    if let Some(name) = ora_tns_name(cfg) {
        if ora_is_explicit_connect_string(&name) {
            push(name);
            return targets;
        }
        push(format!("{host}:{port}/{name}"));
        if ora_safe_token(host) && ora_safe_token(&name) {
            push(format!(
                "(DESCRIPTION=(ADDRESS=(PROTOCOL=TCP)(HOST={host})(PORT={port}))(CONNECT_DATA=(SID={name})))"
            ));
            push(format!(
                "(DESCRIPTION=(ADDRESS=(PROTOCOL=TCP)(HOST={host})(PORT={port}))(CONNECT_DATA=(SERVICE_NAME={name})))"
            ));
        }
    }

    for fallback in ["ORCL", "XEPDB1", "XE", "ORCLPDB1"] {
        push(format!("{host}:{port}/{fallback}"));
        if ora_safe_token(host) {
            push(format!(
                "(DESCRIPTION=(ADDRESS=(PROTOCOL=TCP)(HOST={host})(PORT={port}))(CONNECT_DATA=(SID={fallback})))"
            ));
        }
    }
    targets
}

pub(in crate::database) fn ora_connect(cfg: &DatabaseConfig) -> Result<oracle::Connection, String> {
    // 预探测 TCP 连通性，避免黑洞地址串行重试阻塞数分钟
    use std::net::{TcpStream, ToSocketAddrs};
    let addr_str = format!("{}:{}", host(cfg), cfg.port);
    if let Ok(mut addrs) = addr_str.to_socket_addrs() {
        if let Some(sock) = addrs.next() {
            TcpStream::connect_timeout(&sock, DRIVER_CONNECT_TIMEOUT)
                .map_err(|e| format!("连接 Oracle 网络超时或不可达 ({addr_str}): {e}"))?;
        }
    }
    let user = cfg.username.trim();
    let mut last = None;
    for connect_string in ora_connect_targets(cfg) {
        match oracle::Connection::connect(user, &cfg.password, &connect_string) {
            Ok(conn) => return Ok(conn),
            Err(e) => {
                let text = e.to_string();
                if ora_fatal(&text) {
                    return Err(ora_err(e));
                }
                last = Some(e);
                if !ora_retryable(&text) {
                    return Err(ora_err(last.take().unwrap()));
                }
            }
        }
    }
    Err(last
        .map(ora_err)
        .unwrap_or_else(|| "连接 Oracle 失败".into()))
}

pub(super) fn ora_schema(cfg: &DatabaseConfig) -> Result<SchemaObjects, String> {
    let owner = db_name(cfg)
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| cfg.username.trim().to_ascii_uppercase());
    let conn = ora_connect(cfg)?;
    let mut tables = Vec::new();
    for row in conn
        .query_as::<String>(
            "SELECT table_name FROM all_tables WHERE owner = :1 ORDER BY 1",
            &[&owner],
        )
        .map_err(ora_err)?
    {
        tables.push(row.map_err(ora_err)?);
    }
    let mut views = Vec::new();
    if let Ok(rows) = conn.query_as::<String>(
        "SELECT view_name FROM all_views WHERE owner = :1 ORDER BY 1",
        &[&owner],
    ) {
        for row in rows.flatten() {
            views.push(row);
        }
    }
    Ok(empty_schema(tables, views))
}

pub(super) fn ora_columns(cfg: &DatabaseConfig, table: &str) -> Result<Vec<ColumnInfo>, String> {
    let default_owner = db_name(cfg)
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| cfg.username.trim().to_ascii_uppercase());
    let (owner, name) = split_schema_table(&table.to_ascii_uppercase(), &default_owner);
    let conn = ora_connect(cfg)?;
    let sql = "SELECT column_name, data_type || CASE WHEN data_length IS NOT NULL THEN '(' || data_length || ')' ELSE '' END,
                      nullable, data_default, CASE WHEN EXISTS (
                        SELECT 1 FROM all_constraints pk JOIN all_cons_columns cc
                        ON pk.owner=cc.owner AND pk.constraint_name=cc.constraint_name
                        WHERE pk.constraint_type='P' AND pk.owner=c.owner AND pk.table_name=c.table_name
                        AND cc.column_name=c.column_name) THEN 'PRI' ELSE '-' END
               FROM all_tab_columns c WHERE owner = :1 AND table_name = :2 ORDER BY column_id";
    let mut cols = Vec::new();
    let rows = conn.query(sql, &[&owner, &name]).map_err(ora_err)?;
    for row in rows {
        let row = row.map_err(ora_err)?;
        let name: String = row.get(0).map_err(ora_err)?;
        let col_type: String = row.get(1).unwrap_or_default();
        let nullable: String = row.get(2).unwrap_or_else(|_| "Y".into());
        let default: Option<String> = row.get(3).ok();
        cols.push(ColumnInfo {
            collation: None,
            name,
            col_type,
            nullable: nullable.eq_ignore_ascii_case("Y"),
            key: row.get(4).map_err(ora_err)?,
            default,
            extra: None,
            comment: None,
        });
    }
    Ok(cols)
}

fn ora_cell(row: &oracle::Row, i: usize) -> Option<String> {
    if let Ok(v) = row.get::<usize, Option<String>>(i) {
        return v;
    }
    if let Ok(v) = row.get::<usize, Option<i64>>(i) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.get::<usize, Option<f64>>(i) {
        return v.map(|n| n.to_string());
    }
    Some("[unsupported]".into())
}

pub(super) fn ora_execute(
    cfg: &DatabaseConfig,
    sql: &str,
    task: &crate::database::task::QueryTask,
) -> Result<SqlResult, String> {
    let conn = ora_connect(cfg)?;
    let conn = std::sync::Arc::new(conn);
    let breaker = conn.clone();
    let _registration =
        task.register(move || breaker.break_execution().map_err(|e| e.to_string()))?;
    if is_query_statement(sql) {
        let rows = conn
            .query(sql, &[])
            .map_err(|e| format!("执行 Oracle 失败: {e}"))?;
        let mut columns = Vec::new();
        let mut data = Vec::new();
        let mut truncated = false;
        for (idx, row) in rows.enumerate() {
            if idx >= MAX_QUERY_ROWS {
                truncated = true;
                break;
            }
            let row = row.map_err(|e| format!("读取 Oracle 行失败: {e}"))?;
            if idx == 0 {
                columns = row
                    .column_info()
                    .iter()
                    .map(|c| c.name().to_string())
                    .collect();
            }
            let n = if columns.is_empty() {
                row.column_info().len()
            } else {
                columns.len()
            };
            if columns.is_empty() {
                columns = row
                    .column_info()
                    .iter()
                    .map(|c| c.name().to_string())
                    .collect();
            }
            data.push((0..n).map(|i| ora_cell(&row, i)).collect());
        }
        Ok(nullable_result(columns, data, truncated))
    } else {
        let n = conn
            .execute(sql, &[])
            .map_err(|e| format!("执行 Oracle 失败: {e}"))?
            .row_count()
            .unwrap_or(0);
        let _ = conn.commit();
        Ok(exec_result(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ora_cfg(database: &str, service: Option<&str>) -> DatabaseConfig {
        DatabaseConfig {
            host: "192.0.2.10".into(),
            port: 1521,
            username: "example_user".into(),
            password: String::new(),
            database: Some(database.into()),
            engine: Some("oracle".into()),
            service: service.map(|s| s.into()),
            tls: None,
            ssh_tunnel: None,
        }
    }

    #[test]
    fn oracle_uses_service_not_schema() {
        let targets = ora_connect_targets(&ora_cfg("EXAMPLE_SCHEMA", Some("ORCL")));
        assert!(targets.iter().any(|t| t == "192.0.2.10:1521/ORCL"));
        assert!(!targets.iter().any(|t| t.contains("EXAMPLE_SCHEMA")));
    }

    #[test]
    fn oracle_tries_sid_when_only_name_given() {
        let targets = ora_connect_targets(&ora_cfg("ORCL", None));
        assert!(targets.iter().any(|t| t == "192.0.2.10:1521/ORCL"));
        assert!(targets.iter().any(|t| t.contains("(SID=ORCL)")));
    }
}

pub(super) fn table_ddl(cfg: &DatabaseConfig, table: &str) -> Result<super::TableDdl, String> {
    let owner = db_name(cfg).unwrap_or(&cfg.username).to_ascii_uppercase();
    let (owner, name) = split_schema_table(table, &owner);
    let conn = ora_connect(cfg)?;
    let create: String = conn
        .query_row_as(
            "SELECT DBMS_METADATA.GET_DDL('TABLE',:1,:2) FROM dual",
            &[&name, &owner],
        )
        .map_err(ora_err)?;
    let mut ddl = super::TableDdl {
        create: format!("{};\n", create.trim_end_matches(';')),
        ..Default::default()
    };
    let sql = "SELECT DBMS_METADATA.GET_DDL('INDEX',i.index_name,i.owner) FROM all_indexes i
        WHERE i.table_owner=:1 AND i.table_name=:2 AND i.index_type NOT IN ('LOB','IOT - TOP')
        AND NOT EXISTS (SELECT 1 FROM all_constraints c WHERE c.index_owner=i.owner AND c.index_name=i.index_name)";
    for row in conn
        .query_as::<String>(sql, &[&owner, &name])
        .map_err(ora_err)?
    {
        ddl.after.push_str(&format!("{};\n", row.map_err(ora_err)?));
    }
    for row in conn.query_as::<String>("SELECT column_name FROM all_tab_cols WHERE owner=:1 AND table_name=:2 AND virtual_column='YES'", &[&owner,&name]).map_err(ora_err)? {
        ddl.generated.push(row.map_err(ora_err)?);
    }
    Ok(ddl)
}
