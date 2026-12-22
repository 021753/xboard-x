use crate::settings::{app_data_dir, get_setting, set_setting};
use crate::win_process::sys_cmd;
use super::winget::{self, run_winget};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::process::Stdio;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSummary {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvVersion {
    pub id: String,
    pub label: String,
    pub version: String,
    pub path: Option<String>,
    pub installed: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvRuntimeDetail {
    pub id: String,
    pub label: String,
    pub current_version: Option<String>,
    pub active_version: Option<String>,
    pub versions: Vec<EnvVersion>,
}

#[derive(Debug, Clone)]
struct RuntimeDef {
    id: &'static str,
    label: &'static str,
    exe: &'static str,
    version_arg: &'static str,
    versions: &'static [(&'static str, &'static str)],
}

const RUNTIMES: &[RuntimeDef] = &[
    RuntimeDef {
        id: "java",
        label: "Java",
        exe: "java",
        version_arg: "-version",
        versions: &[
            ("Oracle.JDK.21", "21"),
            ("Oracle.JDK.17", "17"),
            ("Oracle.JDK.11", "11"),
        ],
    },
    RuntimeDef {
        id: "python",
        label: "Python",
        exe: "python",
        version_arg: "--version",
        versions: &[
            ("Python.Python.3.12", "3.12"),
            ("Python.Python.3.11", "3.11"),
            ("Python.Python.3.10", "3.10"),
        ],
    },
    RuntimeDef {
        id: "node",
        label: "Node.js",
        exe: "node",
        version_arg: "-v",
        versions: &[
            ("OpenJS.NodeJS.LTS", "LTS"),
            ("OpenJS.NodeJS", "Current"),
        ],
    },
    RuntimeDef {
        id: "golang",
        label: "Golang",
        exe: "go",
        version_arg: "version",
        versions: &[("GoLang.Go", "1.22")],
    },
    RuntimeDef {
        id: "php",
        label: "PHP",
        exe: "php",
        version_arg: "-v",
        versions: &[("PHP.PHP.8.3", "8.3"), ("PHP.PHP.8.2", "8.2")],
    },
    RuntimeDef {
        id: "rust",
        label: "Rust",
        exe: "rustc",
        version_arg: "--version",
        versions: &[("Rustlang.Rust.MSVC", "stable")],
    },
];

struct EnvCache {
    data: std::collections::HashMap<String, (Instant, EnvRuntimeDetail)>,
}

static ENV_CACHE: LazyLock<Mutex<EnvCache>> = LazyLock::new(|| {
    Mutex::new(EnvCache {
        data: std::collections::HashMap::new(),
    })
});

const CACHE_TTL: Duration = Duration::from_secs(300);

fn env_cache_dir() -> std::path::PathBuf {
    app_data_dir().join("env_cache")
}

fn env_cache_file(runtime: &str) -> std::path::PathBuf {
    env_cache_dir().join(format!("{runtime}.json"))
}

fn normalize_runtime_id(runtime: &str) -> &str {
    match runtime {
        "nodejs" => "node",
        other => other,
    }
}

fn active_key(runtime: &str) -> String {
    format!("env_{runtime}_active")
}

fn path_key(runtime: &str) -> String {
    format!("env_{runtime}_path")
}

fn run_cmd(exe: &str, args: &[&str]) -> Option<String> {
    let out = sys_cmd(exe)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let text = if stdout.trim().is_empty() {
        stderr.into_owned()
    } else {
        stdout.into_owned()
    };
    Some(text.trim().to_string())
}

fn detect_current_version(def: &RuntimeDef) -> Option<String> {
    run_cmd(def.exe, &[def.version_arg])
        .map(|s| s.lines().next().unwrap_or(&s).to_string())
}

/// 从 PATH 命令输出解析目录中的版本号
fn match_catalog_version(runtime_id: &str, version_text: &str) -> Option<String> {
    let text = version_text.to_lowercase();
    match runtime_id {
        "java" => {
            for ver in ["21", "17", "11"] {
                if text.contains(&format!("\"{ver}."))
                    || text.contains(&format!("version \"{ver}"))
                    || text.contains(&format!(" {ver}."))
                {
                    return Some(ver.into());
                }
            }
            None
        }
        "python" => {
            for ver in ["3.12", "3.11", "3.10"] {
                if text.contains(ver) {
                    return Some(ver.into());
                }
            }
            None
        }
        "node" => {
            let trimmed = text.trim_start_matches('v').trim();
            let major: u32 = trimmed.split('.').next()?.parse().ok()?;
            if major >= 22 {
                Some("Current".into())
            } else {
                Some("LTS".into())
            }
        }
        "golang" => {
            if text.contains("1.22") {
                Some("1.22".into())
            } else {
                None
            }
        }
        "php" => {
            for ver in ["8.3", "8.2"] {
                if text.contains(ver) {
                    return Some(ver.into());
                }
            }
            None
        }
        "rust" => {
            if text.contains("rustc") || text.contains("stable") || !text.is_empty() {
                Some("stable".into())
            } else {
                None
            }
        }
        _ => None,
    }
}

fn apply_path_detection(def: &RuntimeDef, detail: &mut EnvRuntimeDetail) {
    let current = detect_current_version(def);
    detail.current_version = current.clone();
    let mut detected = current
        .as_ref()
        .and_then(|s| match_catalog_version(def.id, s));
    let shared_bin = find_bin_path(def.exe);

    for ver in &mut detail.versions {
        let path_matched = detected.as_deref() == Some(ver.version.as_str());
        if path_matched {
            ver.installed = true;
            if ver.path.is_none() {
                ver.path = shared_bin.clone();
            }
        }
    }

    // 单版本运行时，PATH 有可执行文件即视为已安装
    if detected.is_none() && shared_bin.is_some() && detail.versions.len() == 1 {
        if let Some(ver) = detail.versions.first_mut() {
            ver.installed = true;
            ver.path = shared_bin.clone();
            detected = Some(ver.version.clone());
        }
    }

    if detail.active_version.is_none() {
        if let Some(ref ver) = detected {
            detail.active_version = Some(ver.clone());
            for item in &mut detail.versions {
                item.active = item.version == *ver;
            }
        }
    }
}

fn find_bin_path(exe: &str) -> Option<String> {
    let finder = if cfg!(windows) { "where" } else { "which" };
    let out = sys_cmd(finder).arg(exe).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .map(|p| {
            std::path::Path::new(p)
                .parent()
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.to_string())
        })
}

fn load_env_from_disk(runtime: &str) -> Option<EnvRuntimeDetail> {
    let path = env_cache_file(runtime);
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn save_env_to_disk(detail: &EnvRuntimeDetail) {
    let dir = env_cache_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string_pretty(detail) {
        let _ = fs::write(env_cache_file(&detail.id), text);
    }
}

fn build_runtime_detail(def: &RuntimeDef, refresh_installed: bool) -> EnvRuntimeDetail {
    let mut installed_ids = winget::installed_package_ids(refresh_installed);
    if installed_ids.is_empty() {
        installed_ids = winget::installed_package_ids(true);
    }
    let current = detect_current_version(def);
    let detected = current
        .as_ref()
        .and_then(|s| match_catalog_version(def.id, s));
    let active_version = get_setting(&active_key(def.id));
    let shared_bin = find_bin_path(def.exe);
    let versions = def
        .versions
        .iter()
        .map(|(pkg, ver)| {
            let winget_installed = installed_ids.contains(*pkg);
            let path_matched = detected.as_deref() == Some(*ver);
            let installed = winget_installed || path_matched;
            let path = if installed { shared_bin.clone() } else { None };
            let active = active_version
                .as_ref()
                .map(|v| v == *ver)
                .unwrap_or(path_matched);
            EnvVersion {
                id: (*pkg).into(),
                label: format!("{} {}", def.label, ver),
                version: (*ver).into(),
                path,
                installed,
                active,
            }
        })
        .collect();
    let mut detail = EnvRuntimeDetail {
        id: def.id.into(),
        label: def.label.into(),
        current_version: current,
        active_version,
        versions,
    };
    apply_path_detection(def, &mut detail);
    detail
}

fn get_def(runtime: &str) -> Result<&'static RuntimeDef, String> {
    let id = normalize_runtime_id(runtime);
    RUNTIMES
        .iter()
        .find(|r| r.id == id)
        .ok_or_else(|| format!("未知运行时: {runtime}"))
}

#[tauri::command]
pub fn list_env_runtimes() -> Vec<RuntimeSummary> {
    RUNTIMES
        .iter()
        .map(|r| RuntimeSummary {
            id: r.id.into(),
            label: r.label.into(),
        })
        .collect()
}

#[tauri::command]
pub async fn get_env_runtime(runtime: String, refresh: Option<bool>) -> Result<EnvRuntimeDetail, String> {
    tokio::task::spawn_blocking(move || get_env_runtime_sync(runtime, refresh))
        .await
        .map_err(|e| format!("检测环境失败: {e}"))?
}

fn get_env_runtime_sync(runtime: String, refresh: Option<bool>) -> Result<EnvRuntimeDetail, String> {
    let def = get_def(&runtime)?;
    let id = def.id.to_string();
    let force = refresh.unwrap_or(false);

    let mut detail = if !force {
        if let Some((t, cached)) = ENV_CACHE.lock().data.get(&id) {
            if t.elapsed() < CACHE_TTL {
                Some(cached.clone())
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    if detail.is_none() {
        if !force {
            detail = load_env_from_disk(&id);
        }
    }

    let mut detail = detail.unwrap_or_else(|| build_runtime_detail(def, force));
    apply_path_detection(def, &mut detail);

    if force || detail.versions.iter().any(|v| v.installed) {
        save_env_to_disk(&detail);
    }
    ENV_CACHE
        .lock()
        .data
        .insert(id, (Instant::now(), detail.clone()));
    Ok(detail)
}

fn emit_env_progress(
    app: &AppHandle,
    runtime: &str,
    version: &str,
    stage: &str,
    progress: u8,
    done: bool,
    success: bool,
    message: &str,
) {
    let _ = app.emit(
        "install-progress",
        serde_json::json!({
            "software_id": format!("env-{runtime}"),
            "version": version,
            "stage": stage,
            "progress": progress,
            "percent": progress,
            "done": done,
            "success": success,
            "message": message,
        }),
    );
}

#[tauri::command]
pub async fn install_env_version(
    app: AppHandle,
    runtime: String,
    version_id: String,
) -> Result<String, String> {
    let def = get_def(&runtime)?;
    let runtime_id = def.id.to_string();
    let version_label = def
        .versions
        .iter()
        .find(|(pkg, _)| *pkg == version_id)
        .map(|(_, v)| *v)
        .unwrap_or("latest");
    emit_env_progress(
        &app,
        &runtime_id,
        version_label,
        "准备安装",
        10,
        false,
        false,
        "正在准备...",
    );
    if !cfg!(windows) {
        return Err("环境一键安装目前仅支持 Windows (winget)".into());
    }
    tokio::task::spawn_blocking(move || {
        sys_cmd("winget")
            .args([
                "install",
                "--id",
                &version_id,
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
            .output()
            .map_err(|e| format!("安装失败: {e}"))
            .and_then(|o| {
                if o.status.success() {
                    Ok(())
                } else {
                    Err(format!(
                        "安装失败: {}",
                        String::from_utf8_lossy(&o.stderr)
                    ))
                }
            })
    })
    .await
    .map_err(|e| format!("安装任务失败: {e}"))??;
    set_setting(&active_key(&runtime_id), version_label)?;
    if let Some(path) = find_bin_path(def.exe) {
        set_setting(&path_key(&runtime_id), &path)?;
    }
    ENV_CACHE.lock().data.remove(&runtime_id);
    let _ = fs::remove_file(env_cache_file(&runtime_id));
    winget::installed_package_ids(true);
    emit_env_progress(
        &app,
        &runtime_id,
        version_label,
        "完成",
        100,
        true,
        true,
        &format!("{} 安装成功", def.label),
    );
    Ok(format!("{} 安装成功", def.label))
}

#[tauri::command]
pub async fn uninstall_env_version(runtime: String, version_id: String) -> Result<String, String> {
    let def = get_def(&runtime)?;
    let runtime_id = def.id.to_string();
    tokio::task::spawn_blocking(move || {
        run_winget(&["uninstall", "--id", &version_id, "--disable-interactivity"])
    })
    .await
    .map_err(|e| format!("卸载任务失败: {e}"))??;
    ENV_CACHE.lock().data.remove(&runtime_id);
    let _ = fs::remove_file(env_cache_file(&runtime_id));
    winget::installed_package_ids(true);
    Ok(format!("{} 卸载成功", def.label))
}

#[tauri::command]
pub async fn switch_env_version(
    runtime: String,
    version_id: String,
    bin_path: Option<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || switch_env_version_sync(runtime, version_id, bin_path))
        .await
        .map_err(|e| format!("切换版本失败: {e}"))?
}

fn switch_env_version_sync(
    runtime: String,
    version_id: String,
    bin_path: Option<String>,
) -> Result<String, String> {
    let def = get_def(&runtime)?;
    let runtime_id = def.id.to_string();
    let version_label = def
        .versions
        .iter()
        .find(|(pkg, _)| *pkg == version_id)
        .map(|(_, v)| *v)
        .unwrap_or("unknown");
    set_setting(&active_key(&runtime_id), version_label)?;
    let path = bin_path.or_else(|| find_bin_path(def.exe));
    if let Some(p) = &path {
        set_setting(&path_key(&runtime_id), p)?;
        prepend_user_path(p)?;
    }
    ENV_CACHE.lock().data.remove(&runtime_id);
    let _ = fs::remove_file(env_cache_file(&runtime_id));
    Ok(format!("已切换 {} 到版本 {version_label}", def.label))
}

#[cfg(windows)]
fn prepend_user_path(new_path: &str) -> Result<(), String> {
    let trimmed = new_path.trim();
    if trimmed.is_empty() || !std::path::Path::new(trimmed).is_dir() {
        return Err(format!("无效的可执行目录: {trimmed}"));
    }
    let escaped = trimmed.replace('\'', "''");
    let ps = format!(
        "$target = '{escaped}'; \
         $cur = [Environment]::GetEnvironmentVariable('Path', 'User'); \
         if ($null -eq $cur) {{ $cur = '' }}; \
         $parts = $cur.Split(';') | Where-Object {{ $_ -and $_.Trim() -ne '' }}; \
         if ($parts | Where-Object {{ $_.Equals($target, [System.StringComparison]::OrdinalIgnoreCase) }}) {{ exit 0 }}; \
         $next = if ($parts.Count -gt 0) {{ $target + ';' + ($parts -join ';') }} else {{ $target }}; \
         [Environment]::SetEnvironmentVariable('Path', $next, 'User')"
    );
    let out = sys_cmd("powershell")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps])
        .output()
        .map_err(|e| format!("更新 PATH 失败: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "更新 PATH 失败: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
fn prepend_user_path(_new_path: &str) -> Result<(), String> {
    Ok(())
}
