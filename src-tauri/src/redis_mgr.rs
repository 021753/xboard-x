use parking_lot::Mutex;
use redis::aio::MultiplexedConnection;
use redis::{AsyncCommands, Client, Value};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, Deserialize)]
pub struct RedisCfg {
    pub host: String,
    pub port: u16,
    pub password: Option<String>,
    pub db: Option<i64>,
    #[serde(default)]
    pub ssh_tunnel: Option<crate::db_tunnel::DbSshTunnel>,
}

#[derive(Debug, Serialize)]
pub struct RedisInfo {
    pub version: String,
    pub used_memory: String,
    pub connected_clients: String,
    pub uptime_days: String,
}

fn build_url(cfg: &RedisCfg) -> String {
    let db = cfg.db.unwrap_or(0);
    match &cfg.password {
        Some(p) if !p.is_empty() => format!(
            "redis://:{}@{}:{}/{}",
            urlencoding_simple(p),
            cfg.host,
            cfg.port,
            db
        ),
        _ => format!("redis://{}:{}/{}", cfg.host, cfg.port, db),
    }
}

fn urlencoding_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

static REDIS_POOLS: LazyLock<Mutex<HashMap<String, MultiplexedConnection>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn redis_pool_key(cfg: &RedisCfg) -> String {
    let tunnel = cfg
        .ssh_tunnel
        .as_ref()
        .filter(|t| t.enabled)
        .map(|t| format!("{}@{}:{}", t.username, t.host, t.port))
        .unwrap_or_default();
    format!(
        "{}:{}/{}/{}/{}",
        cfg.host.trim(),
        cfg.port,
        cfg.db.unwrap_or(0),
        cfg.password.as_deref().unwrap_or(""),
        tunnel
    )
}

fn friendly_redis_error(host: &str, port: u16, raw: impl std::fmt::Display) -> String {
    let text = raw.to_string();
    let lower = text.to_ascii_lowercase();
    if lower.contains("10061") || lower.contains("connection refused") || text.contains("积极拒绝") {
        return format!("无法连接到 Redis（{host}:{port}）：服务未启动或端口未开放，请先启动 Redis 服务");
    }
    if lower.contains("wrongpass") || lower.contains("noauth") || lower.contains("invalid password") || lower.contains("authentication") {
        return format!("Redis（{host}:{port}）认证失败：密码错误或未填写密码");
    }
    if lower.contains("timed out") || lower.contains("timeout") {
        return format!("连接 Redis（{host}:{port}）超时，请检查网络或防火墙设置");
    }
    if lower.contains("11001") || lower.contains("no such host") || lower.contains("failed to lookup") || text.contains("不知道这样的主机") {
        return format!("无法解析主机地址「{host}」，请检查主机名拼写");
    }
    format!("连接 Redis 失败: {text}")
}

