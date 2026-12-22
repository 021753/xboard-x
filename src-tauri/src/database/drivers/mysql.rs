//! MySQL 和 MariaDB 查询、元数据及脚本执行。

use crate::database::connection::get_pool;
use crate::database::task::{is_query_statement, split_sql_statements};
use crate::database::types::{
    ColumnInfo, ConnectionInfo, DatabaseConfig, SchemaObjects, SqlResult, MAX_QUERY_ROWS,
};
use mysql::{prelude::Queryable, Row, Value};

fn value_to_string(v: Value) -> String {
    match v {
        Value::NULL => "NULL".into(),
        Value::Bytes(b) => String::from_utf8_lossy(&b).into_owned(),
        Value::Int(i) => i.to_string(),
        Value::UInt(u) => u.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Double(d) => d.to_string(),
        Value::Date(y, mo, d, h, mi, s, _) => {
            format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
        }
        Value::Time(neg, days, h, mi, s, _) => {
            let sign = if neg { "-" } else { "" };
            format!("{sign}{:02}:{:02}:{:02}", days * 24 + u32::from(h), mi, s)
        }
    }
}

fn row_to_vec(row: Row) -> Vec<Option<String>> {
    row.unwrap()
        .into_iter()
        .map(|v| match v {
            Value::NULL => None,
            other => Some(value_to_string(other)),
        })
        .collect()
}

pub(in crate::database) fn mysql_connect_sync(
    cfg: &DatabaseConfig,
) -> Result<ConnectionInfo, String> {
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;
    let (major, minor, patch) = conn.server_version();
    let version = if major > 0 {
        format!("{major}.{minor}.{patch}")
    } else {
        conn.query_first::<String, _>("SELECT VERSION()")
            .ok()
            .flatten()
            .unwrap_or_else(|| "未知".into())
    };
    let databases: Vec<String> = conn
        .query("SHOW DATABASES")
        .map_err(|e| format!("获取数据库列表失败: {e}"))?;
    drop(conn);
    drop(pool);
    Ok(ConnectionInfo { version, databases })
}

pub(in crate::database) fn test_mysql_connection_sync(
    cfg: &DatabaseConfig,
) -> Result<String, String> {
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;
    let version: Option<String> = conn
        .query_first("SELECT VERSION()")
        .map_err(|e| format!("测试连接失败: {e}"))?;
    Ok(format!(
        "连接成功，MySQL 版本: {}",
        version.unwrap_or_else(|| "未知".into())
    ))
}

pub(in crate::database) fn mysql_list_databases_sync(
    cfg: &DatabaseConfig,
) -> Result<Vec<String>, String> {
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;
    let dbs: Vec<String> = conn
        .query("SHOW DATABASES")
        .map_err(|e| format!("获取数据库列表失败: {e}"))?;
    Ok(dbs)
}

pub(in crate::database) fn escape_sql_literal(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "''")
}

pub(in crate::database) fn mysql_list_tables_sync(
    cfg: &DatabaseConfig,
) -> Result<Vec<String>, String> {
    let db = cfg
        .database
        .as_ref()
        .filter(|d| !d.is_empty())
        .ok_or_else(|| "请先选择数据库".to_string())?;
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;
    let sql = format!(
        "SELECT TABLE_NAME FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{}' AND TABLE_TYPE = 'BASE TABLE' ORDER BY TABLE_NAME",
        escape_sql_literal(db)
    );
    let tables: Vec<String> = conn
        .query(sql)
        .map_err(|e| format!("获取表列表失败: {e}"))?;
    Ok(tables)
}

fn query_name_list(conn: &mut mysql::PooledConn, sql: &str) -> Result<Vec<String>, String> {
    conn.query(sql).map_err(|e| e.to_string())
}

