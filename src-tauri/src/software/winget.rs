use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::process::Stdio;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use crate::settings::app_data_dir;
use crate::win_process::sys_cmd;

const CACHE_TTL: Duration = Duration::from_secs(300);

struct WingetCache {
    ids: HashSet<String>,
    fetched_at: Instant,
}

static WINGET_IDS: LazyLock<Mutex<Option<WingetCache>>> = LazyLock::new(|| Mutex::new(None));

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstalledPackagesFile {
    pub updated_at: Option<String>,
    pub package_ids: Vec<String>,
}

fn installed_file_path() -> std::path::PathBuf {
    app_data_dir().join("installed_packages.json")
}

pub fn load_installed_from_disk() -> HashSet<String> {
    let path = installed_file_path();
    let Ok(text) = fs::read_to_string(&path) else {
        return HashSet::new();
    };
    serde_json::from_str::<InstalledPackagesFile>(&text)
        .map(|f| f.package_ids.into_iter().collect())
        .unwrap_or_default()
}

pub fn save_installed_to_disk(ids: &HashSet<String>) {
    let path = installed_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let payload = InstalledPackagesFile {
        updated_at: Some(chrono_lite_now()),
        package_ids: ids.iter().cloned().collect(),
    };
    if let Ok(text) = serde_json::to_string_pretty(&payload) {
        let _ = fs::write(path, text);
    }
}

fn chrono_lite_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    secs.to_string()
}

fn run_winget_list() -> Result<String, String> {
    if !cfg!(windows) {
        return Err("当前系统不支持 winget".into());
    }
    let out = sys_cmd("winget")
        .args(["list", "--disable-interactivity"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("执行 winget 失败: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if out.status.success() || !stdout.trim().is_empty() {
        Ok(stdout.into_owned())
    } else {
        Err(format!(
            "winget 错误: {}",
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}

fn parse_package_ids(output: &str) -> HashSet<String> {
    let mut ids = HashSet::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("名称") || line.starts_with("Name") {
            continue;
        }
        // winget 表格行通常包含包 ID（含点号，如 Oracle.MySQL）
        for token in line.split_whitespace() {
            if token.contains('.') && !token.chars().all(|c| c.is_ascii_digit() || c == '.') {
                ids.insert(token.to_string());
            }
        }
    }
    ids
}

/// 读取已安装包 ID；默认用磁盘缓存，refresh=true 时执行一次 winget list
pub fn installed_package_ids(refresh: bool) -> HashSet<String> {
    if !refresh {
        if let Some(cache) = WINGET_IDS.lock().as_ref() {
            if cache.fetched_at.elapsed() < CACHE_TTL {
                return cache.ids.clone();
            }
        }
        let disk = load_installed_from_disk();
        if !disk.is_empty() {
            *WINGET_IDS.lock() = Some(WingetCache {
                ids: disk.clone(),
                fetched_at: Instant::now(),
            });
            return disk;
        }
        return HashSet::new();
    }

    match run_winget_list() {
        Ok(output) => {
            let ids = parse_package_ids(&output);
            save_installed_to_disk(&ids);
            *WINGET_IDS.lock() = Some(WingetCache {
                ids: ids.clone(),
                fetched_at: Instant::now(),
            });
            ids
        }
        Err(_) => load_installed_from_disk(),
    }
}

#[allow(dead_code)]
pub fn is_package_installed(package_id: &str, refresh: bool) -> bool {
    installed_package_ids(refresh).contains(package_id)
}

pub fn run_winget(args: &[&str]) -> Result<String, String> {
    if !cfg!(windows) {
        return Err("当前系统不支持 winget".into());
    }
    let out = sys_cmd("winget")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("执行 winget 失败: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if out.status.success() {
        Ok(stdout.into_owned())
    } else {
        Err(format!("winget 错误: {stderr}"))
    }
}
