use crate::settings::open_app_db;
use parking_lot::Mutex;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const LOCAL_OWNER: &str = "local";
static OWNER: Mutex<String> = Mutex::new(String::new());

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionProfile {
    pub id: String,
    pub profile_type: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    pub database: Option<String>,
    pub redis_db: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ProfilesBundle {
    pub ftp: Vec<ConnectionProfile>,
    pub mysql: Vec<ConnectionProfile>,
    pub redis: Vec<ConnectionProfile>,
    pub extra: Vec<ConnectionProfile>,
}

fn row_to_profile(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConnectionProfile> {
    let raw_pass: String = row.get(6)?;
    let raw_db: Option<String> = row.get(7)?;
    let password = crate::crypto::local_decrypt(&raw_pass).unwrap_or(raw_pass);
    let database = raw_db.map(|d| crate::crypto::local_decrypt(&d).unwrap_or(d));
    Ok(ConnectionProfile {
        id: row.get(0)?,
        profile_type: row.get(1)?,
        name: row.get(2)?,
        host: row.get(3)?,
        port: row.get(4)?,
        username: row.get(5)?,
        password,
        database,
        redis_db: row.get(8)?,
    })
}

pub(crate) fn current_owner() -> String {
    let guard = OWNER.lock();
    let trimmed = guard.trim();
    if trimmed.is_empty() {
        LOCAL_OWNER.to_string()
    } else {
        trimmed.to_string()
    }
}

fn seed_defaults(conn: &rusqlite::Connection) -> Result<(), String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM connection_profiles", [], |r| r.get(0))
        .map_err(|e| format!("查询连接配置失败: {e}"))?;
    if count > 0 {
        return Ok(());
    }
    let defaults = [
        ConnectionProfile {
            id: Uuid::new_v4().to_string(),
            profile_type: "mysql".into(),
            name: "本地 MySQL".into(),
            host: "127.0.0.1".into(),
            port: 3306,
            username: "root".into(),
            password: "root".into(),
            database: None,
            redis_db: None,
        },
        ConnectionProfile {
            id: Uuid::new_v4().to_string(),
            profile_type: "redis".into(),
            name: "本地 Redis".into(),
            host: "127.0.0.1".into(),
            port: 6379,
            username: String::new(),
            password: String::new(),
            database: None,
            redis_db: Some(0),
        },
    ];
    for p in defaults {
        upsert_profile(conn, &p)?;
    }
    Ok(())
}

fn upsert_profile(conn: &rusqlite::Connection, p: &ConnectionProfile) -> Result<(), String> {
    save_owned(conn, p, &current_owner())
}

pub(crate) fn save_owned(conn: &rusqlite::Connection, p: &ConnectionProfile, owner: &str) -> Result<(), String> {
    let enc_pass = crate::crypto::local_encrypt(&p.password)?;
    let enc_db = match &p.database {
        Some(db) if !db.is_empty() => {
            Some(crate::crypto::local_encrypt(db)?)
        }
        other => other.clone(),
    };
    let changed = conn.execute(
        "INSERT INTO connection_profiles
         (id, profile_type, name, host, port, username, password, database, redis_db, owner_id)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
         ON CONFLICT(id) DO UPDATE SET
           profile_type=excluded.profile_type, name=excluded.name, host=excluded.host,
           port=excluded.port, username=excluded.username, password=excluded.password,
           database=excluded.database, redis_db=excluded.redis_db,
           owner_id=CASE WHEN connection_profiles.owner_id = '' THEN excluded.owner_id ELSE connection_profiles.owner_id END
         WHERE connection_profiles.owner_id = '' OR connection_profiles.owner_id = excluded.owner_id",
        params![
            p.id,
            p.profile_type,
            p.name,
            p.host,
            p.port,
            p.username,
            enc_pass,
            enc_db,
            p.redis_db,
            owner,
        ],
    )
    .map_err(|e| format!("保存连接配置失败: {e}"))?;
    if changed != 1 { return Err("连接归属冲突，未保存".into()); }
    Ok(())
}

fn empty_bundle() -> ProfilesBundle {
    ProfilesBundle {
        ftp: Vec::new(),
        mysql: Vec::new(),
        redis: Vec::new(),
        extra: Vec::new(),
    }
}

pub(crate) fn load_owned(conn: &rusqlite::Connection, owner: &str) -> Result<ProfilesBundle, String> {
    if owner.is_empty() {
        return Ok(empty_bundle());
    }
    let mut stmt = conn
        .prepare(
            "SELECT id, profile_type, name, host, port, username, password, database, redis_db
             FROM connection_profiles WHERE owner_id = ?1 ORDER BY created_at ASC",
        )
        .map_err(|e| format!("查询连接配置失败: {e}"))?;
    let rows = stmt
        .query_map([owner], row_to_profile)
        .map_err(|e| format!("查询连接配置失败: {e}"))?;
    let mut ftp = Vec::new();
    let mut mysql = Vec::new();
    let mut redis = Vec::new();
    let mut extra = Vec::new();
    for row in rows {
        let p = row.map_err(|e| format!("读取连接配置失败: {e}"))?;
        match p.profile_type.as_str() {
            "ftp" | "ssh" | "telnet" | "rdp" | "serial" | "ssh-tunnel" => ftp.push(p),
            "mysql" | "mariadb" => mysql.push(p),
            "redis" => redis.push(p),
            _ => extra.push(p),
        }
    }
    Ok(ProfilesBundle {
        ftp,
        mysql,
        redis,
        extra,
    })
}

#[tauri::command]
pub fn load_profiles() -> Result<ProfilesBundle, String> {
    let owner = current_owner();
    let conn = open_app_db()?;
    load_owned(&conn, &owner)
}

#[tauri::command]
pub fn profiles_set_owner(owner_id: String) -> Result<ProfilesBundle, String> {
    let raw = owner_id.trim();
    let owner = if raw.is_empty() {
        LOCAL_OWNER.to_string()
    } else {
        raw.to_string()
    };
    *OWNER.lock() = owner.clone();
    let conn = open_app_db()?;
    if owner == LOCAL_OWNER {
        return load_owned(&conn, &owner);
    }
    let mine: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM connection_profiles WHERE owner_id = ?1",
            [&owner],
            |r| r.get(0),
        )
        .map_err(|e| format!("查询连接配置失败: {e}"))?;
    if mine == 0 {
        conn.execute(
            "UPDATE connection_profiles SET owner_id = ?1 WHERE owner_id = ''",
            [&owner],
        )
        .map_err(|e| format!("归集连接失败: {e}"))?;
    }
    let still: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM connection_profiles WHERE owner_id = ?1",
            [&owner],
            |r| r.get(0),
        )
        .map_err(|e| format!("查询连接配置失败: {e}"))?;
    if still == 0 {
        seed_defaults(&conn)?;
        conn.execute(
            "UPDATE connection_profiles SET owner_id = ?1 WHERE owner_id = ''",
            [&owner],
        )
        .map_err(|e| format!("归集连接失败: {e}"))?;
    }
    load_owned(&conn, &owner)
}

