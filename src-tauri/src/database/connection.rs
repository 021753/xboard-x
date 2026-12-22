//! 连接参数、SSH 隧道解析、MySQL 连接池及导入专用连接。

use crate::database::types::{ConnectionTestConfig, DatabaseConfig};
use mysql::{OptsBuilder, Pool};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const READ_TIMEOUT: Duration = Duration::from_secs(60);
const WRITE_TIMEOUT: Duration = Duration::from_secs(60);

fn normalize_host(host: &str) -> &str {
    if host.eq_ignore_ascii_case("localhost") {
        "127.0.0.1"
    } else {
        host
    }
}

fn pool_key(cfg: &DatabaseConfig) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(format!("{:?}", cfg.tls));
    h.update(cfg.password.as_bytes());
    let pass_fp: String = h
        .finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    let ssh_fp = crate::db_tunnel::fingerprint(cfg.ssh_tunnel.as_ref());
    format!(
        "{}:{}:{}:{}:{}:{}",
        cfg.host.trim(),
        cfg.port,
        cfg.username.trim(),
        pass_fp,
        cfg.database.as_deref().unwrap_or(""),
        ssh_fp,
    )
}

fn friendly_mysql_error(host: &str, port: u16, raw: impl std::fmt::Display) -> String {
    let text = raw.to_string();
    let lower = text.to_ascii_lowercase();
    if lower.contains("10061") || lower.contains("connection refused") || text.contains("积极拒绝")
    {
        return format!(
            "无法连接到 MySQL（{host}:{port}）：服务未启动或端口未开放，请先启动数据库服务"
        );
    }
    if lower.contains("1045") || lower.contains("access denied") {
        return format!("MySQL（{host}:{port}）认证失败：用户名或密码错误，请检查连接账号与密码");
    }
    if lower.contains("1049") || lower.contains("unknown database") {
        return "指定的默认数据库不存在，请检查默认库名称或留空".to_string();
    }
    if lower.contains("timed out") || lower.contains("timeout") || text.contains("超时") {
        return format!("连接 MySQL（{host}:{port}）超时，请检查网络连通性、防火墙或白名单配置");
    }
    if lower.contains("11001")
        || lower.contains("no such host")
        || lower.contains("failed to lookup")
        || text.contains("不知道这样的主机")
    {
        return format!("无法解析主机地址「{host}」，请检查主机名或域名拼写");
    }
    if lower.contains("1130") || lower.contains("is not allowed to connect") {
        return format!("MySQL（{host}:{port}）拒绝当前主机访问，请在服务端授予远程连接权限");
    }
    format!("连接 MySQL 失败: {text}")
}

fn mysql_options(cfg: &DatabaseConfig) -> Result<OptsBuilder, String> {
    let opts = OptsBuilder::new().prefer_socket(false);
    let Some(tls) = &cfg.tls else { return Ok(opts) };
    if cfg.ssh_tunnel.as_ref().is_some_and(|t| t.enabled) {
        return Err("SSL 主机名验证需要直连，请关闭隧道".into());
    }
    let _ = hudsucker::rustls::crypto::aws_lc_rs::default_provider().install_default();
    let mut ssl = mysql::SslOpts::default();
    if !tls.ca.is_empty() {
        ssl = ssl.with_root_cert_path(Some(std::path::PathBuf::from(&tls.ca)));
    }
    if tls.cert.is_empty() != tls.key.is_empty() {
        return Err("请同时提供客户端证书和私钥".into());
    }
    if !tls.cert.is_empty() {
        ssl = ssl.with_client_identity(Some(mysql::ClientIdentity::new(
            std::path::PathBuf::from(&tls.cert),
            std::path::PathBuf::from(&tls.key),
        )));
    }
    Ok(opts.ssl_opts(ssl))
}

fn build_pool(cfg: &DatabaseConfig) -> Result<Pool, String> {
    let opts = mysql_options(cfg)?;
    let raw_host = if cfg.tls.is_some() {
        cfg.host.trim()
    } else {
        normalize_host(cfg.host.trim())
    };
    let (host, port) =
        crate::db_tunnel::resolve_target(raw_host, cfg.port, cfg.ssh_tunnel.as_ref())?;
    let constraints = mysql::PoolConstraints::new(1, 8).expect("valid pool constraints");
    let pool_opts = mysql::PoolOpts::new()
        .with_constraints(constraints)
        .with_reset_connection(false);
    let mut opts = opts
        .ip_or_hostname(Some(host.clone()))
        .tcp_port(port)
        .user(Some(cfg.username.trim()))
        .pass(Some(cfg.password.as_str()))
        .tcp_connect_timeout(Some(CONNECT_TIMEOUT))
        .tcp_nodelay(true)
        .read_timeout(Some(READ_TIMEOUT))
        .write_timeout(Some(WRITE_TIMEOUT))
        .pool_opts(pool_opts);
    if let Some(db) = &cfg.database {
        if !db.is_empty() {
            opts = opts.db_name(Some(db.as_str()));
        }
    }
    Pool::new(opts).map_err(|e| friendly_mysql_error(raw_host, cfg.port, e))
}

