#[cfg(windows)]
use crate::win_process::sys_cmd;
use parking_lot::Mutex;
use serde::Serialize;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
pub struct ServiceStatus {
    pub running: bool,
    pub port: u16,
    pub message: String,
}

struct StatusCache {
    mysql: Option<(Instant, ServiceStatus)>,
    redis: Option<(Instant, ServiceStatus)>,
}

static CACHE: LazyLock<Mutex<StatusCache>> = LazyLock::new(|| {
    Mutex::new(StatusCache {
        mysql: None,
        redis: None,
    })
});

const CACHE_TTL: Duration = Duration::from_secs(2);

fn service_port(service: &str) -> u16 {
    match service {
        "redis" => 6379,
        _ => 3306,
    }
}

fn default_message(service: &str, running: bool) -> String {
    let name = match service {
        "redis" => "Redis",
        _ => "MySQL",
    };
    if running {
        format!("{name} 正在运行")
    } else {
        format!("{name} 已停止")
    }
}

#[cfg(windows)]
fn is_port_listening(port: u16) -> bool {
    let out = sys_cmd("netstat")
        .args(["-ano", "-p", "TCP"])
        .output()
        .ok();
    let text = out
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let port_str = format!(":{port}");
    for line in text.lines() {
        if !line.contains("LISTENING") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let local = parts[1];
        if local.ends_with(&port_str) {
            let host_part = local.trim_start_matches('[').split(']').next().unwrap_or(local);
            let addr = host_part.split(':').next().unwrap_or("");
            if addr == "0.0.0.0" || addr == "127.0.0.1" || addr == "[::]" || addr == "::" {
                return true;
            }
        }
    }
    false
}

#[cfg(not(windows))]
fn is_port_listening(port: u16) -> bool {
    use std::net::TcpListener;
    TcpListener::bind(("127.0.0.1", port)).is_err()
}

#[cfg(windows)]
fn find_service_names(keyword: &str) -> Vec<String> {
    let out = sys_cmd("sc")
        .args(["query", "state=", "all"])
        .output()
        .ok();
    let text = out
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let kw = keyword.to_lowercase();
    let mut names = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("SERVICE_NAME:") {
            let name = line.split(':').nth(1).unwrap_or("").trim().to_string();
            if name.to_lowercase().contains(&kw) {
                names.push(name);
            }
        }
    }
    names
}

#[cfg(windows)]
fn kill_by_port(port: u16) -> Result<(), String> {
    let out = sys_cmd("netstat")
        .args(["-ano", "-p", "TCP"])
        .output()
        .map_err(|e| format!("查询端口占用失败: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let port_suffix = format!(":{port}");
    let mut pids = Vec::new();
    for line in text.lines() {
        if !line.contains("LISTENING") || !line.contains(&port_suffix) {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if let Some(local) = parts.get(1) {
            if !local.ends_with(&port_suffix) {
                continue;
            }
        }
        if let Some(pid) = parts.last() {
            if pid.chars().all(|c| c.is_ascii_digit()) {
                pids.push(*pid);
            }
        }
    }
    for pid in pids {
        let _ = sys_cmd("taskkill")
            .args(["/F", "/T", "/PID", pid])
            .output();
    }
    Ok(())
}

#[cfg(windows)]
fn stop_windows_service(service: &str) -> Result<(), String> {
    let keyword = if service == "redis" { "redis" } else { "mysql" };
    let names = find_service_names(keyword);
    for name in &names {
        let _ = sys_cmd("net").args(["stop", name]).output();
        let _ = sys_cmd("sc").args(["stop", name]).output();
    }
    let exe = if service == "redis" {
        "redis-server.exe"
    } else {
        "mysqld.exe"
    };
    let _ = sys_cmd("taskkill")
        .args(["/F", "/IM", exe])
        .output();
    kill_by_port(service_port(service))?;
    Ok(())
}

#[cfg(windows)]
fn start_windows_service(service: &str) -> Result<(), String> {
    let keyword = if service == "redis" { "redis" } else { "mysql" };
    let names = find_service_names(keyword);
    if !names.is_empty() {
        for name in &names {
            let out = sys_cmd("net").args(["start", name]).output();
            if let Ok(o) = out {
                if o.status.success() {
                    return Ok(());
                }
            }
        }
    }
    Err(format!(
        "未找到 {} Windows 服务，请先在软件管理中安装",
        if service == "redis" { "Redis" } else { "MySQL" }
    ))
}

#[cfg(not(windows))]
fn stop_windows_service(_service: &str) -> Result<(), String> {
    Err("仅支持 Windows 平台".into())
}

#[cfg(not(windows))]
fn start_windows_service(_service: &str) -> Result<(), String> {
    Err("仅支持 Windows 平台".into())
}

fn check_status(service: &str, use_cache: bool) -> ServiceStatus {
    let port = service_port(service);
    if use_cache {
        let cache = CACHE.lock();
        let entry = match service {
            "redis" => &cache.redis,
            _ => &cache.mysql,
        };
        if let Some((t, status)) = entry {
            if t.elapsed() < CACHE_TTL {
                return status.clone();
            }
        }
    }
    let running = is_port_listening(port);
    let status = ServiceStatus {
        running,
        port,
        message: default_message(service, running),
    };
    let mut cache = CACHE.lock();
    match service {
        "redis" => cache.redis = Some((Instant::now(), status.clone())),
        _ => cache.mysql = Some((Instant::now(), status.clone())),
    }
    status
}

fn invalidate_cache(service: &str) {
    let mut cache = CACHE.lock();
    match service {
        "redis" => cache.redis = None,
        _ => cache.mysql = None,
    }
}

#[tauri::command]
pub async fn get_service_status(service: String) -> Result<ServiceStatus, String> {
    tokio::task::spawn_blocking(move || Ok(check_status(&service, true)))
        .await
        .map_err(|e| format!("检查服务状态失败: {e}"))?
}

#[tauri::command]
pub async fn start_service(service: String) -> Result<ServiceStatus, String> {
    tokio::task::spawn_blocking(move || {
        invalidate_cache(&service);
        if is_port_listening(service_port(&service)) {
            return Ok(check_status(&service, false));
        }
        start_windows_service(&service)?;
        std::thread::sleep(Duration::from_millis(1500));
        invalidate_cache(&service);
        let status = check_status(&service, false);
        if status.running {
            Ok(ServiceStatus {
                message: format!("{} 启动成功", if service == "redis" { "Redis" } else { "MySQL" }),
                ..status
            })
        } else {
            Err(format!(
                "{} 启动失败，请检查是否已安装并以管理员身份运行",
                if service == "redis" { "Redis" } else { "MySQL" }
            ))
        }
    })
    .await
    .map_err(|e| format!("启动服务任务异常: {e}"))?
}

#[tauri::command]
pub async fn stop_service(service: String) -> Result<ServiceStatus, String> {
    tokio::task::spawn_blocking(move || {
        invalidate_cache(&service);
        stop_windows_service(&service)?;
        std::thread::sleep(Duration::from_millis(800));
        invalidate_cache(&service);
        let status = check_status(&service, false);
        Ok(ServiceStatus {
            message: if status.running {
                format!(
                    "{} 停止失败，端口 {} 仍被占用，请尝试以管理员身份运行",
                    if service == "redis" { "Redis" } else { "MySQL" },
                    status.port
                )
            } else {
                format!("{} 已停止", if service == "redis" { "Redis" } else { "MySQL" })
            },
            ..status
        })
    })
    .await
    .map_err(|e| format!("停止服务任务异常: {e}"))?
}
