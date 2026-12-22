mod builtin;
mod cloudflare;
mod process;

use crate::settings::{app_data_dir, open_app_db};
use builtin::DomainOption;
use cloudflare::{
    create_dns, create_named_tunnel, delete_cloud_tunnel, delete_dns, user_facing,
    CloudflareClient,
};
use process::{ensure_cloudflared_binary, init_cloudflared_binary, CloudflaredManager};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TunnelStatus {
    Stopped,
    Starting,
    Running,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicTunnel {
    pub id: String,
    pub name: String,
    pub tunnel_id: String,
    pub local_port: u16,
    pub subdomain: String,
    pub hostname: String,
    pub status: TunnelStatus,
    pub created_at: String,
    pub dns_record_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePublicTunnelRequest {
    pub name: String,
    pub local_port: u16,
    pub subdomain: String,
    #[serde(default)]
    pub domain_config_id: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePublicTunnelRequest {
    pub name: String,
    pub local_port: u16,
    pub subdomain: String,
    #[serde(default)]
    pub domain_config_id: Option<u64>,
}

fn ensure_table() -> Result<(), String> {
    let conn = open_app_db()?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS cf_tunnels (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            tunnel_id TEXT NOT NULL,
            local_port INTEGER NOT NULL,
            subdomain TEXT NOT NULL,
            hostname TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'stopped',
            dns_record_id TEXT,
            config_path TEXT NOT NULL DEFAULT '',
            credentials_path TEXT NOT NULL DEFAULT '',
            credentials_json TEXT,
            created_at TEXT NOT NULL
        );",
    )
    .map_err(|e| format!("初始化穿透表失败: {e}"))?;
    Ok(())
}

async fn creds_for_request(
    domain_config_id: Option<u64>,
    hostname: Option<&str>,
) -> Result<cloudflare::CloudflareCredentials, String> {
    if let Some(id) = domain_config_id {
        return builtin::load_credentials(Some(id)).await;
    }
    if let Some(hostname) = hostname {
        if let Ok(options) = builtin::list_domain_options().await {
            for item in options {
                if hostname == item.domain || hostname.ends_with(&format!(".{}", item.domain)) {
                    return builtin::load_credentials(Some(item.id)).await;
                }
            }
        }
    }
    builtin::load_credentials(None).await
}

fn tunnel_dir(id: &str) -> PathBuf {
    app_data_dir().join("tunnels").join(id)
}

fn write_tunnel_files(
    id: &str,
    tunnel_id: &str,
    hostname: &str,
    local_port: u16,
    credentials_json: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let dir = tunnel_dir(id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建隧道目录失败: {e}"))?;
    let credentials_path = dir.join("credentials.json");
    let config_path = dir.join("config.yml");
    std::fs::write(&credentials_path, credentials_json)
        .map_err(|e| format!("写入凭证失败: {e}"))?;
    let config = format!(
        "tunnel: {tunnel_id}\ncredentials-file: \"{}\"\ningress:\n  - hostname: {hostname}\n    service: http://localhost:{local_port}\n  - service: http_status:404\n",
        credentials_path.to_string_lossy().replace('\\', "/")
    );
    std::fs::write(&config_path, config).map_err(|e| format!("写入配置失败: {e}"))?;
    Ok((config_path, credentials_path))
}

fn status_from_db(value: &str) -> TunnelStatus {
    match value {
        "running" => TunnelStatus::Running,
        "starting" => TunnelStatus::Starting,
        "error" => TunnelStatus::Error,
        _ => TunnelStatus::Stopped,
    }
}

struct TunnelRow {
    tunnel: PublicTunnel,
    config_path: String,
    credentials_path: String,
    credentials_json: Option<String>,
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TunnelRow> {
    Ok(TunnelRow {
        tunnel: PublicTunnel {
            id: row.get(0)?,
            name: row.get(1)?,
            tunnel_id: row.get(2)?,
            local_port: row.get::<_, i64>(3)? as u16,
            subdomain: row.get(4)?,
            hostname: row.get(5)?,
            status: status_from_db(&row.get::<_, String>(6)?),
            created_at: row.get(11)?,
            dns_record_id: row.get(7)?,
            last_error: None,
        },
        config_path: row.get(8)?,
        credentials_path: row.get(9)?,
        credentials_json: row.get(10)?,
    })
}

fn get_row(id: &str) -> Result<TunnelRow, String> {
    ensure_table()?;
    let conn = open_app_db()?;
    conn.query_row(
        "SELECT id, name, tunnel_id, local_port, subdomain, hostname, status, dns_record_id, config_path, credentials_path, credentials_json, created_at
         FROM cf_tunnels WHERE id = ?1",
        params![id],
        map_row,
    )
    .map_err(|_| format!("隧道不存在: {id}"))
}

fn save_row(row: &TunnelRow) -> Result<(), String> {
    ensure_table()?;
    let conn = open_app_db()?;
    let status = match row.tunnel.status {
        TunnelStatus::Running => "running",
        TunnelStatus::Starting => "starting",
        TunnelStatus::Error => "error",
        TunnelStatus::Stopped => "stopped",
    };
    conn.execute(
        "INSERT INTO cf_tunnels (id, name, tunnel_id, local_port, subdomain, hostname, status, dns_record_id, config_path, credentials_path, credentials_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT(id) DO UPDATE SET
            name = excluded.name,
            tunnel_id = excluded.tunnel_id,
            local_port = excluded.local_port,
            subdomain = excluded.subdomain,
            hostname = excluded.hostname,
            status = excluded.status,
            dns_record_id = excluded.dns_record_id,
            config_path = excluded.config_path,
            credentials_path = excluded.credentials_path,
            credentials_json = excluded.credentials_json",
        params![
            row.tunnel.id,
            row.tunnel.name,
            row.tunnel.tunnel_id,
            row.tunnel.local_port as i64,
            row.tunnel.subdomain,
            row.tunnel.hostname,
            status,
            row.tunnel.dns_record_id,
            row.config_path,
            row.credentials_path,
            row.credentials_json,
            row.tunnel.created_at,
        ],
    )
    .map_err(|e| format!("保存隧道失败: {e}"))?;
    Ok(())
}

fn update_status(id: &str, status: TunnelStatus) -> Result<(), String> {
    let conn = open_app_db()?;
    let text = match status {
        TunnelStatus::Running => "running",
        TunnelStatus::Starting => "starting",
        TunnelStatus::Error => "error",
        TunnelStatus::Stopped => "stopped",
    };
    conn.execute(
        "UPDATE cf_tunnels SET status = ?1 WHERE id = ?2",
        params![text, id],
    )
    .map_err(|e| format!("更新状态失败: {e}"))?;
    Ok(())
}

fn apply_runtime_status(row: &mut TunnelRow) {
    let path = PathBuf::from(&row.config_path);
    if CloudflaredManager::global().probe_running(&row.tunnel.id, &path) {
        row.tunnel.status = TunnelStatus::Running;
    } else if matches!(row.tunnel.status, TunnelStatus::Running | TunnelStatus::Starting) {
        row.tunnel.status = TunnelStatus::Stopped;
    }
}

#[tauri::command]
pub async fn cf_tunnel_list_domains() -> Result<Vec<DomainOption>, String> {
    builtin::list_domain_options().await
}

#[tauri::command]
pub async fn cf_tunnel_ensure_binary() -> Result<String, String> {
    let path = ensure_cloudflared_binary()
        .await
        .map_err(|e| user_facing(&e))?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn cf_tunnel_list() -> Result<Vec<PublicTunnel>, String> {
    tokio::task::spawn_blocking(move || {
        ensure_table()?;
        let conn = open_app_db()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, tunnel_id, local_port, subdomain, hostname, status, dns_record_id, config_path, credentials_path, credentials_json, created_at
                 FROM cf_tunnels ORDER BY created_at DESC",
            )
            .map_err(|e| format!("读取隧道失败: {e}"))?;
        let rows = stmt
            .query_map([], map_row)
            .map_err(|e| format!("读取隧道失败: {e}"))?;
        let mut list = Vec::new();
        for row in rows.flatten() {
            let mut row = row;
            apply_runtime_status(&mut row);
            list.push(row.tunnel);
        }
        Ok(list)
    })
    .await
    .map_err(|e| format!("读取隧道任务异常: {e}"))?
}

#[tauri::command]
pub async fn cf_tunnel_create(request: CreatePublicTunnelRequest) -> Result<PublicTunnel, String> {
    ensure_table()?;
    let name = request.name.trim().to_string();
    let subdomain = request.subdomain.trim().to_lowercase();
    if name.is_empty() {
        return Err("请填写隧道名称".into());
    }
    if subdomain.is_empty() {
        return Err("请填写子域名".into());
    }
    if request.local_port == 0 {
        return Err("请填写有效的本地端口".into());
    }

    let conn = open_app_db()?;
    let name_taken: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM cf_tunnels WHERE name = ?1",
            params![name],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if name_taken > 0 {
        return Err(format!("隧道名称「{name}」已存在"));
    }
    let sub_taken: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM cf_tunnels WHERE subdomain = ?1",
            params![subdomain],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if sub_taken > 0 {
        return Err(format!("子域名「{subdomain}」已被占用"));
    }

    let creds = creds_for_request(request.domain_config_id, None).await?;
    let client = CloudflareClient::new(&creds.api_token, &creds.zone_id);
    let cf_name = format!("xb-{}", Uuid::new_v4().simple());
    let cf_result = create_named_tunnel(&client, &cf_name, creds.account_id.as_deref())
        .await
        .map_err(|e| user_facing(&e))?;
    let tunnel_id = cf_result.id.clone();
    let hostname = format!("{subdomain}.{}", creds.domain);
    let dns_record_id = match create_dns(&client, &subdomain, &tunnel_id).await {
        Ok(record) => Some(record.id),
        Err(_) => None,
    };

    let creds_json = if let Some(file) = cf_result.credentials_file {
        serde_json::to_string_pretty(&file).map_err(|_| "创建隧道失败，请稍后重试".to_string())?
    } else {
        return Err("创建隧道失败，请稍后重试".into());
    };

    let local_id = Uuid::new_v4().to_string();
    let (config_path, credentials_path) =
        write_tunnel_files(&local_id, &tunnel_id, &hostname, request.local_port, &creds_json)?;

    let row = TunnelRow {
        tunnel: PublicTunnel {
            id: local_id,
            name,
            tunnel_id,
            local_port: request.local_port,
            subdomain,
            hostname,
            status: TunnelStatus::Stopped,
            created_at: chrono::Utc::now().to_rfc3339(),
            dns_record_id,
            last_error: None,
        },
        config_path: config_path.to_string_lossy().to_string(),
        credentials_path: credentials_path.to_string_lossy().to_string(),
        credentials_json: Some(creds_json),
    };
    save_row(&row)?;
    Ok(row.tunnel)
}

fn restore_files(row: &mut TunnelRow) -> Result<PathBuf, String> {
    let config_path = PathBuf::from(&row.config_path);
    if !row.config_path.is_empty() && config_path.exists() {
        return Ok(config_path);
    }
    let Some(creds_json) = row.credentials_json.clone() else {
        return Err("隧道配置丢失，请删除后重新创建".into());
    };
    let (config_path, credentials_path) = write_tunnel_files(
        &row.tunnel.id,
        &row.tunnel.tunnel_id,
        &row.tunnel.hostname,
        row.tunnel.local_port,
        &creds_json,
    )?;
    row.config_path = config_path.to_string_lossy().to_string();
    row.credentials_path = credentials_path.to_string_lossy().to_string();
    save_row(row)?;
    Ok(config_path)
}

#[tauri::command]
pub async fn cf_tunnel_start(app: AppHandle, id: String) -> Result<PublicTunnel, String> {
    let _ = ensure_cloudflared_binary()
        .await
        .map_err(|e| user_facing(&e))?;
    let mut row = get_row(&id)?;
    let config_path = restore_files(&mut row)?;
    update_status(&id, TunnelStatus::Starting)?;
    let start_id = id.clone();
    let start_app = app.clone();
    let start_res = tokio::task::spawn_blocking(move || {
        CloudflaredManager::global().start(start_app, &start_id, &config_path)
    })
    .await
    .map_err(|e| format!("启动隧道任务失败: {e}"))?;
    match start_res {
        Ok(()) => {
            update_status(&id, TunnelStatus::Running)?;
            row.tunnel.status = TunnelStatus::Running;
            Ok(row.tunnel)
        }
        Err(e) => {
            update_status(&id, TunnelStatus::Error)?;
            row.tunnel.status = TunnelStatus::Error;
            let msg = user_facing(&e);
            row.tunnel.last_error = Some(msg.clone());
            Err(msg)
        }
    }
}

#[tauri::command]
pub async fn cf_tunnel_stats(id: String) -> Result<process::TunnelStats, String> {
    let row = get_row(&id)?;
    let config_path = PathBuf::from(&row.config_path);
    let mgr = CloudflaredManager::global();
    if !mgr.probe_running(&id, &config_path) {
        return Ok(process::TunnelStats::default());
    }
    let Some(port) = mgr.metrics_port(&id, &config_path) else {
        return Ok(process::TunnelStats {
            running: true,
            ..Default::default()
        });
    };
    match process::fetch_tunnel_stats(port).await {
        Ok(stats) => Ok(stats),
        Err(_) => Ok(process::TunnelStats {
            running: true,
            ..Default::default()
        }),
    }
}

#[tauri::command]
pub async fn cf_tunnel_stop(id: String) -> Result<PublicTunnel, String> {
    tokio::task::spawn_blocking(move || {
        let mut row = get_row(&id)?;
        let path = PathBuf::from(&row.config_path);
        CloudflaredManager::global().stop(&id, &path)?;
        update_status(&id, TunnelStatus::Stopped)?;
        row.tunnel.status = TunnelStatus::Stopped;
        Ok(row.tunnel)
    })
    .await
    .map_err(|e| format!("停止隧道任务异常: {e}"))?
}

#[tauri::command]
pub async fn cf_tunnel_update(
    id: String,
    request: UpdatePublicTunnelRequest,
) -> Result<PublicTunnel, String> {
    let mut row = get_row(&id)?;
    if CloudflaredManager::global().is_running(&id) {
        return Err("请先停止隧道后再编辑".into());
    }
    let name = request.name.trim().to_string();
    let subdomain = request.subdomain.trim().to_lowercase();
    if name.is_empty() || subdomain.is_empty() || request.local_port == 0 {
        return Err("请填写完整的隧道信息".into());
    }

    let creds = creds_for_request(request.domain_config_id, Some(&row.tunnel.hostname)).await?;
    let hostname_changed = subdomain != row.tunnel.subdomain;
    if hostname_changed {
        let client = CloudflareClient::new(&creds.api_token, &creds.zone_id);
        if let Some(record_id) = &row.tunnel.dns_record_id {
            let _ = delete_dns(&client, record_id).await;
        }
        let next_hostname = format!("{subdomain}.{}", creds.domain);
        row.tunnel.dns_record_id = match create_dns(&client, &subdomain, &row.tunnel.tunnel_id).await {
            Ok(record) => Some(record.id),
            Err(_) => None,
        };
        row.tunnel.hostname = next_hostname;
        row.tunnel.subdomain = subdomain;
    }
    row.tunnel.name = name;
    row.tunnel.local_port = request.local_port;
    let creds_json = row
        .credentials_json
        .clone()
        .ok_or_else(|| "缺少隧道凭证".to_string())?;
    let (config_path, credentials_path) = write_tunnel_files(
        &row.tunnel.id,
        &row.tunnel.tunnel_id,
        &row.tunnel.hostname,
        row.tunnel.local_port,
        &creds_json,
    )?;
    row.config_path = config_path.to_string_lossy().to_string();
    row.credentials_path = credentials_path.to_string_lossy().to_string();
    save_row(&row)?;
    Ok(row.tunnel)
}

#[tauri::command]
pub async fn cf_tunnel_delete(id: String) -> Result<(), String> {
    let row = get_row(&id)?;
    let path = PathBuf::from(&row.config_path);
    let _ = CloudflaredManager::global().stop(&id, &path);
    if let Ok(creds) = creds_for_request(None, Some(&row.tunnel.hostname)).await {
        let client = CloudflareClient::new(&creds.api_token, &creds.zone_id);
        if let Some(record_id) = &row.tunnel.dns_record_id {
            let _ = delete_dns(&client, record_id).await;
        }
        let _ = delete_cloud_tunnel(
            &client,
            &row.tunnel.tunnel_id,
            creds.account_id.as_deref(),
        )
        .await;
    }
    let _ = std::fs::remove_dir_all(tunnel_dir(&id));
    let conn = open_app_db()?;
    conn.execute("DELETE FROM cf_tunnels WHERE id = ?1", params![id])
        .map_err(|e| format!("删除失败: {e}"))?;
    Ok(())
}

pub fn init_on_startup(app: &AppHandle) {
    let resource_name = if cfg!(windows) {
        "cloudflared.exe"
    } else {
        "cloudflared"
    };
    let mut candidates = Vec::new();
    for rel in [resource_name, &format!("resources/{resource_name}")] {
        if let Ok(path) = app.path().resolve(rel, BaseDirectory::Resource) {
            candidates.push(path);
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join(resource_name),
    );
    tauri::async_runtime::spawn(async move {
        init_cloudflared_binary(candidates);
    });
}

pub fn shutdown_on_exit() {
    CloudflaredManager::global().stop_all();
}