#[tauri::command]
pub fn save_profile(profile: ConnectionProfile) -> Result<(), String> {
    let conn = open_app_db()?;
    upsert_profile(&conn, &profile)
}

#[tauri::command]
pub fn delete_profile(id: String) -> Result<(), String> {
    let owner = current_owner();
    let conn = open_app_db()?;
    conn.execute(
        "DELETE FROM connection_profiles WHERE id = ?1 AND owner_id = ?2",
        params![id, owner],
    )
    .map_err(|e| format!("删除连接配置失败: {e}"))?;
    Ok(())
}

/// 安装软件后更新 MySQL/Redis 连接配置
pub fn upsert_service_profile(
    profile_type: &str,
    name: &str,
    host: &str,
    port: u16,
    username: &str,
    password: &str,
    redis_db: Option<i64>,
) -> Result<(), String> {
    let conn = open_app_db()?;
    let owner = current_owner();
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM connection_profiles WHERE profile_type = ?1 AND host = ?2 AND port = ?3 AND owner_id = ?4 LIMIT 1",
            params![profile_type, host, port, owner],
            |r| r.get(0),
        )
        .ok();
    let profile = ConnectionProfile {
        id: existing.unwrap_or_else(|| Uuid::new_v4().to_string()),
        profile_type: profile_type.into(),
        name: name.into(),
        host: host.into(),
        port,
        username: username.into(),
        password: password.into(),
        database: None,
        redis_db,
    };
    upsert_profile(&conn, &profile)
}
