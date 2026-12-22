use super::STATE;
use super::ca::mitm_dir;
use crate::win_process::sys_cmd;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Default)]
pub(super) struct ProxyBackup {
    macos: Vec<MacProxy>,
    windows_enable: Option<u32>,
    windows_server: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct MacProxy {
    service: String,
    web_on: bool,
    web_host: String,
    web_port: String,
    secure_on: bool,
    secure_host: String,
    secure_port: String,
    #[serde(default)]
    socks_on: bool,
    #[serde(default)]
    socks_host: String,
    #[serde(default)]
    socks_port: String,
}

pub(super) fn backup_path() -> PathBuf {
    mitm_dir().join("proxy-backup.json")
}

pub(super) fn save_backup(b: &ProxyBackup) -> Result<(), String> {
    std::fs::create_dir_all(mitm_dir()).map_err(|e| e.to_string())?;
    std::fs::write(backup_path(), serde_json::to_vec(b).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub(super) fn load_backup() -> ProxyBackup {
    std::fs::read(backup_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
pub(super) fn macos_services() -> Vec<String> {
    let out = sys_cmd("networksetup")
        .arg("-listallnetworkservices")
        .output();
    let Ok(out) = out else { return Vec::new() };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && !s.starts_with('*'))
        .map(|s| s.to_string())
        .collect()
}

#[cfg(target_os = "macos")]
pub(super) fn parse_proxy_info(args: &[&str]) -> (bool, String, String) {
    let out = sys_cmd("networksetup").args(args).output();
    let Ok(out) = out else {
        return (false, String::new(), String::new());
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut enabled = false;
    let mut host = String::new();
    let mut port = String::new();
    for line in text.lines() {
        let lower = line.to_lowercase();
        if lower.starts_with("enabled:") {
            enabled = lower.contains("yes");
        } else if lower.starts_with("server:") {
            host = line.split(':').nth(1).unwrap_or("").trim().to_string();
        } else if lower.starts_with("port:") {
            port = line.split(':').nth(1).unwrap_or("").trim().to_string();
        }
    }
    (enabled, host, port)
}

pub(super) fn set_system_proxy(port: u16) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let mut backup = ProxyBackup::default();
        for service in macos_services() {
            let (web_on, web_host, web_port) =
                parse_proxy_info(&["-getwebproxy", &service]);
            let (secure_on, secure_host, secure_port) =
                parse_proxy_info(&["-getsecurewebproxy", &service]);
            let (socks_on, socks_host, socks_port) =
                parse_proxy_info(&["-getsocksfirewallproxy", &service]);
            backup.macos.push(MacProxy {
                service: service.clone(),
                web_on,
                web_host,
                web_port,
                secure_on,
                secure_host,
                secure_port,
                socks_on,
                socks_host,
                socks_port,
            });
            let host = "127.0.0.1";
            let p = port.to_string();
            let ok1 = sys_cmd("networksetup")
                .args(["-setwebproxy", &service, host, &p, "off"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            let ok2 = sys_cmd("networksetup")
                .args(["-setsecurewebproxy", &service, host, &p, "off"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            let _ = sys_cmd("networksetup")
                .args(["-setwebproxystate", &service, "on"])
                .status();
            let _ = sys_cmd("networksetup")
                .args(["-setsecurewebproxystate", &service, "on"])
                .status();
            // Clash/Surge SOCKS 会抢走浏览器流量，抓包时先关掉
            let _ = sys_cmd("networksetup")
                .args(["-setsocksfirewallproxystate", &service, "off"])
                .status();
            let _ = sys_cmd("networksetup")
                .args([
                    "-setproxybypassdomains",
                    &service,
                    "127.0.0.1",
                    "localhost",
                    "*.local",
                ])
                .status();
            let _ = sys_cmd("networksetup")
                .args(["-setautoproxystate", &service, "off"])
                .status();
            let _ = sys_cmd("networksetup")
                .args(["-setproxyautodiscovery", &service, "off"])
                .status();
            if !ok1 || !ok2 {
                return Err(format!("设置 {service} 系统代理失败"));
            }
        }
        save_backup(&backup)?;
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        let enable = query_win_dword("ProxyEnable");
        let server = query_win_sz("ProxyServer");
        save_backup(&ProxyBackup {
            windows_enable: enable,
            windows_server: server,
            ..Default::default()
        })?;
        run_ok(
            "reg",
            &[
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                "/v",
                "ProxyEnable",
                "/t",
                "REG_DWORD",
                "/d",
                "1",
                "/f",
            ],
        )?;
        run_ok(
            "reg",
            &[
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                "/v",
                "ProxyServer",
                "/t",
                "REG_SZ",
                "/d",
                &format!("http=127.0.0.1:{port};https=127.0.0.1:{port}"),
                "/f",
            ],
        )?;
        let _ = sys_cmd("reg")
            .args([
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                "/v",
                "ProxyOverride",
                "/t",
                "REG_SZ",
                "/d",
                "localhost;127.0.0.1;<local>",
                "/f",
            ])
            .status();
        refresh_win_proxy();
        let _ = sys_cmd("netsh")
            .args([
                "winhttp",
                "set",
                "proxy",
                &format!("127.0.0.1:{port}"),
                "bypass-list=localhost;127.0.0.1",
            ])
            .status();
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = port;
        Err("当前系统暂不支持自动设置系统代理".into())
    }
}

#[allow(dead_code)]
pub(super) fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

pub(super) fn clear_lingering_proxy() {
    let port = STATE.lock().port.to_string();
    #[cfg(target_os = "macos")]
    {
        for service in macos_services() {
            let (web_on, web_host, web_port) = parse_proxy_info(&["-getwebproxy", &service]);
            if web_on && is_loopback_host(&web_host) && web_port == port {
                let _ = sys_cmd("networksetup")
                    .args(["-setwebproxystate", &service, "off"])
                    .status();
            }
            let (secure_on, secure_host, secure_port) =
                parse_proxy_info(&["-getsecurewebproxy", &service]);
            if secure_on && is_loopback_host(&secure_host) && secure_port == port {
                let _ = sys_cmd("networksetup")
                    .args(["-setsecurewebproxystate", &service, "off"])
                    .status();
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let server = query_win_sz("ProxyServer").unwrap_or_default();
        if server.contains(&format!("127.0.0.1:{port}")) {
            let _ = sys_cmd("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                    "/v",
                    "ProxyEnable",
                    "/t",
                    "REG_DWORD",
                    "/d",
                    "0",
                    "/f",
                ])
                .status();
            refresh_win_proxy();
            let _ = sys_cmd("netsh").args(["winhttp", "reset", "proxy"]).status();
        }
    }
    let _ = port;
}

pub(super) fn restore_system_proxy() -> Result<(), String> {
    let backup = load_backup();
    #[cfg(target_os = "macos")]
    {
        for item in backup.macos {
            if item.web_on && !item.web_host.is_empty() {
                let _ = sys_cmd("networksetup")
                    .args([
                        "-setwebproxy",
                        &item.service,
                        &item.web_host,
                        &item.web_port,
                        "off",
                    ])
                    .status();
                let _ = sys_cmd("networksetup")
                    .args(["-setwebproxystate", &item.service, "on"])
                    .status();
            } else {
                let _ = sys_cmd("networksetup")
                    .args(["-setwebproxystate", &item.service, "off"])
                    .status();
            }
            if item.secure_on && !item.secure_host.is_empty() {
                let _ = sys_cmd("networksetup")
                    .args([
                        "-setsecurewebproxy",
                        &item.service,
                        &item.secure_host,
                        &item.secure_port,
                        "off",
                    ])
                    .status();
                let _ = sys_cmd("networksetup")
                    .args(["-setsecurewebproxystate", &item.service, "on"])
                    .status();
            } else {
                let _ = sys_cmd("networksetup")
                    .args(["-setsecurewebproxystate", &item.service, "off"])
                    .status();
            }
            if item.socks_on && !item.socks_host.is_empty() {
                let port = if item.socks_port.is_empty() {
                    "1080"
                } else {
                    &item.socks_port
                };
                let _ = sys_cmd("networksetup")
                    .args([
                        "-setsocksfirewallproxy",
                        &item.service,
                        &item.socks_host,
                        port,
                    ])
                    .status();
                let _ = sys_cmd("networksetup")
                    .args(["-setsocksfirewallproxystate", &item.service, "on"])
                    .status();
            } else {
                let _ = sys_cmd("networksetup")
                    .args(["-setsocksfirewallproxystate", &item.service, "off"])
                    .status();
            }
        }
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        let enable = backup.windows_enable.unwrap_or(0).to_string();
        run_ok(
            "reg",
            &[
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                "/v",
                "ProxyEnable",
                "/t",
                "REG_DWORD",
                "/d",
                &enable,
                "/f",
            ],
        )?;
        if let Some(server) = backup.windows_server {
            run_ok(
                "reg",
                &[
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                    "/v",
                    "ProxyServer",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &server,
                    "/f",
                ],
            )?;
        }
        refresh_win_proxy();
        let _ = sys_cmd("netsh")
            .args(["winhttp", "reset", "proxy"])
            .status();
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = backup;
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub(super) fn run_ok(cmd: &str, args: &[&str]) -> Result<(), String> {
    let out = sys_cmd(cmd).args(args).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub(super) fn query_win_dword(name: &str) -> Option<u32> {
    let out = sys_cmd("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            name,
        ])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace()
        .rev()
        .find_map(|t| t.strip_prefix("0x").and_then(|h| u32::from_str_radix(h, 16).ok()))
}

#[cfg(target_os = "windows")]
pub(super) fn query_win_sz(name: &str) -> Option<String> {
    let out = sys_cmd("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            name,
        ])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .find(|l| l.contains(name))
        .and_then(|l| l.split("REG_SZ").nth(1))
        .map(|s| s.trim().to_string())
}

#[cfg(target_os = "windows")]
pub(super) fn refresh_win_proxy() {
    #[link(name = "wininet")]
    extern "system" {
        fn InternetSetOptionW(
            h_internet: *mut core::ffi::c_void,
            option: u32,
            buffer: *mut core::ffi::c_void,
            buffer_len: u32,
        ) -> i32;
    }
    const INTERNET_OPTION_SETTINGS_CHANGED: u32 = 39;
    const INTERNET_OPTION_REFRESH: u32 = 37;
    unsafe {
        let _ = InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            std::ptr::null_mut(),
            0,
        );
        let _ = InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_REFRESH,
            std::ptr::null_mut(),
            0,
        );
    }
}

