pub mod app_detect;
mod ca;
mod capture;
pub mod commands;
mod sys_proxy;

use hudsucker::rustls::crypto::aws_lc_rs;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use tauri::{AppHandle, Emitter, async_runtime::JoinHandle};
use tokio::sync::oneshot;

pub(super) const MAX_BODY: u64 = 2 * 1024 * 1024;
pub(super) const CA_CN: &str = "Xboard Proxy CA";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MitmHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MitmFlow {
    pub id: String,
    pub at: i64,
    pub phase: String,
    pub method: String,
    pub url: String,
    pub host: String,
    pub scheme: String,
    pub http_version: String,
    pub status: Option<u16>,
    pub time_ms: Option<u64>,
    pub size: Option<u64>,
    pub content_type: String,
    pub client: String,
    #[serde(default)]
    pub app_name: String,
    #[serde(default)]
    pub app_icon: String,
    pub req_headers: Vec<MitmHeader>,
    pub req_body: String,
    pub req_is_binary: bool,
    pub query: Vec<MitmHeader>,
    pub cookies: Vec<MitmHeader>,
    pub res_headers: Vec<MitmHeader>,
    pub res_body: String,
    pub res_is_binary: bool,
    pub res_cookies: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MitmStatus {
    pub running: bool,
    pub paused: bool,
    pub listen: String,
    pub port: u16,
    pub listen_all: bool,
    pub lan_ip: String,
    pub system_proxy: bool,
    pub ca_path: String,
    pub ca_installed: bool,
}

pub(super) struct Inner {
    running: bool,
    paused: Arc<AtomicBool>,
    capturing: Arc<AtomicBool>,
    listen: String,
    port: u16,
    listen_all: bool,
    system_proxy: bool,
    stop_tx: Option<oneshot::Sender<()>>,
    proxy_task: Option<JoinHandle<()>>,
}

pub(super) static STATE: LazyLock<Mutex<Inner>> = LazyLock::new(|| {
    Mutex::new(Inner {
        running: false,
        paused: Arc::new(AtomicBool::new(false)),
        capturing: Arc::new(AtomicBool::new(false)),
        listen: "127.0.0.1".into(),
        port: 9000,
        listen_all: false,
        system_proxy: false,
        stop_tx: None,
        proxy_task: None,
    })
});

pub fn init_crypto() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        let _ = aws_lc_rs::default_provider().install_default();
    });
}


pub(super) fn snapshot_status() -> MitmStatus {
    let (running, paused, listen, port, listen_all, system_proxy) = {
        let st = STATE.lock();
        (
            st.running,
            st.paused.load(Ordering::Relaxed),
            st.listen.clone(),
            st.port,
            st.listen_all,
            st.system_proxy,
        )
    };
    let (pem_path, _, _) = ca::ca_paths();
    MitmStatus {
        running,
        paused,
        listen,
        port,
        listen_all,
        lan_ip: ca::lan_ip(),
        system_proxy,
        ca_path: pem_path.to_string_lossy().into_owned(),
        ca_installed: ca::ca_ssl_trusted(),
    }
}

pub(super) fn emit_status(app: &AppHandle) {
    let _ = app.emit("mitm-status", snapshot_status());
}


pub fn shutdown_on_exit() {
    let (tx, task) = {
        let mut st = STATE.lock();
        st.running = false;
        st.capturing.store(false, Ordering::Relaxed);
        (st.stop_tx.take(), st.proxy_task.take())
    };
    if let Some(tx) = tx {
        let _ = tx.send(());
    }
    if let Some(task) = task {
        task.abort();
    }
    let restore = {
        let mut st = STATE.lock();
        let restore = st.system_proxy;
        st.system_proxy = false;
        restore
    };
    if restore {
        let _ = sys_proxy::restore_system_proxy();
    }
    sys_proxy::clear_lingering_proxy();
}