static POOLS: LazyLock<Mutex<HashMap<String, Pool>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) fn get_pool(cfg: &DatabaseConfig) -> Result<Pool, String> {
    let key = pool_key(cfg);
    if let Some(pool) = POOLS.lock().get(&key).cloned() {
        return Ok(pool);
    }
    let pool = build_pool(cfg)?;
    let mut pools = POOLS.lock();
    if let Some(existing) = pools.get(&key).cloned() {
        return Ok(existing);
    }
    if pools.len() >= 32 {
        if let Some(old_key) = pools.keys().next().cloned() {
            pools.remove(&old_key);
        }
    }
    pools.insert(key, pool.clone());
    Ok(pool)
}

pub(super) fn is_sqlite(cfg: &DatabaseConfig) -> bool {
    cfg.engine
        .as_deref()
        .is_some_and(|e| e.eq_ignore_ascii_case("sqlite"))
}

pub(super) fn extra_cfg(cfg: ConnectionTestConfig) -> DatabaseConfig {
    DatabaseConfig {
        host: cfg.host,
        port: cfg.port,
        username: cfg.username.unwrap_or_default(),
        password: cfg.password.unwrap_or_default(),
        database: cfg.database,
        engine: Some(cfg.engine),
        service: cfg.service,
        tls: cfg.tls,
        ssh_tunnel: cfg.ssh_tunnel,
    }
}

pub(super) fn build_mysql_import_conn(
    cfg: &DatabaseConfig,
    multi_query: bool,
) -> Result<mysql::Conn, String> {
    let opts = mysql_options(cfg)?;
    let raw_host = if cfg.tls.is_some() {
        cfg.host.trim()
    } else {
        normalize_host(cfg.host.trim())
    };
    let (host, port) =
        crate::db_tunnel::resolve_target(raw_host, cfg.port, cfg.ssh_tunnel.as_ref())?;
    let mut opts = opts
        .ip_or_hostname(Some(host))
        .tcp_port(port)
        .user(Some(cfg.username.trim()))
        .pass(Some(cfg.password.as_str()))
        .tcp_connect_timeout(Some(Duration::from_secs(10)))
        .read_timeout(Some(Duration::from_secs(300)))
        .write_timeout(Some(Duration::from_secs(300)));
    if multi_query {
        opts =
            opts.additional_capabilities(mysql::consts::CapabilityFlags::CLIENT_MULTI_STATEMENTS);
    }
    if let Some(db) = &cfg.database {
        if !db.is_empty() {
            opts = opts.db_name(Some(db.as_str()));
        }
    }
    mysql::Conn::new(opts).map_err(|e| friendly_mysql_error(raw_host, cfg.port, e))
}

pub(super) const DRIVER_CONNECT_TIMEOUT: Duration = Duration::from_secs(8);

pub(super) fn is_extra(cfg: &DatabaseConfig) -> bool {
    matches!(
        engine_key(cfg).as_str(),
        "postgres" | "sqlserver" | "oracle" | "mongodb"
    )
}

pub(super) fn engine_key(cfg: &DatabaseConfig) -> String {
    match cfg
        .engine
        .as_deref()
        .unwrap_or("mysql")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "postgres" | "postgresql" | "pg" => "postgres".into(),
        "sqlserver" | "mssql" | "sql-server" => "sqlserver".into(),
        "oracle" | "orcl" => "oracle".into(),
        "mongodb" | "mongo" => "mongodb".into(),
        other => other.into(),
    }
}

pub(super) fn host(cfg: &DatabaseConfig) -> &str {
    let h = cfg.host.trim();
    if h.eq_ignore_ascii_case("localhost") {
        "127.0.0.1"
    } else {
        h
    }
}

pub(super) fn db_name(cfg: &DatabaseConfig) -> Option<&str> {
    cfg.database
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub(super) fn resolve_cfg(cfg: &DatabaseConfig) -> Result<DatabaseConfig, String> {
    if !cfg.ssh_tunnel.as_ref().is_some_and(|t| t.enabled) {
        return Ok(cfg.clone());
    }
    let (h, p) = crate::db_tunnel::resolve_target(host(cfg), cfg.port, cfg.ssh_tunnel.as_ref())?;
    let mut next = cfg.clone();
    next.host = h;
    next.port = p;
    next.ssh_tunnel = None;
    Ok(next)
}

#[cfg(test)]
mod mysql_transport_tests {
    use super::*;

    #[test]
    fn tls_isolated_from_plain_connections() {
        let mut cfg: DatabaseConfig = serde_json::from_str(
            r#"{"host":"localhost","port":3306,"username":"test","password":""}"#,
        ).unwrap();
        let plain = pool_key(&cfg);
        cfg.tls = Some(super::super::types::MysqlTls {
            ca: String::new(),
            cert: String::new(),
            key: String::new(),
        });
        assert_ne!(plain, pool_key(&cfg));
        assert!(mysql_options(&cfg).is_ok());
        cfg.tls.as_mut().unwrap().key = "test.pem".into();
        assert!(mysql_options(&cfg).is_err());
    }
}
