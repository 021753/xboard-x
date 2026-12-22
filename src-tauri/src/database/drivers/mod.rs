//! 数据库驱动分发和共享的标识符、DDL 处理。

pub(super) mod mongodb;
pub(super) mod mysql;
pub(super) mod oracle;
pub(super) mod postgres;
pub(super) mod sqlite;
pub(super) mod sqlserver;

use crate::database::connection::{engine_key, is_extra, is_sqlite, resolve_cfg};
use crate::database::drivers::mongodb::{
    mongo_columns, mongo_execute, mongo_list_databases, mongo_schema, mongo_test, mongo_version,
};
use crate::database::drivers::oracle::{
    ora_columns, ora_connect, ora_err, ora_execute, ora_schema,
};
use crate::database::drivers::postgres::{pg_client, pg_columns, pg_err, pg_execute, pg_schema};
use crate::database::drivers::sqlserver::{
    mssql_columns, mssql_execute, mssql_list_databases, mssql_schema, mssql_test, mssql_version,
};
use crate::database::task::{block_on, split_sql_statements};
use crate::database::types::{
    ColumnInfo, ConnectionInfo, DatabaseConfig, SchemaObjects, SqlResult,
};

pub(super) fn sql_ident_pg(name: &str) -> String {
    name.split('.')
        .map(|p| format!("\"{}\"", p.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(".")
}

pub(super) fn sql_ident_mssql(name: &str) -> String {
    name.split('.')
        .map(|p| format!("[{}]", p.replace(']', "]]")))
        .collect::<Vec<_>>()
        .join(".")
}

pub(super) fn sql_ident_oracle(name: &str) -> String {
    name.split('.')
        .map(|p| format!("\"{}\"", p.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(".")
}

pub(super) fn split_schema_table(table: &str, default_schema: &str) -> (String, String) {
    if let Some((schema, name)) = table.split_once('.') {
        (schema.to_string(), name.to_string())
    } else {
        (default_schema.to_string(), table.to_string())
    }
}

pub(super) fn quote_col_ident(engine: &str, col: &str) -> String {
    match engine {
        "sqlserver" => format!("[{}]", col.replace(']', "]]")),
        "oracle" => format!("\"{}\"", col.replace('"', "\"\"")),
        _ => format!("\"{}\"", col.replace('"', "\"\"")),
    }
}

#[derive(Default)]
pub(super) struct TableDdl {
    pub create: String,
    pub after: String,
    pub generated: Vec<String>,
    pub identity: bool,
}

pub(super) fn table_ddl(cfg: &DatabaseConfig, name: &str) -> Result<TableDdl, String> {
    match engine_key(cfg).as_str() {
        "postgres" => postgres::table_ddl(cfg, name),
        "oracle" => oracle::table_ddl(cfg, name),
        "sqlserver" => block_on(sqlserver::table_ddl(cfg, name)),
        _ => Err("不支持此引擎的结构导出".into()),
    }
}

pub(super) fn test_sync(cfg: &DatabaseConfig) -> Result<String, String> {
    let resolved = resolve_cfg(cfg)?;
    let cfg = &resolved;
    match engine_key(cfg).as_str() {
        "postgres" => {
            let mut client = pg_client(cfg, None)?;
            let version: String = client
                .query_one("SELECT version()", &[])
                .map_err(|e| pg_err("测试 PostgreSQL 失败", e))?
                .get(0);
            Ok(format!(
                "连接成功，{}",
                version.lines().next().unwrap_or("PostgreSQL")
            ))
        }
        "sqlserver" => block_on(mssql_test(cfg.clone())),
        "oracle" => {
            let conn = ora_connect(cfg)?;
            let row = conn
                .query_row_as::<String>("SELECT banner FROM v$version WHERE ROWNUM = 1", &[])
                .or_else(|_| conn.query_row_as::<String>("SELECT 'Oracle' FROM dual", &[]))
                .map_err(ora_err)?;
            Ok(format!("连接成功，{row}"))
        }
        "mongodb" => block_on(mongo_test(cfg.clone())),
        other => Err(format!("不支持的引擎: {other}")),
    }
}

pub(super) fn connect_sync(cfg: &DatabaseConfig) -> Result<ConnectionInfo, String> {
    if is_sqlite(cfg) {
        return sqlite::sqlite_connect_sync(cfg);
    }
    if !is_extra(cfg) {
        return mysql::mysql_connect_sync(cfg);
    }
    let resolved = resolve_cfg(cfg)?;
    let cfg = &resolved;
    let databases = list_databases_sync(cfg)?;
    let version = match engine_key(cfg).as_str() {
        "postgres" => {
            let mut client = pg_client(cfg, None)?;
            client
                .query_one("SELECT version()", &[])
                .ok()
                .map(|r| r.get::<_, String>(0))
                .unwrap_or_else(|| "PostgreSQL".into())
        }
        "sqlserver" => block_on(mssql_version(cfg.clone()))?.unwrap_or_else(|| "SQL Server".into()),
        "oracle" => "Oracle".into(),
        "mongodb" => block_on(mongo_version(cfg.clone()))?.unwrap_or_else(|| "MongoDB".into()),
        other => other.into(),
    };
    Ok(ConnectionInfo { version, databases })
}

pub(super) fn list_databases_sync(cfg: &DatabaseConfig) -> Result<Vec<String>, String> {
    if is_sqlite(cfg) {
        return Ok(vec![sqlite::sqlite_label(&sqlite::sqlite_path(cfg)?)]);
    }
    if !is_extra(cfg) {
        return mysql::mysql_list_databases_sync(cfg);
    }
    let resolved = resolve_cfg(cfg)?;
    let cfg = &resolved;
    match engine_key(cfg).as_str() {
        "postgres" => {
            let mut client = pg_client(cfg, Some("postgres"))?;
            let rows = client
                .query(
                    "SELECT datname FROM pg_database WHERE datistemplate = false ORDER BY 1",
                    &[],
                )
                .map_err(|e| pg_err("获取 PostgreSQL 数据库失败", e))?;
            Ok(rows.iter().map(|r| r.get::<_, String>(0)).collect())
        }
        "sqlserver" => block_on(mssql_list_databases(cfg.clone())),
        "oracle" => {
            let conn = ora_connect(cfg)?;
            let rows = conn
                .query_as::<String>("SELECT username FROM all_users ORDER BY 1", &[])
                .map_err(ora_err)?;
            let mut names = Vec::new();
            for row in rows {
                names.push(row.map_err(ora_err)?);
            }
            if names.is_empty() {
                names.push(cfg.username.trim().to_ascii_uppercase());
            }
            Ok(names)
        }
        "mongodb" => block_on(mongo_list_databases(cfg.clone())),
        other => Err(format!("不支持的引擎: {other}")),
    }
}

pub(super) fn list_schema_sync(cfg: &DatabaseConfig) -> Result<SchemaObjects, String> {
    if is_sqlite(cfg) {
        return sqlite::sqlite_schema_sync(cfg);
    }
    if !is_extra(cfg) {
        return mysql::list_schema_objects_sync(cfg);
    }
    let resolved = resolve_cfg(cfg)?;
    let cfg = &resolved;
    match engine_key(cfg).as_str() {
        "postgres" => pg_schema(cfg),
        "sqlserver" => block_on(mssql_schema(cfg.clone())),
        "oracle" => ora_schema(cfg),
        "mongodb" => block_on(mongo_schema(cfg.clone())),
        other => Err(format!("不支持的引擎: {other}")),
    }
}

pub(super) fn list_tables_sync(cfg: &DatabaseConfig) -> Result<Vec<String>, String> {
    if !is_sqlite(cfg) && !is_extra(cfg) {
        return mysql::mysql_list_tables_sync(cfg);
    }
    Ok(list_schema_sync(cfg)?.tables)
}

pub(super) fn list_columns_sync(
    cfg: &DatabaseConfig,
    table: &str,
) -> Result<Vec<ColumnInfo>, String> {
    if is_sqlite(cfg) {
        return sqlite::sqlite_columns_sync(cfg, table);
    }
    if !is_extra(cfg) {
        return mysql::mysql_list_columns_sync(cfg, table);
    }
    let resolved = resolve_cfg(cfg)?;
    let cfg = &resolved;
    match engine_key(cfg).as_str() {
        "postgres" => pg_columns(cfg, table),
        "sqlserver" => block_on(mssql_columns(cfg.clone(), table.to_string())),
        "oracle" => ora_columns(cfg, table),
        "mongodb" => block_on(mongo_columns(cfg.clone(), table.to_string())),
        other => Err(format!("不支持的引擎: {other}")),
    }
}

pub(super) fn execute_sync(cfg: &DatabaseConfig, sql: &str) -> Result<SqlResult, String> {
    execute_tracked(cfg, sql, &Default::default())
}

pub(super) fn execute_tracked(
    cfg: &DatabaseConfig,
    sql: &str,
    task: &crate::database::task::QueryTask,
) -> Result<SqlResult, String> {
    if is_sqlite(cfg) {
        return sqlite::sqlite_execute_sync(cfg, sql, task);
    }
    if !is_extra(cfg) {
        return mysql::execute_sql_sync(cfg, sql, task);
    }
    let resolved = resolve_cfg(cfg)?;
    let cfg = &resolved;
    match engine_key(cfg).as_str() {
        "postgres" => pg_execute(cfg, sql, task),
        "sqlserver" => task.wait(mssql_execute(cfg.clone(), sql.to_string())),
        "oracle" => ora_execute(cfg, sql, task),
        "mongodb" => task.wait(mongo_execute(cfg.clone(), sql.to_string())),
        other => Err(format!("不支持的引擎: {other}")),
    }
}

pub(super) fn execute_script_sync(cfg: &DatabaseConfig, sql: &str) -> Result<String, String> {
    if is_sqlite(cfg) {
        return sqlite::sqlite_script_sync(cfg, sql);
    }
    if !is_extra(cfg) {
        return mysql::execute_sql_script_sync(cfg, sql);
    }
    if engine_key(cfg) == "mongodb" {
        execute_sync(cfg, sql)?;
        return Ok("成功执行 MongoDB 命令".into());
    }
    let statements = split_sql_statements(sql);
    if statements.is_empty() {
        return Err("SQL 文件没有可执行的语句".into());
    }
    let total = statements.len();
    for (i, stmt) in statements.iter().enumerate() {
        execute_sync(cfg, stmt).map_err(|e| format!("第 {} 条语句执行失败: {e}", i + 1))?;
    }
    Ok(format!("成功执行 {total} 条语句"))
}

pub(super) fn object_ddl_sync(
    cfg: &DatabaseConfig,
    kind: Option<&str>,
    name: &str,
) -> Result<String, String> {
    if is_sqlite(cfg) {
        return sqlite::sqlite_object_ddl_sync(cfg, name);
    }
    if !is_extra(cfg) {
        return match kind {
            Some(kind) => mysql::get_object_ddl_sync(cfg, kind, name),
            None => mysql::get_table_ddl_sync(cfg, name),
        };
    }
    match engine_key(cfg).as_str() {
        "mongodb" => Ok(format!(
            "// MongoDB collection: {name}\n// 使用 {{\"find\":\"{name}\",\"filter\":{{}},\"limit\":100}} 查询文档"
        )),
        _ => {
            let ddl = table_ddl(&resolve_cfg(cfg)?,name)?;
            Ok(ddl.create + &ddl.after)
        }
    }
}