async fn connect(cfg: &RedisCfg) -> Result<MultiplexedConnection, String> {
    let key = redis_pool_key(cfg);
    let cached = REDIS_POOLS.lock().get(&key).cloned();
    if let Some(mut cached) = cached {
        let alive: Result<String, _> = redis::cmd("PING").query_async(&mut cached).await;
        if alive.is_ok() {
            return Ok(cached);
        }
        REDIS_POOLS.lock().remove(&key);
    }

    let resolved = if cfg.ssh_tunnel.as_ref().is_some_and(|t| t.enabled) {
        let host = cfg.host.clone();
        let port = cfg.port;
        let tunnel = cfg.ssh_tunnel.clone();
        let (h, p) = tokio::task::spawn_blocking(move || {
            crate::db_tunnel::resolve_target(&host, port, tunnel.as_ref())
        })
        .await
        .map_err(|e| format!("SSH 隧道任务失败: {e}"))??;
        let mut next = cfg.clone();
        next.host = h;
        next.port = p;
        next
    } else {
        cfg.clone()
    };
    let client = Client::open(build_url(&resolved))
        .map_err(|e| friendly_redis_error(&cfg.host, cfg.port, e))?;
    let conn = client
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| friendly_redis_error(&cfg.host, cfg.port, e))?;
    let mut pools = REDIS_POOLS.lock();
    if pools.len() >= 16 {
        if let Some(old) = pools.keys().next().cloned() {
            pools.remove(&old);
        }
    }
    pools.insert(key, conn.clone());
    Ok(conn)
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::Nil => "(nil)".into(),
        Value::Int(i) => i.to_string(),
        Value::BulkString(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        Value::SimpleString(s) => s.clone(),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(value_to_string).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Boolean(b) => b.to_string(),
        Value::Double(d) => d.to_string(),
        Value::VerbatimString { format: _, text } => text.clone(),
        Value::BigNumber(n) => n.to_string(),
        Value::Map(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{} => {}", value_to_string(k), value_to_string(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        Value::Attribute { data, attributes } => {
            format!(
                "{} (attrs: {})",
                value_to_string(data),
                attributes
                    .iter()
                    .map(|(k, v)| format!("{}={}", value_to_string(k), value_to_string(v)))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        Value::Set(items) => {
            let parts: Vec<String> = items.iter().map(value_to_string).collect();
            format!("{{{}}}", parts.join(", "))
        }
        Value::Push { kind: _, data } => {
            let parts: Vec<String> = data.iter().map(value_to_string).collect();
            format!("[push: {}]", parts.join(", "))
        }
        Value::Okay => "OK".into(),
        Value::ServerError(e) => format!("ERR: {e:?}"),
    }
}

fn parse_info(raw: &str) -> RedisInfo {
    let mut version = String::from("未知");
    let mut used_memory = String::from("-");
    let mut connected_clients = String::from("0");
    let mut uptime_secs: u64 = 0;
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once(':') {
            match k {
                "redis_version" => version = v.to_string(),
                "used_memory_human" => used_memory = v.to_string(),
                "connected_clients" => connected_clients = v.to_string(),
                "uptime_in_seconds" => uptime_secs = v.parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    RedisInfo {
        version,
        used_memory,
        connected_clients,
        uptime_days: format!("{:.1}", uptime_secs as f64 / 86400.0),
    }
}

#[tauri::command]
pub async fn test_redis_connection(cfg: RedisCfg) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    let pong: String = redis::cmd("PING")
        .query_async(&mut conn)
        .await
        .map_err(|e| format!("测试连接失败: {e}"))?;
    Ok(format!("连接成功: {pong}"))
}

#[tauri::command]
pub async fn redis_info(cfg: RedisCfg) -> Result<RedisInfo, String> {
    let mut conn = connect(&cfg).await?;
    let raw: String = redis::cmd("INFO")
        .query_async(&mut conn)
        .await
        .map_err(|e| format!("获取 INFO 失败: {e}"))?;
    Ok(parse_info(&raw))
}

#[derive(Debug, Clone, Serialize)]
pub struct RedisDbStat {
    pub db: i64,
    pub keys: i64,
}

#[tauri::command]
pub async fn redis_list_databases(cfg: RedisCfg) -> Result<Vec<RedisDbStat>, String> {
    let mut conn = connect(&cfg).await?;
    let raw: String = redis::cmd("INFO")
        .arg("keyspace")
        .query_async(&mut conn)
        .await
        .map_err(|e| format!("获取数据库列表失败: {e}"))?;
    let mut stats = vec![RedisDbStat { db: 0, keys: 0 }; 16];
    for i in 0..16 {
        stats[i].db = i as i64;
    }
    for line in raw.lines() {
        let line = line.trim();
        if !line.starts_with("db") {
            continue;
        }
        let Some((name, rest)) = line.split_once(':') else { continue };
        let Ok(idx) = name.trim_start_matches("db").parse::<usize>() else { continue };
        if idx >= stats.len() {
            continue;
        }
        let keys = rest
            .split(',')
            .find_map(|part| part.trim().strip_prefix("keys=")?.parse::<i64>().ok())
            .unwrap_or(0);
        stats[idx].keys = keys;
    }
    Ok(stats)
}

#[tauri::command]
pub async fn redis_keys(cfg: RedisCfg, pattern: String) -> Result<Vec<String>, String> {
    let mut conn = connect(&cfg).await?;
    let pat = if pattern.is_empty() { "*".into() } else { pattern };
    let mut keys = Vec::new();
    let mut cursor: u64 = 0;
    const MAX_KEYS: usize = 5000;
    loop {
        let (next_cursor, batch): (u64, Vec<String>) = redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg(&pat)
            .arg("COUNT")
            .arg(500)
            .query_async(&mut conn)
            .await
            .map_err(|e| format!("获取 Key 列表失败: {e}"))?;
        keys.extend(batch);
        cursor = next_cursor;
        if cursor == 0 || keys.len() >= MAX_KEYS {
            keys.truncate(MAX_KEYS);
            break;
        }
    }
    keys.sort();
    keys.dedup();
    Ok(keys)
}

#[tauri::command]
pub async fn redis_get(cfg: RedisCfg, key: String) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    let val: Value = conn
        .get(key)
        .await
        .map_err(|e| format!("读取 Key 失败: {e}"))?;
    Ok(value_to_string(&val))
}

#[tauri::command]
pub async fn redis_read_key(cfg: RedisCfg, key: String) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    let key_type: String = redis::cmd("TYPE")
        .arg(&key)
        .query_async(&mut conn)
        .await
        .map_err(|e| format!("获取 Key 类型失败: {e}"))?;
    let ttl: i64 = redis::cmd("TTL")
        .arg(&key)
        .query_async(&mut conn)
        .await
        .unwrap_or(-1);
    let val: Value = match key_type.as_str() {
        "string" => conn
            .get(&key)
            .await
            .map_err(|e| format!("读取 Key 失败: {e}"))?,
        "list" => {
            let len: i64 = redis::cmd("LLEN")
                .arg(&key)
                .query_async(&mut conn)
                .await
                .unwrap_or(0);
            if len <= 0 {
                Value::Array(Vec::new())
            } else {
                let items: Vec<Value> = redis::cmd("LRANGE")
                    .arg(&key)
                    .arg(0)
                    .arg(len.min(100) - 1)
                    .query_async(&mut conn)
                    .await
                    .unwrap_or_default();
                Value::Array(items)
            }
        }
        "set" => {
            let items: Vec<Value> = redis::cmd("SMEMBERS")
                .arg(&key)
                .query_async(&mut conn)
                .await
                .unwrap_or_default();
            Value::Array(items)
        }
        "zset" => {
            let items: Vec<Value> = redis::cmd("ZRANGE")
                .arg(&key)
                .arg(0)
                .arg(99)
                .arg("WITHSCORES")
                .query_async(&mut conn)
                .await
                .unwrap_or_default();
            Value::Array(items)
        }
        "hash" => {
            let items: Vec<(String, String)> = conn
                .hgetall(&key)
                .await
                .map_err(|e| format!("读取 Hash 失败: {e}"))?;
            Value::Array(
                items
                    .into_iter()
                    .flat_map(|(k, v)| {
                        vec![
                            Value::BulkString(k.into_bytes()),
                            Value::BulkString(v.into_bytes()),
                        ]
                    })
                    .collect(),
            )
        }
        _ => Value::SimpleString(format!("(不支持类型: {key_type})")),
    };
    let ttl_str = match ttl {
        -1 => "永久".into(),
        -2 => "已过期".into(),
        n => format!("{n} 秒"),
    };
    Ok(format!(
        "类型: {key_type}\nTTL: {ttl_str}\n值:\n{}",
        value_to_string(&val)
    ))
}

