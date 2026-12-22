mod platform;
pub mod config;
pub mod installer;
pub mod lifecycle;
pub mod local_detect;
pub mod paths;
pub mod registry;

use crate::settings::{app_data_dir, get_setting, set_setting};
use crate::win_process::sys_cmd;
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::Notify;

pub(super) static SYS_VER_CACHE: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) struct CancelToken {
    pub(super) cancelled: AtomicBool,
    notify: Notify,
}

impl CancelToken {
    pub(super) fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            notify: Notify::new(),
        }
    }
    pub(super) fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }
    pub(super) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
    pub(super) async fn wait_cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        self.notify.notified().await;
    }
}

pub(super) static INSTALL_CANCEL_MAP: LazyLock<Mutex<HashMap<String, Arc<CancelToken>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) struct CancelGuard(String);
impl Drop for CancelGuard {
    fn drop(&mut self) {
        INSTALL_CANCEL_MAP.lock().remove(&self.0);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftVersionInfo {
    pub version: String,
    pub label: String,
    pub url: String,
    pub installed: bool,
    pub active: bool,
    pub running: bool,
    pub pid: Option<u32>,
    pub port: Option<u16>,
    pub config_path: Option<String>,
    pub auth_user: String,
    pub auth_pass: String,
    pub install_dir: String,
    pub bin_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftLogFile {
    pub name: String,
    pub label: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftModuleInfo {
    pub brew_formula: Option<String>,
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub website: String,
    pub is_service: bool,
    pub default_port: Option<u16>,
    pub running: bool,
    pub pid: Option<u32>,
    pub active_version: Option<String>,
    pub running_version: Option<String>,
    pub has_config: bool,
    pub config_path: Option<String>,
    pub log_files: Vec<SoftLogFile>,
    pub versions: Vec<SoftVersionInfo>,
    pub supports_auth: bool,
    pub auth_user: String,
    pub auth_pass: String,
    pub console_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SoftInstallProgress {
    pub soft_id: String,
    pub version: String,
    pub stage: String,
    pub percent: u8,
    pub done: bool,
    pub success: bool,
    pub message: String,
}

pub(super) struct VersionDef {
    version: &'static str,
    url_win: &'static str,
}

pub(super) struct ModuleDef {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    pub(super) category: &'static str,
    description: &'static str,
    website: &'static str,
    pub(super) is_service: bool,
    default_port: Option<u16>,
    bin_name: &'static str,
    has_config: bool,
    single_exe: bool,
    versions: &'static [VersionDef],
}

