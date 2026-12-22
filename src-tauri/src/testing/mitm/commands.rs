#[cfg(target_os = "macos")]
use super::CA_CN;
use super::{MitmStatus, STATE, app_detect, ca, capture::CaptureHandler, emit_status, init_crypto, snapshot_status, sys_proxy};
use crate::win_process::sys_cmd;
use hudsucker::{
    Proxy,
    certificate_authority::RcgenAuthority,
    rcgen::{Issuer, KeyPair},
    rustls::crypto::aws_lc_rs,
};
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

#[derive(Deserialize)]
pub struct MitmStartReq {
    pub port: Option<u16>,
    pub listen_all: Option<bool>,
    pub system_proxy: Option<bool>,
}

#[tauri::command]
pub async fn mitm_status() -> Result<MitmStatus, String> {
    tokio::task::spawn_blocking(|| {
        let _ = ca::ensure_ca();
        snapshot_status()
    })
    .await
    .map_err(|e| format!("获取代理状态失败: {e}"))
}

#[tauri::command]
pub async fn mitm_start(app: AppHandle, req: Option<MitmStartReq>) -> Result<MitmStatus, String> {
    init_crypto();
    let (pem, key, _) = tokio::task::spawn_blocking(ca::ensure_ca)
        .await
        .map_err(|e| format!("准备 CA 证书失败: {e}"))??;
    let req = req.unwrap_or(MitmStartReq {
        port: None,
        listen_all: None,
        system_proxy: None,
    });
    let listen_all = req.listen_all.unwrap_or(true);
    let want_system_proxy = req.system_proxy.unwrap_or(true);
    let preferred = req.port.unwrap_or(9000);

    if STATE.lock().running {
        return tokio::task::spawn_blocking(snapshot_status)
            .await
            .map_err(|e| format!("读取代理状态失败: {e}"));
    }
    app_detect::reset_icon_session();

    let (listener, port, host) = bind_available(listen_all, preferred).await?;

    let key_pair = KeyPair::from_pem(&key).map_err(|e| format!("读取 CA 密钥失败: {e}"))?;
    let issuer = Issuer::from_ca_cert_pem(&pem, key_pair).map_err(|e| format!("读取 CA 失败: {e}"))?;
    let ca = RcgenAuthority::new(issuer, 2_000, aws_lc_rs::default_provider());
    let (paused, capturing) = {
        let st = STATE.lock();
        st.paused.store(false, Ordering::Relaxed);
        st.capturing.store(true, Ordering::Relaxed);
        (st.paused.clone(), st.capturing.clone())
    };
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let handler = CaptureHandler {
        app: app.clone(),
        paused,
        capturing,
        pending: std::collections::VecDeque::new(),
    };
    let proxy = Proxy::builder()
        .with_listener(listener)
        .with_ca(ca)
        .with_rustls_connector(aws_lc_rs::default_provider())
        .with_http_handler(handler)
        .with_graceful_shutdown(async move {
            let _ = stop_rx.await;
        })
        .build()
        .map_err(|e| format!("创建代理失败: {e}"))?;

    let proxy_task = {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = proxy.start().await {
                eprintln!("mitm proxy stopped: {e}");
            }
            let restore = {
                let mut st = STATE.lock();
                st.running = false;
                st.capturing.store(false, Ordering::Relaxed);
                st.stop_tx = None;
                st.proxy_task = None;
                let restore = st.system_proxy;
                st.system_proxy = false;
                restore
            };
            if restore {
                let _ = sys_proxy::restore_system_proxy();
                sys_proxy::clear_lingering_proxy();
            }
            emit_status(&app);
        })
    };

    {
        let mut st = STATE.lock();
        st.running = true;
        st.port = port;
        st.listen = host.into();
        st.listen_all = listen_all;
        st.stop_tx = Some(stop_tx);
        st.proxy_task = Some(proxy_task);
    }

    let trusted = tokio::task::spawn_blocking(ca::ca_ssl_trusted)
        .await
        .unwrap_or(false);
    if !trusted {
        let _ = mitm_install_ca().await;
    }
    if want_system_proxy {
        let set_res = tokio::task::spawn_blocking(move || sys_proxy::set_system_proxy(port))
            .await
            .map_err(|e| format!("设置系统代理失败: {e}"))?;
        if let Err(e) = set_res {
            let _ = mitm_stop(app.clone()).await;
            return Err(format!("代理已启动，但系统代理没打开：{e}。点地球图标再试一次。"));
        }
        STATE.lock().system_proxy = true;
    }
    tokio::task::spawn_blocking(snapshot_status)
        .await
        .map_err(|e| format!("读取代理状态失败: {e}"))
}

async fn bind_available(
    listen_all: bool,
    start_port: u16,
) -> Result<(tokio::net::TcpListener, u16, String), String> {
    let hosts: &[&str] = if listen_all {
        &["0.0.0.0", "127.0.0.1"]
    } else {
        &["127.0.0.1"]
    };
    let mut last = String::new();
    for port in start_port..=start_port.saturating_add(20) {
        for host in hosts {
            let addr: SocketAddr = match format!("{host}:{port}").parse() {
                Ok(a) => a,
                Err(e) => {
                    last = e.to_string();
                    continue;
                }
            };
            match tokio::net::TcpListener::bind(addr).await {
                Ok(listener) => return Ok((listener, port, (*host).to_string())),
                Err(e) => last = e.to_string(),
            }
        }
    }
    let _ = last;
    Err(format!(
        "端口 {start_port}-{} 都被占用了（常见是 Reqable 占用 9000）。请先关掉其他抓包软件，再点开始抓包。",
        start_port.saturating_add(20)
    ))
}