fn split_redis_args(input: &str) -> Result<Vec<String>, String> {
    let mut parts = Vec::new();
    let mut buf = String::new();
    let mut chars = input.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == '\\' {
                if let Some(next) = chars.next() {
                    buf.push(next);
                }
            } else if ch == q {
                quote = None;
            } else {
                buf.push(ch);
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            c if c.is_whitespace() => {
                if !buf.is_empty() {
                    parts.push(std::mem::take(&mut buf));
                }
            }
            _ => buf.push(ch),
        }
    }
    if quote.is_some() {
        return Err("命令引号未闭合".into());
    }
    if !buf.is_empty() {
        parts.push(buf);
    }
    Ok(parts)
}

#[tauri::command]
pub async fn redis_execute(cfg: RedisCfg, command: String) -> Result<String, String> {
    let parts = split_redis_args(&command)?;
    if parts.is_empty() {
        return Err("命令不能为空".into());
    }
    let mut conn = connect(&cfg).await?;
    let mut cmd = redis::cmd(&parts[0]);
    for arg in &parts[1..] {
        cmd.arg(arg);
    }
    let val: Value = cmd
        .query_async(&mut conn)
        .await
        .map_err(|e| format!("执行命令失败: {e}"))?;
    Ok(value_to_string(&val))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedisHashField {
    pub field: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedisZsetMember {
    pub member: String,
    pub score: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RedisKeySpec {
    pub key: String,
    pub key_type: String,
    pub ttl: Option<i64>,
    pub string_value: Option<String>,
    pub hash: Option<Vec<RedisHashField>>,
    pub list: Option<Vec<String>>,
    pub set: Option<Vec<String>>,
    pub zset: Option<Vec<RedisZsetMember>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RedisMemberOp {
    pub key: String,
    pub field: Option<String>,
    pub value: Option<String>,
    pub index: Option<i64>,
    pub score: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RedisKeyDetail {
    pub key: String,
    #[serde(rename = "type")]
    pub key_type: String,
    pub ttl: i64,
    pub size: i64,
    pub string_value: Option<String>,
    pub hash: Option<Vec<RedisHashField>>,
    pub list: Option<Vec<String>>,
    pub set: Option<Vec<String>>,
    pub zset: Option<Vec<RedisZsetMember>>,
}

async fn key_ttl(conn: &mut MultiplexedConnection, key: &str) -> i64 {
    redis::cmd("TTL")
        .arg(key)
        .query_async(conn)
        .await
        .unwrap_or(-1)
}

async fn apply_ttl(conn: &mut MultiplexedConnection, key: &str, ttl: Option<i64>) -> Result<(), String> {
    if let Some(ttl) = ttl {
        if ttl > 0 {
            let _: bool = conn
                .expire(key, ttl)
                .await
                .map_err(|e| format!("设置 TTL 失败: {e}"))?;
        }
    }
    Ok(())
}

fn bulk_strings(items: Vec<Value>) -> Vec<String> {
    items.into_iter().map(|v| value_to_string(&v)).collect()
}

#[tauri::command]
pub async fn redis_inspect_key(cfg: RedisCfg, key: String) -> Result<RedisKeyDetail, String> {
    let mut conn = connect(&cfg).await?;
    let key_type: String = redis::cmd("TYPE")
        .arg(&key)
        .query_async(&mut conn)
        .await
        .map_err(|e| format!("获取 Key 类型失败: {e}"))?;
    if key_type == "none" {
        return Err("Key 不存在".into());
    }
    let ttl = key_ttl(&mut conn, &key).await;
    let mut detail = RedisKeyDetail {
        key: key.clone(),
        key_type: key_type.clone(),
        ttl,
        size: 0,
        string_value: None,
        hash: None,
        list: None,
        set: None,
        zset: None,
    };
    match key_type.as_str() {
        "string" => {
            let val: Value = conn.get(&key).await.map_err(|e| format!("读取 Key 失败: {e}"))?;
            let text = value_to_string(&val);
            detail.size = text.len() as i64;
            detail.string_value = Some(text);
        }
        "hash" => {
            let items: Vec<(String, String)> = conn
                .hgetall(&key)
                .await
                .map_err(|e| format!("读取 Hash 失败: {e}"))?;
            detail.size = items.len() as i64;
            detail.hash = Some(
                items
                    .into_iter()
                    .map(|(field, value)| RedisHashField { field, value })
                    .collect(),
            );
        }
        "list" => {
            let len: i64 = redis::cmd("LLEN")
                .arg(&key)
                .query_async(&mut conn)
                .await
                .unwrap_or(0);
            detail.size = len;
            let end = if len <= 0 { -1 } else { (len.min(500) - 1).max(0) };
            let items: Vec<Value> = redis::cmd("LRANGE")
                .arg(&key)
                .arg(0)
                .arg(end)
                .query_async(&mut conn)
                .await
                .unwrap_or_default();
            detail.list = Some(bulk_strings(items));
        }
        "set" => {
            let items: Vec<Value> = redis::cmd("SMEMBERS")
                .arg(&key)
                .query_async(&mut conn)
                .await
                .unwrap_or_default();
            let members = bulk_strings(items);
            detail.size = members.len() as i64;
            detail.set = Some(members);
        }
        "zset" => {
            let items: Vec<Value> = redis::cmd("ZRANGE")
                .arg(&key)
                .arg(0)
                .arg(499)
                .arg("WITHSCORES")
                .query_async(&mut conn)
                .await
                .unwrap_or_default();
            let mut members = Vec::new();
            let mut i = 0;
            while i + 1 < items.len() {
                members.push(RedisZsetMember {
                    member: value_to_string(&items[i]),
                    score: value_to_string(&items[i + 1]).parse().unwrap_or(0.0),
                });
                i += 2;
            }
            detail.size = members.len() as i64;
            detail.zset = Some(members);
        }
        other => return Err(format!("暂不支持编辑类型: {other}")),
    }
    Ok(detail)
}

#[tauri::command]
pub async fn redis_create_key(cfg: RedisCfg, spec: RedisKeySpec) -> Result<String, String> {
    let key = spec.key.trim();
    if key.is_empty() {
        return Err("请填写 Key 名称".into());
    }
    let mut conn = connect(&cfg).await?;
    let exists: bool = conn.exists(key).await.map_err(|e| format!("检查 Key 失败: {e}"))?;
    if exists {
        return Err("Key 已存在".into());
    }
    match spec.key_type.as_str() {
        "string" => {
            let val = spec.string_value.unwrap_or_default();
            let _: () = conn
                .set(key, val)
                .await
                .map_err(|e| format!("创建 String 失败: {e}"))?;
        }
        "hash" => {
            let fields = spec.hash.unwrap_or_default();
            if fields.is_empty() {
                return Err("请至少添加一个 Hash 字段".into());
            }
            for item in fields {
                let _: () = conn
                    .hset(key, item.field, item.value)
                    .await
                    .map_err(|e| format!("创建 Hash 失败: {e}"))?;
            }
        }
        "list" => {
            let items = spec.list.unwrap_or_default();
            if items.is_empty() {
                return Err("请至少添加一个 List 元素".into());
            }
            let _: i64 = conn
                .rpush(key, items)
                .await
                .map_err(|e| format!("创建 List 失败: {e}"))?;
        }
        "set" => {
            let items = spec.set.unwrap_or_default();
            if items.is_empty() {
                return Err("请至少添加一个 Set 成员".into());
            }
            let _: i64 = conn
                .sadd(key, items)
                .await
                .map_err(|e| format!("创建 Set 失败: {e}"))?;
        }
        "zset" => {
            let items = spec.zset.unwrap_or_default();
            if items.is_empty() {
                return Err("请至少添加一个 ZSet 成员".into());
            }
            for item in items {
                let _: i64 = conn
                    .zadd(key, item.member, item.score)
                    .await
                    .map_err(|e| format!("创建 ZSet 失败: {e}"))?;
            }
        }
        other => return Err(format!("暂不支持创建类型: {other}")),
    }
    apply_ttl(&mut conn, key, spec.ttl).await?;
    Ok("创建成功".into())
}

#[tauri::command]
pub async fn redis_save_string(
    cfg: RedisCfg,
    key: String,
    value: String,
    keep_ttl: bool,
) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    let ttl = if keep_ttl { key_ttl(&mut conn, &key).await } else { -1 };
    let _: () = conn
        .set(&key, value)
        .await
        .map_err(|e| format!("保存失败: {e}"))?;
    if keep_ttl && ttl > 0 {
        apply_ttl(&mut conn, &key, Some(ttl)).await?;
    }
    Ok("已保存".into())
}

#[tauri::command]
pub async fn redis_delete_key(cfg: RedisCfg, key: String) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    let n: i64 = conn.del(&key).await.map_err(|e| format!("删除失败: {e}"))?;
    if n == 0 {
        return Err("Key 不存在".into());
    }
    Ok("已删除".into())
}

#[tauri::command]
pub async fn redis_rename_key(cfg: RedisCfg, key: String, new_key: String) -> Result<String, String> {
    let new_key = new_key.trim();
    if new_key.is_empty() {
        return Err("请填写新名称".into());
    }
    let mut conn = connect(&cfg).await?;
    redis::cmd("RENAME")
        .arg(&key)
        .arg(new_key)
        .query_async::<()>(&mut conn)
        .await
        .map_err(|e| format!("重命名失败: {e}"))?;
    Ok("已重命名".into())
}

#[tauri::command]
pub async fn redis_set_ttl(cfg: RedisCfg, key: String, ttl: i64) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    if ttl < 0 {
        redis::cmd("PERSIST")
            .arg(&key)
            .query_async::<i64>(&mut conn)
            .await
            .map_err(|e| format!("取消过期失败: {e}"))?;
        return Ok("已设为永久".into());
    }
    if ttl == 0 {
        return Err("TTL 需大于 0，或使用永久".into());
    }
    apply_ttl(&mut conn, &key, Some(ttl)).await?;
    Ok("TTL 已更新".into())
}

#[tauri::command]
pub async fn redis_flush_db(cfg: RedisCfg) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    redis::cmd("FLUSHDB")
        .query_async::<String>(&mut conn)
        .await
        .map_err(|e| format!("清空数据库失败: {e}"))?;
    Ok("当前库已清空".into())
}

#[tauri::command]
pub async fn redis_add_member(
    cfg: RedisCfg,
    key_type: String,
    op: RedisMemberOp,
) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    match key_type.as_str() {
        "hash" => {
            let field = op.field.filter(|s| !s.is_empty()).ok_or("请填写字段名")?;
            let value = op.value.unwrap_or_default();
            let _: () = conn
                .hset(&op.key, field, value)
                .await
                .map_err(|e| format!("写入 Hash 失败: {e}"))?;
        }
        "list" => {
            let value = op.value.unwrap_or_default();
            let _: i64 = conn
                .rpush(&op.key, value)
                .await
                .map_err(|e| format!("写入 List 失败: {e}"))?;
        }
        "set" => {
            let value = op.value.filter(|s| !s.is_empty()).ok_or("请填写成员")?;
            let _: i64 = conn
                .sadd(&op.key, value)
                .await
                .map_err(|e| format!("写入 Set 失败: {e}"))?;
        }
        "zset" => {
            let member = op.value.filter(|s| !s.is_empty()).ok_or("请填写成员")?;
            let score = op.score.unwrap_or(0.0);
            let _: i64 = conn
                .zadd(&op.key, member, score)
                .await
                .map_err(|e| format!("写入 ZSet 失败: {e}"))?;
        }
        _ => return Err("当前类型不支持添加成员".into()),
    }
    Ok("已添加".into())
}

