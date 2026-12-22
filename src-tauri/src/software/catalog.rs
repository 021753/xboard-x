use crate::account::upsert_service_profile;
use crate::settings::app_data_dir;
use super::winget::{self, run_winget};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftwareVersion {
    pub id: String,
    pub version: String,
    pub size: String,
    pub release_date: String,
    pub recommended: bool,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftwareItem {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub versions: Vec<SoftwareVersion>,
}

#[derive(Debug, Deserialize)]
pub struct InstallOptions {
    pub username: Option<String>,
    pub password: Option<String>,
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallProgress {
    pub software_id: String,
    pub version: String,
    pub stage: String,
    pub percent: u8,
    pub done: bool,
    pub success: bool,
    pub message: String,
}

struct CatalogCache {
    items: Vec<SoftwareItem>,
    fetched_at: Instant,
}

static CATALOG: LazyLock<Mutex<Option<CatalogCache>>> = LazyLock::new(|| Mutex::new(None));
const CACHE_TTL: Duration = Duration::from_secs(300);

fn catalog_file_path() -> std::path::PathBuf {
    app_data_dir().join("software_catalog.json")
}

fn emit_progress(app: &AppHandle, payload: InstallProgress) {
    let _ = app.emit("install-progress", payload);
}

/// 静态软件目录（版本元数据存本地，不调用 winget）
fn static_catalog() -> Vec<SoftwareItem> {
    vec![
        SoftwareItem {
            id: "mysql".into(),
            name: "MySQL".into(),
            icon: "mysql".into(),
            versions: vec![
                SoftwareVersion {
                    id: "Oracle.MySQL".into(),
                    version: "8.4".into(),
                    size: "约 400 MB".into(),
                    release_date: "2024".into(),
                    recommended: true,
                    installed: false,
                },
                SoftwareVersion {
                    id: "Oracle.MySQL".into(),
                    version: "8.0".into(),
                    size: "约 380 MB".into(),
                    release_date: "2023".into(),
                    recommended: false,
                    installed: false,
                },
            ],
        },
        SoftwareItem {
            id: "redis".into(),
            name: "Redis".into(),
            icon: "redis".into(),
            versions: vec![SoftwareVersion {
                id: "Redis.Redis".into(),
                version: "最新".into(),
                size: "约 15 MB".into(),
                release_date: "2024".into(),
                recommended: true,
                installed: false,
            }],
        },
        SoftwareItem {
            id: "nginx".into(),
            name: "Nginx".into(),
            icon: "nginx".into(),
            versions: vec![SoftwareVersion {
                id: "Nginx.Nginx".into(),
                version: "最新".into(),
                size: "约 5 MB".into(),
                release_date: "2024".into(),
                recommended: true,
                installed: false,
            }],
        },
    ]
}

fn ensure_catalog_file() {
    let path = catalog_file_path();
    if path.exists() {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(&static_catalog()) {
        let _ = fs::write(path, text);
    }
}

fn load_catalog_from_disk() -> Vec<SoftwareItem> {
    ensure_catalog_file();
    let path = catalog_file_path();
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(items) = serde_json::from_str::<Vec<SoftwareItem>>(&text) {
            return items;
        }
    }
    static_catalog()
}

fn apply_installed_flags(items: &mut [SoftwareItem], installed: &std::collections::HashSet<String>) {
    for item in items {
        for ver in &mut item.versions {
            ver.installed = installed.contains(&ver.id);
        }
    }
}

fn build_catalog(refresh_installed: bool) -> Vec<SoftwareItem> {
    let mut items = load_catalog_from_disk();
    let installed = winget::installed_package_ids(refresh_installed);
    apply_installed_flags(&mut items, &installed);
    items
}

#[tauri::command]
pub async fn list_software_catalog(refresh: Option<bool>) -> Result<Vec<SoftwareItem>, String> {
    tokio::task::spawn_blocking(move || list_software_catalog_sync(refresh))
        .await
        .map_err(|e| format!("获取软件目录失败: {e}"))?
}

fn list_software_catalog_sync(refresh: Option<bool>) -> Result<Vec<SoftwareItem>, String> {
    let force = refresh.unwrap_or(false);
    if !force {
        if let Some(c) = CATALOG.lock().as_ref() {
            if c.fetched_at.elapsed() < CACHE_TTL {
                return Ok(c.items.clone());
            }
        }
    }

    // 默认只读本地目录 + 磁盘安装缓存，不阻塞 winget
    let items = build_catalog(force);
    *CATALOG.lock() = Some(CatalogCache {
        items: items.clone(),
        fetched_at: Instant::now(),
    });
    Ok(items)
}

fn package_for(software_id: &str, version: &str) -> Option<(String, String)> {
    let item = static_catalog()
        .into_iter()
        .find(|i| i.id == software_id)?;
    let ver = item
        .versions
        .iter()
        .find(|v| v.version == version)
        .or_else(|| item.versions.first())?;
    Some((ver.id.clone(), item.name.clone()))
}

#[tauri::command]
pub async fn install_software(
    app: AppHandle,
    software_id: String,
    version: String,
    options: Option<InstallOptions>,
) -> Result<String, String> {
    let (package_id, name) = package_for(&software_id, &version)
        .ok_or_else(|| format!("未找到软件: {software_id} {version}"))?;
    let opts = options.unwrap_or(InstallOptions {
        username: Some("root".into()),
        password: Some("root".into()),
        port: Some(if software_id == "redis" { 6379 } else { 3306 }),
    });
    let port = opts.port.unwrap_or(3306);
    let username = opts.username.unwrap_or_else(|| "root".into());
    let password = opts.password.unwrap_or_else(|| "root".into());

    let stages = [
        ("准备安装", 10),
        ("下载中", 40),
        ("安装中", 70),
        ("配置中", 90),
    ];
    for (stage, percent) in stages {
        emit_progress(
            &app,
            InstallProgress {
                software_id: software_id.clone(),
                version: version.clone(),
                stage: stage.into(),
                percent,
                done: false,
                success: false,
                message: format!("正在{stage} {name} {version}..."),
            },
        );
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    let install_result = tokio::task::spawn_blocking(move || {
        run_winget(&[
            "install",
            "--id",
            &package_id,
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
    })
    .await
    .map_err(|e| format!("安装任务失败: {e}"))?;

    match install_result {
        Ok(_) => {
            if software_id == "mysql" {
                let _ = upsert_service_profile(
                    "mysql",
                    &format!("本地 MySQL ({port})"),
                    "127.0.0.1",
                    port,
                    &username,
                    &password,
                    None,
                );
            } else if software_id == "redis" {
                let _ = upsert_service_profile(
                    "redis",
                    &format!("本地 Redis ({port})"),
                    "127.0.0.1",
                    port,
                    "",
                    &password,
                    Some(0),
                );
            }
            emit_progress(
                &app,
                InstallProgress {
                    software_id: software_id.clone(),
                    version: version.clone(),
                    stage: "完成".into(),
                    percent: 100,
                    done: true,
                    success: true,
                    message: format!("{name} {version} 安装成功"),
                },
            );
            *CATALOG.lock() = None;
            winget::installed_package_ids(true);
            Ok(format!("{name} 安装成功"))
        }
        Err(e) => {
            emit_progress(
                &app,
                InstallProgress {
                    software_id,
                    version,
                    stage: "失败".into(),
                    percent: 100,
                    done: true,
                    success: false,
                    message: e.clone(),
                },
            );
            Err(e)
        }
    }
}