pub(in crate::database) fn list_schema_objects_sync(
    cfg: &DatabaseConfig,
) -> Result<SchemaObjects, String> {
    let db = cfg
        .database
        .as_ref()
        .filter(|d| !d.is_empty())
        .ok_or_else(|| "请先选择数据库".to_string())?;
    let db_esc = escape_sql_literal(db);
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;

    // 合并为 1 次网络往返，大幅提升远程库展开速度；若权限受限则回退逐项查询
    let combined_sql = format!(
        "SELECT 'T' AS k, TABLE_NAME AS n FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{db_esc}' AND TABLE_TYPE = 'BASE TABLE' \
         UNION ALL \
         SELECT 'V', TABLE_NAME FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{db_esc}' AND TABLE_TYPE = 'VIEW' \
         UNION ALL \
         SELECT 'P', ROUTINE_NAME FROM information_schema.ROUTINES WHERE ROUTINE_SCHEMA = '{db_esc}' AND ROUTINE_TYPE = 'PROCEDURE' \
         UNION ALL \
         SELECT 'F', ROUTINE_NAME FROM information_schema.ROUTINES WHERE ROUTINE_SCHEMA = '{db_esc}' AND ROUTINE_TYPE = 'FUNCTION' \
         UNION ALL \
         SELECT 'G', TRIGGER_NAME FROM information_schema.TRIGGERS WHERE TRIGGER_SCHEMA = '{db_esc}' \
         UNION ALL \
         SELECT 'E', EVENT_NAME FROM information_schema.EVENTS WHERE EVENT_SCHEMA = '{db_esc}'"
    );
    if let Ok(rows) = conn.query::<(String, String), _>(&combined_sql) {
        let mut tables = Vec::new();
        let mut views = Vec::new();
        let mut procedures = Vec::new();
        let mut functions = Vec::new();
        let mut triggers = Vec::new();
        let mut events = Vec::new();
        for (k, n) in rows {
            match k.as_str() {
                "T" => tables.push(n),
                "V" => views.push(n),
                "P" => procedures.push(n),
                "F" => functions.push(n),
                "G" => triggers.push(n),
                "E" => events.push(n),
                _ => {}
            }
        }
        tables.sort();
        views.sort();
        procedures.sort();
        functions.sort();
        triggers.sort();
        events.sort();
        return Ok(SchemaObjects {
            tables,
            views,
            procedures,
            functions,
            triggers,
            events,
            schemas: vec![],
        });
    }

    let tables = query_name_list(
        &mut conn,
        &format!(
            "SELECT TABLE_NAME FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{db_esc}' AND TABLE_TYPE = 'BASE TABLE' ORDER BY TABLE_NAME"
        ),
    )
    .map_err(|e| format!("获取表列表失败: {e}"))?;
    let views = query_name_list(
        &mut conn,
        &format!(
            "SELECT TABLE_NAME FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{db_esc}' AND TABLE_TYPE = 'VIEW' ORDER BY TABLE_NAME"
        ),
    )
    .unwrap_or_default();
    let procedures = query_name_list(
        &mut conn,
        &format!(
            "SELECT ROUTINE_NAME FROM information_schema.ROUTINES WHERE ROUTINE_SCHEMA = '{db_esc}' AND ROUTINE_TYPE = 'PROCEDURE' ORDER BY ROUTINE_NAME"
        ),
    )
    .unwrap_or_default();
    let functions = query_name_list(
        &mut conn,
        &format!(
            "SELECT ROUTINE_NAME FROM information_schema.ROUTINES WHERE ROUTINE_SCHEMA = '{db_esc}' AND ROUTINE_TYPE = 'FUNCTION' ORDER BY ROUTINE_NAME"
        ),
    )
    .unwrap_or_default();
    let triggers = query_name_list(
        &mut conn,
        &format!(
            "SELECT TRIGGER_NAME FROM information_schema.TRIGGERS WHERE TRIGGER_SCHEMA = '{db_esc}' ORDER BY TRIGGER_NAME"
        ),
    )
    .unwrap_or_default();
    let events = query_name_list(
        &mut conn,
        &format!(
            "SELECT EVENT_NAME FROM information_schema.EVENTS WHERE EVENT_SCHEMA = '{db_esc}' ORDER BY EVENT_NAME"
        ),
    )
    .unwrap_or_default();

    Ok(SchemaObjects {
        tables,
        views,
        procedures,
        functions,
        triggers,
        events,
        schemas: vec![],
    })
}

fn show_create_column(
    conn: &mut mysql::PooledConn,
    sql: &str,
    col: usize,
) -> Result<String, String> {
    let row: Option<Row> = conn
        .query_first(sql)
        .map_err(|e| format!("获取 DDL 失败: {e}"))?;
    let row = row.ok_or_else(|| "未找到 DDL".to_string())?;
    let vals = row.unwrap();
    if let Some(v) = vals.get(col).cloned() {
        let text = value_to_string(v);
        if !text.is_empty() && text != "NULL" {
            return Ok(text);
        }
    }
    for v in vals.into_iter().rev() {
        let text = value_to_string(v);
        let upper = text.trim().to_uppercase();
        if upper.starts_with("CREATE") {
            return Ok(text);
        }
    }
    Err("未找到 DDL".into())
}

