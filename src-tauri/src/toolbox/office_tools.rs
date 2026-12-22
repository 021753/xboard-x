use serde::Serialize;
#[cfg(windows)]
use std::collections::HashMap;
use std::collections::HashSet;
#[cfg(windows)]
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn silent_cmd(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Debug, Clone, Serialize)]
pub struct WeChatInfo {
    pub path: String,
    pub found: bool,
    pub running_count: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PortProcess {
    pub port: u16,
    pub pid: u32,
    pub process_name: String,
    pub local_addr: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LocalIpInfo {
    pub adapter: String,
    pub ip: String,
}

#[cfg(windows)]
fn query_reg_wechat_dir(key: &str) -> Option<String> {
    let out = silent_cmd("reg")
        .args(["query", key, "/v", "InstallPath"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.contains("InstallPath") && trimmed.contains("REG_") {
            if let Some(idx) = trimmed.find("REG_SZ") {
                let val = trimmed[idx + "REG_SZ".len()..].trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

#[cfg(windows)]
fn count_running_wechat() -> u32 {
    let mut total = 0u32;
    for exe in ["WeChat.exe", "Weixin.exe"] {
        if let Ok(out) = silent_cmd("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {exe}"), "/FO", "CSV", "/NH"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.trim_start().starts_with(&format!("\"{exe}\"")) {
                    total += 1;
                }
            }
        }
    }
    total
}

#[cfg(not(windows))]
fn count_running_wechat() -> u32 {
    if let Ok(out) = Command::new("pgrep").args(["-x", "WeChat"]).output() {
        return String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .count() as u32;
    }
    0
}

fn find_wechat_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        for reg_key in [
            r"HKCU\Software\Tencent\WeChat",
            r"HKCU\Software\Tencent\Weixin",
            r"HKLM\SOFTWARE\Tencent\WeChat",
            r"HKLM\SOFTWARE\WOW6432Node\Tencent\WeChat",
        ] {
            if let Some(dir) = query_reg_wechat_dir(reg_key) {
                for name in ["WeChat.exe", "Weixin.exe"] {
                    let candidate = Path::new(&dir).join(name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
        let candidates = [
            r"C:\Program Files\Tencent\WeChat\WeChat.exe",
            r"C:\Program Files (x86)\Tencent\WeChat\WeChat.exe",
            r"C:\Program Files\Tencent\Weixin\Weixin.exe",
            r"D:\Program Files\Tencent\WeChat\WeChat.exe",
            r"D:\Program Files (x86)\Tencent\WeChat\WeChat.exe",
            r"D:\Program Files\Tencent\Weixin\Weixin.exe",
            r"D:\Tencent\WeChat\WeChat.exe",
            r"E:\Program Files\Tencent\WeChat\WeChat.exe",
        ];
        for path in candidates {
            let p = PathBuf::from(path);
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }
    #[cfg(target_os = "macos")]
    {
        let p = PathBuf::from("/Applications/WeChat.app");
        if p.exists() {
            return Some(p);
        }
        None
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        for path in ["/usr/bin/wechat", "/opt/wechat/wechat"] {
            let p = PathBuf::from(path);
            if p.exists() {
                return Some(p);
            }
        }
        None
    }
}

#[tauri::command]
pub async fn office_detect_wechat() -> Result<WeChatInfo, String> {
    tokio::task::spawn_blocking(office_detect_wechat_sync)
        .await
        .map_err(|e| format!("检测微信失败: {e}"))?
}

fn office_detect_wechat_sync() -> Result<WeChatInfo, String> {
    let found = find_wechat_path();
    let running_count = count_running_wechat();
    Ok(WeChatInfo {
        path: found
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        found: found.is_some(),
        running_count,
    })
}

#[tauri::command]
pub async fn office_close_wechat() -> Result<String, String> {
    tokio::task::spawn_blocking(office_close_wechat_sync)
        .await
        .map_err(|e| format!("关闭微信失败: {e}"))?
}

fn office_close_wechat_sync() -> Result<String, String> {
    #[cfg(windows)]
    {
        for exe in ["WeChat.exe", "Weixin.exe"] {
            let _ = silent_cmd("taskkill").args(["/F", "/IM", exe]).output();
        }
        Ok("已关闭所有正在运行的微信进程".to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("pkill").args(["-9", "WeChat"]).output();
        Ok("已关闭所有正在运行的微信进程".to_string())
    }
}

#[tauri::command]
pub async fn office_launch_wechat(
    path: String,
    count: u32,
    restart_existing: bool,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || office_launch_wechat_sync(path, count, restart_existing))
        .await
        .map_err(|e| format!("启动微信失败: {e}"))?
}

fn office_launch_wechat_sync(
    path: String,
    count: u32,
    restart_existing: bool,
) -> Result<String, String> {
    let trimmed = path.trim();
    let target = if trimmed.is_empty() {
        find_wechat_path().ok_or_else(|| "未自动检测到微信安装路径，请手动填写 WeChat.exe 路径".to_string())?
    } else {
        PathBuf::from(trimmed)
    };

    if !target.exists() {
        return Err(format!("路径不存在：{}", target.display()));
    }

    let n = count.clamp(1, 6);

    #[cfg(windows)]
    {
        let lower = target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !lower.ends_with(".exe") {
            return Err("请选择微信可执行文件（如 WeChat.exe 或 Weixin.exe）".to_string());
        }
        if restart_existing {
            for exe in ["WeChat.exe", "Weixin.exe"] {
                let _ = silent_cmd("taskkill").args(["/F", "/IM", exe]).output();
            }
            std::thread::sleep(std::time::Duration::from_millis(450));
        }
        for _ in 0..n {
            Command::new(&target)
                .spawn()
                .map_err(|e| format!("启动微信失败：{e}"))?;
        }
        Ok(format!("已同时拉起 {n} 个微信客户端"))
    }

    #[cfg(target_os = "macos")]
    {
        if restart_existing {
            let _ = Command::new("pkill").args(["-9", "WeChat"]).output();
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
        for _ in 0..n {
            Command::new("open")
                .args(["-n", "-a"])
                .arg(&target)
                .spawn()
                .map_err(|e| format!("启动微信失败：{e}"))?;
        }
        Ok(format!("已同时拉起 {n} 个微信客户端"))
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        for _ in 0..n {
            Command::new(&target)
                .spawn()
                .map_err(|e| format!("启动微信失败：{e}"))?;
        }
        Ok(format!("已启动 {n} 个微信客户端"))
    }
}

#[cfg(windows)]
fn load_pid_names() -> HashMap<u32, String> {
    let mut map = HashMap::new();
    let Ok(out) = silent_cmd("tasklist").args(["/FO", "CSV", "/NH"]).output() else {
        return map;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('"') {
            continue;
        }
        let mut parts = trimmed.split("\",\"");
        let name = parts.next().unwrap_or("").trim_matches('"');
        let pid_str = parts.next().unwrap_or("").trim_matches('"');
        if let Ok(pid) = pid_str.parse::<u32>() {
            map.insert(pid, name.to_string());
        }
    }
    map
}

#[tauri::command]
pub async fn office_list_ports(port_filter: Option<u16>) -> Result<Vec<PortProcess>, String> {
    tokio::task::spawn_blocking(move || office_list_ports_sync(port_filter))
        .await
        .map_err(|e| format!("查询端口失败: {e}"))?
}

fn office_list_ports_sync(port_filter: Option<u16>) -> Result<Vec<PortProcess>, String> {
    #[cfg(windows)]
    {
        let out = silent_cmd("netstat")
            .args(["-ano", "-p", "tcp"])
            .output()
            .map_err(|e| format!("查询端口失败：{e}"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        let pid_names = load_pid_names();
        let mut seen = HashSet::new();
        let mut list = Vec::new();

        for line in text.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 5 || !cols[0].eq_ignore_ascii_case("TCP") {
                continue;
            }
            let local_addr = cols[1];
            let state = cols[3];
            let pid: u32 = match cols[4].parse() {
                Ok(v) if v > 0 => v,
                _ => continue,
            };
            // 默认只列出 LISTENING，若指定具体端口则列出所有状态
            if port_filter.is_none() && !state.eq_ignore_ascii_case("LISTENING") {
                continue;
            }
            let Some(port_str) = local_addr.rsplit(':').next() else {
                continue;
            };
            let Ok(port) = port_str.parse::<u16>() else {
                continue;
            };
            if let Some(target) = port_filter {
                if port != target {
                    continue;
                }
            }
            if !seen.insert((port, pid, state.to_string())) {
                continue;
            }
            let process_name = pid_names
                .get(&pid)
                .cloned()
                .unwrap_or_else(|| "未知进程".to_string());
            list.push(PortProcess {
                port,
                pid,
                process_name,
                local_addr: local_addr.to_string(),
                state: state.to_string(),
            });
        }
        list.sort_by_key(|item| (item.port, item.pid));
        Ok(list)
    }

    #[cfg(not(windows))]
    {
        let mut args = vec!["-nP", "-iTCP", "-sTCP:LISTEN"];
        let port_arg;
        if let Some(p) = port_filter {
            port_arg = format!("-iTCP:{p}");
            args = vec!["-nP", &port_arg];
        }
        let out = Command::new("lsof")
            .args(&args)
            .output()
            .map_err(|e| format!("查询端口失败：{e}"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        let mut seen = HashSet::new();
        let mut list = Vec::new();
        for line in text.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 9 {
                continue;
            }
            let process_name = cols[0].to_string();
            let Ok(pid) = cols[1].parse::<u32>() else {
                continue;
            };
            let addr_col = cols[8];
            let port_part = addr_col.split("->").next().unwrap_or(addr_col);
            let Some(port_str) = port_part.rsplit(':').next() else {
                continue;
            };
            let Ok(port) = port_str.parse::<u16>() else {
                continue;
            };
            if let Some(target) = port_filter {
                if port != target {
                    continue;
                }
            }
            if !seen.insert((port, pid)) {
                continue;
            }
            list.push(PortProcess {
                port,
                pid,
                process_name,
                local_addr: port_part.to_string(),
                state: "LISTEN".to_string(),
            });
        }
        list.sort_by_key(|item| (item.port, item.pid));
        Ok(list)
    }
}

#[tauri::command]
pub async fn office_kill_pid(pid: u32) -> Result<String, String> {
    tokio::task::spawn_blocking(move || office_kill_pid_sync(pid))
        .await
        .map_err(|e| format!("结束进程失败: {e}"))?
}

fn office_kill_pid_sync(pid: u32) -> Result<String, String> {
    if pid <= 4 {
        return Err("拒绝结束系统关键进程".to_string());
    }
    if pid == std::process::id() {
        return Err("不能结束当前 Xboard 主进程".to_string());
    }
    #[cfg(windows)]
    {
        let out = silent_cmd("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .output()
            .map_err(|e| format!("执行 taskkill 失败：{e}"))?;
        if out.status.success() {
            Ok(format!("已结束进程 PID {pid}"))
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
            Err(if !err.is_empty() {
                err
            } else if !msg.is_empty() {
                msg
            } else {
                format!("无法结束进程 PID {pid}（可能需要管理员权限）")
            })
        }
    }
    #[cfg(not(windows))]
    {
        let out = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .output()
            .map_err(|e| format!("结束进程失败：{e}"))?;
        if out.status.success() {
            Ok(format!("已结束进程 PID {pid}"))
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
}

#[tauri::command]
pub async fn office_flush_dns() -> Result<String, String> {
    tokio::task::spawn_blocking(office_flush_dns_sync)
        .await
        .map_err(|e| format!("刷新 DNS 失败: {e}"))?
}

fn office_flush_dns_sync() -> Result<String, String> {
    #[cfg(windows)]
    {
        let out = silent_cmd("ipconfig")
            .arg("/flushdns")
            .output()
            .map_err(|e| format!("刷新 DNS 失败：{e}"))?;
        if out.status.success() {
            Ok("已成功刷新系统 DNS 解析缓存".to_string())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("dscacheutil")
            .arg("-flushcache")
            .output()
            .map_err(|e| format!("刷新 DNS 失败：{e}"))?;
        if out.status.success() {
            Ok("已刷新系统 DNS 缓存".to_string())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let out = Command::new("resolvectl")
            .arg("flush-caches")
            .output()
            .map_err(|e| format!("刷新 DNS 失败：{e}"))?;
        if out.status.success() {
            Ok("已刷新系统 DNS 缓存".to_string())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
}

#[tauri::command]
pub async fn office_local_ips() -> Result<Vec<LocalIpInfo>, String> {
    tokio::task::spawn_blocking(office_local_ips_sync)
        .await
        .map_err(|e| format!("获取本机 IP 失败: {e}"))?
}

fn office_local_ips_sync() -> Result<Vec<LocalIpInfo>, String> {
    let mut items = Vec::new();
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("223.5.5.5:53").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                items.push(LocalIpInfo {
                    adapter: "默认出口局域网 IP".to_string(),
                    ip: addr.ip().to_string(),
                });
            }
        }
    }
    #[cfg(windows)]
    {
        fn decode_ansi(bytes: &[u8]) -> String {
            if let Ok(s) = std::str::from_utf8(bytes) {
                return s.to_string();
            }
            extern "system" {
                fn MultiByteToWideChar(
                    code_page: u32,
                    flags: u32,
                    mb_str: *const u8,
                    mb_len: i32,
                    wide_str: *mut u16,
                    wide_len: i32,
                ) -> i32;
            }
            if !bytes.is_empty() && bytes.len() <= i32::MAX as usize {
                let needed = unsafe {
                    MultiByteToWideChar(0, 0, bytes.as_ptr(), bytes.len() as i32, std::ptr::null_mut(), 0)
                };
                if needed > 0 {
                    let mut wide = vec![0u16; needed as usize];
                    let written = unsafe {
                        MultiByteToWideChar(0, 0, bytes.as_ptr(), bytes.len() as i32, wide.as_mut_ptr(), needed)
                    };
                    if written > 0 {
                        wide.truncate(written as usize);
                        return String::from_utf16_lossy(&wide);
                    }
                }
            }
            String::from_utf8_lossy(bytes).into_owned()
        }
        if let Ok(out) = silent_cmd("ipconfig").output() {
            let text = decode_ansi(&out.stdout);
            let mut current = String::new();
            for line in text.lines() {
                let trimmed = line.trim();
                if !line.starts_with(' ') && trimmed.ends_with(':') {
                    current = trimmed.trim_end_matches(':').to_string();
                } else if trimmed.contains("IPv4") {
                    if let Some(ip_raw) = trimmed.rsplit(':').next() {
                        let ip = ip_raw
                            .trim()
                            .trim_end_matches("(首选)")
                            .trim_end_matches("(Preferred)")
                            .trim()
                            .to_string();
                        if !ip.is_empty()
                            && ip != "127.0.0.1"
                            && !items.iter().any(|x| x.ip == ip)
                        {
                            items.push(LocalIpInfo {
                                adapter: if current.is_empty() {
                                    "网卡".to_string()
                                } else {
                                    current.clone()
                                },
                                ip,
                            });
                        }
                    }
                }
            }
        }
    }
    Ok(items)
}
