//! 各驱动共享的配置、查询结果、元数据和任务事件。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct MysqlTls {
    pub ca: String,
    pub cert: String,
    pub key: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub database: Option<String>,
    #[serde(default)]
    pub engine: Option<String>,
    /// Oracle 服务名 / SID。浏览 schema 时 `database` 会变成用户名，连接串必须仍用这个字段。
    #[serde(default)]
    pub service: Option<String>,
    #[serde(default)]
    pub tls: Option<MysqlTls>,
    pub ssh_tunnel: Option<crate::db_tunnel::DbSshTunnel>,
}

#[derive(Debug, Serialize)]
pub struct SqlResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mongo_ids: Option<Vec<String>>,
    #[serde(rename = "affected_rows")]
    pub affected: u64,
    pub message: String,
    pub truncated: bool,
}

#[derive(Debug, Serialize)]
pub struct ColumnInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collation: Option<String>,
    pub name: String,
    #[serde(rename = "column_type")]
    pub col_type: String,
    pub nullable: bool,
    pub key: String,
    pub default: Option<String>,
    pub extra: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConnectionInfo {
    pub version: String,
    pub databases: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectionTestConfig {
    pub engine: String,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    pub database: Option<String>,
    pub redis_db: Option<i64>,
    #[serde(default)]
    pub service: Option<String>,
    #[serde(default)]
    pub tls: Option<MysqlTls>,
    pub ssh_tunnel: Option<crate::db_tunnel::DbSshTunnel>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SchemaObjects {
    pub tables: Vec<String>,
    pub views: Vec<String>,
    pub procedures: Vec<String>,
    pub functions: Vec<String>,
    pub triggers: Vec<String>,
    pub events: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schemas: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RunSqlFileReq {
    pub run_id: String,
    pub cfg: DatabaseConfig,
    pub file_path: String,
    #[serde(default)]
    pub encoding: String,
    #[serde(default = "default_true")]
    pub continue_on_error: bool,
    #[serde(default = "default_true")]
    pub multi_query: bool,
    #[serde(default = "default_true")]
    pub disable_autocommit: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
pub struct SqlFileLogLine {
    pub level: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SqlFileProgressEvent {
    pub run_id: String,
    pub processed: usize,
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub bytes_read: u64,
    pub total_bytes: u64,
    pub elapsed_ms: u64,
    pub finished: bool,
    pub cancelled: bool,
    pub logs: Vec<SqlFileLogLine>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunSqlFileSummary {
    pub total: usize,
    pub processed: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub elapsed_ms: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DumpProgressEvent {
    pub job_id: String,
    pub table: String,
    pub table_index: usize,
    pub total_tables: usize,
    pub rows: u64,
    pub bytes: u64,
    pub errors: u64,
    pub elapsed_ms: u64,
    pub logs: Vec<String>,
    pub done: bool,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DumpSqlFileResult {
    pub path: String,
    pub tables: usize,
    pub rows: u64,
    pub bytes: u64,
    pub errors: u64,
    pub elapsed_ms: u64,
    pub cancelled: bool,
}

pub(super) const MAX_QUERY_ROWS: usize = 10_000;

pub(super) fn empty_schema(tables: Vec<String>, views: Vec<String>) -> SchemaObjects {
    SchemaObjects {
        tables,
        views,
        procedures: Vec::new(),
        functions: Vec::new(),
        triggers: Vec::new(),
        events: Vec::new(),
        schemas: Vec::new(),
    }
}

pub(super) fn query_result(
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    truncated: bool,
) -> SqlResult {
    nullable_result(
        columns,
        rows.into_iter()
            .map(|row| row.into_iter().map(Some).collect())
            .collect(),
        truncated,
    )
}

pub(super) fn nullable_result(
    columns: Vec<String>,
    rows: Vec<Vec<Option<String>>>,
    truncated: bool,
) -> SqlResult {
    let n = rows.len();
    SqlResult {
        mongo_ids: None,
        columns,
        rows,
        affected: 0,
        message: format!("查询成功，返回 {n} 行"),
        truncated,
    }
}

pub(super) fn exec_result(affected: u64) -> SqlResult {
    SqlResult {
        mongo_ids: None,
        columns: Vec::new(),
        rows: Vec::new(),
        affected,
        message: format!("执行成功，影响 {affected} 行"),
        truncated: false,
    }
}