pub(in crate::database) fn get_object_ddl_sync(
    cfg: &DatabaseConfig,
    kind: &str,
    name: &str,
) -> Result<String, String> {
    let db = cfg
        .database
        .as_ref()
        .filter(|d| !d.is_empty())
        .ok_or_else(|| "请先选择数据库".to_string())?;
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;
    let db_esc = db.replace('`', "``");
    let name_esc = name.replace('`', "``");
    let (sql, col) = match kind {
        "view" => (format!("SHOW CREATE VIEW `{db_esc}`.`{name_esc}`"), 1usize),
        "procedure" => (
            format!("SHOW CREATE PROCEDURE `{db_esc}`.`{name_esc}`"),
            2usize,
        ),
        "function" => (
            format!("SHOW CREATE FUNCTION `{db_esc}`.`{name_esc}`"),
            2usize,
        ),
        "trigger" => (
            format!("SHOW CREATE TRIGGER `{db_esc}`.`{name_esc}`"),
            2usize,
        ),
        "event" => (format!("SHOW CREATE EVENT `{db_esc}`.`{name_esc}`"), 3usize),
        _ => (format!("SHOW CREATE TABLE `{db_esc}`.`{name_esc}`"), 1usize),
    };
    show_create_column(&mut conn, &sql, col)
}

pub(in crate::database) fn mysql_list_columns_sync(
    cfg: &DatabaseConfig,
    table: &str,
) -> Result<Vec<ColumnInfo>, String> {
    let db = cfg
        .database
        .as_ref()
        .filter(|d| !d.is_empty())
        .ok_or_else(|| "请先选择数据库".to_string())?;
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;
    let sql = format!(
        "SELECT COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE, COLUMN_KEY, COLUMN_DEFAULT, EXTRA, COLUMN_COMMENT, COLLATION_NAME
         FROM information_schema.COLUMNS
         WHERE TABLE_SCHEMA = '{}' AND TABLE_NAME = '{}'
         ORDER BY ORDINAL_POSITION",
        escape_sql_literal(db),
        escape_sql_literal(table)
    );
    let rows: Vec<(
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
    )> = conn
        .query(sql)
        .map_err(|e| format!("获取列信息失败: {e}"))?;
    Ok(rows
        .into_iter()
        .map(
            |(name, col_type, nullable, key, default, extra, comment, collation)| ColumnInfo {
                collation,
                name,
                col_type,
                nullable: nullable.eq_ignore_ascii_case("YES"),
                key,
                default,
                extra,
                comment: if comment.is_empty() {
                    None
                } else {
                    Some(comment)
                },
            },
        )
        .collect())
}

fn execute_one_mysql(conn: &mut mysql::PooledConn, stmt: &str) -> Result<SqlResult, String> {
    if is_query_statement(stmt) {
        let mut result = conn
            .query_iter(stmt)
            .map_err(|e| format!("执行 SQL 失败: {e}"))?;
        let columns: Vec<String> = result
            .columns()
            .as_ref()
            .iter()
            .map(|c| c.name_str().to_string())
            .collect();
        let mut rows: Vec<Vec<Option<String>>> = Vec::new();
        let mut truncated = false;
        while let Some(item) = result.next() {
            let row = item.map_err(|e| format!("读取结果失败: {e}"))?;
            if rows.len() >= MAX_QUERY_ROWS {
                truncated = true;
                continue;
            }
            rows.push(row_to_vec(row));
        }
        drop(result);
        let affected = conn.affected_rows();
        let count = rows.len();
        let message = if columns.is_empty() {
            format!("执行成功，影响 {affected} 行")
        } else if truncated {
            format!("查询成功，已截断显示前 {count} 行")
        } else {
            format!("查询成功，返回 {count} 行")
        };
        Ok(SqlResult {
            mongo_ids: None,
            columns,
            rows,
            affected,
            message,
            truncated,
        })
    } else {
        conn.query_drop(stmt)
            .map_err(|e| format!("执行 SQL 失败: {e}"))?;
        let affected = conn.affected_rows();
        Ok(SqlResult {
            mongo_ids: None,
            columns: vec![],
            rows: vec![],
            affected,
            message: format!("执行成功，影响 {affected} 行"),
            truncated: false,
        })
    }
}

fn looks_like_recursive_cte(sql: &str) -> bool {
    let compact: String = sql
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect::<String>()
        .to_uppercase();
    compact.contains("WITH RECURSIVE")
}