#[tauri::command]
pub async fn redis_update_member(
    cfg: RedisCfg,
    key_type: String,
    op: RedisMemberOp,
) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    match key_type.as_str() {
        "hash" => {
            let field = op.field.filter(|s| !s.is_empty()).ok_or("请填写字段名")?;
            let value = op.value.unwrap_or_default();
            let _: () = conn
                .hset(&op.key, field, value)
                .await
                .map_err(|e| format!("更新 Hash 失败: {e}"))?;
        }
        "list" => {
            let index = op.index.ok_or("缺少索引")?;
            let value = op.value.unwrap_or_default();
            redis::cmd("LSET")
                .arg(&op.key)
                .arg(index)
                .arg(value)
                .query_async::<()>(&mut conn)
                .await
                .map_err(|e| format!("更新 List 失败: {e}"))?;
        }
        "zset" => {
            let member = op.value.filter(|s| !s.is_empty()).ok_or("请填写成员")?;
            let score = op.score.unwrap_or(0.0);
            let _: i64 = conn
                .zadd(&op.key, member, score)
                .await
                .map_err(|e| format!("更新 ZSet 失败: {e}"))?;
        }
        _ => return Err("当前类型不支持更新成员".into()),
    }
    Ok("已更新".into())
}

#[tauri::command]
pub async fn redis_remove_member(
    cfg: RedisCfg,
    key_type: String,
    op: RedisMemberOp,
) -> Result<String, String> {
    let mut conn = connect(&cfg).await?;
    match key_type.as_str() {
        "hash" => {
            let field = op.field.filter(|s| !s.is_empty()).ok_or("请填写字段名")?;
            let _: i64 = conn
                .hdel(&op.key, field)
                .await
                .map_err(|e| format!("删除 Hash 字段失败: {e}"))?;
        }
        "list" => {
            let value = op.value.unwrap_or_default();
            let _: i64 = redis::cmd("LREM")
                .arg(&op.key)
                .arg(1)
                .arg(value)
                .query_async(&mut conn)
                .await
                .map_err(|e| format!("删除 List 元素失败: {e}"))?;
        }
        "set" => {
            let value = op.value.filter(|s| !s.is_empty()).ok_or("请填写成员")?;
            let _: i64 = conn
                .srem(&op.key, value)
                .await
                .map_err(|e| format!("删除 Set 成员失败: {e}"))?;
        }
        "zset" => {
            let member = op.value.filter(|s| !s.is_empty()).ok_or("请填写成员")?;
            let _: i64 = conn
                .zrem(&op.key, member)
                .await
                .map_err(|e| format!("删除 ZSet 成员失败: {e}"))?;
        }
        _ => return Err("当前类型不支持删除成员".into()),
    }
    Ok("已删除".into())
}