#[tauri::command]
pub async fn mitm_stop(app: AppHandle) -> Result<MitmStatus, String> {
    let (tx, task) = {
        let mut st = STATE.lock();
        st.running = false;
        st.capturing.store(false, Ordering::Relaxed);
        (st.stop_tx.take(), st.proxy_task.take())
    };
    if let Some(tx) = tx {
        let _ = tx.send(());
    }
    let restore = {
        let mut st = STATE.lock();
        let restore = st.system_proxy;
        st.system_proxy = false;
        restore
    };
    let _ = tokio::task::spawn_blocking(move || {
        if restore {
            let _ = sys_proxy::restore_system_proxy();
        }
        sys_proxy::clear_lingering_proxy();
    })
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    if let Some(task) = task {
        task.abort();
    }
    let status = tokio::task::spawn_blocking(snapshot_status)
        .await
        .map_err(|e| format!("读取代理状态失败: {e}"))?;
    let _ = app.emit("mitm-status", &status);
    Ok(status)
}

#[tauri::command]
pub async fn mitm_set_paused(app: AppHandle, paused: bool) -> Result<MitmStatus, String> {
    STATE.lock().paused.store(paused, Ordering::Relaxed);
    let status = tokio::task::spawn_blocking(snapshot_status)
        .await
        .map_err(|e| format!("更新暂停状态失败: {e}"))?;
    let _ = app.emit("mitm-status", &status);
    Ok(status)
}

#[tauri::command]
pub async fn mitm_set_system_proxy(app: AppHandle, enabled: bool) -> Result<MitmStatus, String> {
    let status = tokio::task::spawn_blocking(move || -> Result<MitmStatus, String> {
        let (running, port) = {
            let st = STATE.lock();
            (st.running, st.port)
        };
        if enabled {
            if !running {
                return Err("请先启动本地代理".into());
            }
            sys_proxy::set_system_proxy(port)?;
            STATE.lock().system_proxy = true;
        } else {
            sys_proxy::restore_system_proxy()?;
            STATE.lock().system_proxy = false;
        }
        Ok(snapshot_status())
    })
    .await
    .map_err(|e| format!("设置系统代理失败: {e}"))??;
    let _ = app.emit("mitm-status", &status);
    Ok(status)
}

#[cfg(target_os = "macos")]
fn sh_quote(path: &std::path::Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

#[cfg(target_os = "macos")]
fn osascript_admin(shell: &str) -> Result<(), String> {
    let escaped = shell.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("do shell script \"{escaped}\" with administrator privileges");
    let out = sys_cmd("osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| format!("需要管理员权限: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

#[tauri::command]
pub async fn mitm_install_ca() -> Result<MitmStatus, String> {
    tokio::task::spawn_blocking(mitm_install_ca_sync)
        .await
        .map_err(|e| format!("安装证书任务异常: {e}"))?
}

fn mitm_install_ca_sync() -> Result<MitmStatus, String> {
    let (pem, _, cer) = ca::ca_paths();
    let _ = ca::ensure_ca()?;
    #[cfg(target_os = "macos")]
    {
        let _ = &cer;
        let login = dirs::home_dir()
            .map(|h| h.join("Library/Keychains/login.keychain-db"))
            .ok_or_else(|| "找不到登录钥匙串".to_string())?;
        let system = std::path::PathBuf::from("/Library/Keychains/System.keychain");
        let _ = sys_cmd("security")
            .args(["delete-certificate", "-c", CA_CN])
            .arg(&login)
            .status();
        let add = |admin: bool| {
            let mut cmd = sys_cmd("security");
            cmd.arg("add-trusted-cert");
            if admin {
                cmd.arg("-d");
            }
            cmd.args(["-r", "trustRoot", "-p", "ssl", "-p", "basic", "-p", "eap", "-k"])
                .arg(&login)
                .arg(&pem)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        let login_ok = add(false) || add(true);
        let system_cmd = format!(
            "security delete-certificate -c {cn} {sys} >/dev/null 2>&1; security add-trusted-cert -d -r trustRoot -p ssl -p basic -p eap -k {sys} {pem}",
            cn = sh_quote(std::path::Path::new(CA_CN)),
            sys = sh_quote(&system),
            pem = sh_quote(&pem)
        );
        let system_ok = osascript_admin(&system_cmd).is_ok();
        if !ca::ca_ssl_trusted() && !login_ok && !system_ok {
            return Err("安装证书失败".into());
        }
    }
    #[cfg(target_os = "windows")]
    {
        let file = if cer.exists() { cer.clone() } else { pem.clone() };
        let ok = sys_cmd("certutil")
            .args(["-user", "-addstore", "-f", "Root"])
            .arg(&file)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !ok && !ca::ca_installed() {
            return Err("安装证书失败".into());
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (pem, cer);
        return Err("当前系统请手动导入 CA 证书".into());
    }
    Ok(snapshot_status())
}

#[tauri::command]
pub fn mitm_export_ca() -> Result<String, String> {
    let (pem, _, _) = ca::ca_paths();
    let _ = ca::ensure_ca()?;
    Ok(pem.to_string_lossy().into_owned())
}