fn prepare_mysql_session(conn: &mut mysql::PooledConn, sql: &str) -> Result<(), String> {
    if looks_like_recursive_cte(sql) {
        // MySQL 8+: cte_max_recursion_depth; MariaDB: max_recursive_iterations.
        // Unknown variables must not abort the actual SQL.
        if conn
            .query_drop("SET SESSION cte_max_recursion_depth = 1000000")
            .is_err()
        {
            let _ = conn.query_drop("SET SESSION max_recursive_iterations = 1000000");
        }
    }
    Ok(())
}

pub(in crate::database) fn execute_sql_sync(
    cfg: &DatabaseConfig,
    sql: &str,
    task: &crate::database::task::QueryTask,
) -> Result<SqlResult, String> {
    let statements = split_sql_statements(sql);
    if statements.is_empty() {
        return Err("SQL 不能为空".into());
    }
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;
    let connection_id = conn.connection_id();
    let target = cfg.clone();
    let _registration = task.register(move || {
        crate::database::connection::build_mysql_import_conn(&target, false)?
            .query_drop(format!("KILL QUERY {connection_id}"))
            .map_err(|e| e.to_string())
    })?;
    prepare_mysql_session(&mut conn, sql)?;
    let mut last: Option<SqlResult> = None;
    let total = statements.len();
    for (i, stmt) in statements.iter().enumerate() {
        task.check()?;
        match execute_one_mysql(&mut conn, stmt) {
            Ok(result) => last = Some(result),
            Err(e) => {
                if total > 1 {
                    return Err(format!("第 {} 条语句执行失败: {e}", i + 1));
                }
                return Err(e);
            }
        }
    }
    let mut result = last.ok_or_else(|| "SQL 不能为空".to_string())?;
    if total > 1 {
        result.message = format!("成功执行 {total} 条语句。{}", result.message);
    }
    Ok(result)
}

pub(in crate::database) fn get_table_ddl_sync(
    cfg: &DatabaseConfig,
    table: &str,
) -> Result<String, String> {
    let db = cfg
        .database
        .as_ref()
        .filter(|d| !d.is_empty())
        .ok_or_else(|| "请先选择数据库".to_string())?;
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;
    let sql = format!(
        "SHOW CREATE TABLE `{}`.`{}`",
        db.replace('`', "``"),
        table.replace('`', "``")
    );
    let row: Option<(String, String)> = conn
        .query_first(sql)
        .map_err(|e| format!("获取 DDL 失败: {e}"))?;
    row.map(|(_, ddl)| ddl).ok_or_else(|| "未找到表 DDL".into())
}

pub(in crate::database) fn escape_ident(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

fn escape_sql_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("''"),
            '\0' => out.push_str("\\0"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{001a}' => out.push_str("\\Z"),
            _ => out.push(ch),
        }
    }
    out.push('\'');
    out
}

pub(in crate::database) fn value_to_sql_literal(v: Value) -> String {
    match v {
        Value::NULL => "NULL".into(),
        Value::Int(i) => i.to_string(),
        Value::UInt(u) => u.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Double(d) => d.to_string(),
        Value::Bytes(b) => match std::str::from_utf8(&b) {
            Ok(s) => escape_sql_string(s),
            Err(_) => {
                let mut hex = String::with_capacity(2 + b.len() * 2);
                hex.push_str("0x");
                for byte in b {
                    hex.push_str(&format!("{byte:02X}"));
                }
                hex
            }
        },
        Value::Date(y, mo, d, h, mi, s, _) => {
            escape_sql_string(&format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}"))
        }
        Value::Time(neg, days, h, mi, s, _) => {
            let sign = if neg { "-" } else { "" };
            escape_sql_string(&format!(
                "{sign}{:02}:{:02}:{:02}",
                days * 24 + u32::from(h),
                mi,
                s
            ))
        }
    }
}

pub(in crate::database) fn execute_sql_script_sync(
    cfg: &DatabaseConfig,
    sql: &str,
) -> Result<String, String> {
    let statements = split_sql_statements(sql);
    if statements.is_empty() {
        return Err("SQL 文件没有可执行的语句".into());
    }
    let pool = get_pool(cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;
    prepare_mysql_session(&mut conn, sql)?;
    let total = statements.len();
    for (i, stmt) in statements.iter().enumerate() {
        execute_one_mysql(&mut conn, stmt)
            .map_err(|e| format!("第 {} 条语句执行失败: {e}", i + 1))?;
    }
    Ok(format!("成功执行 {total} 条语句"))
}
