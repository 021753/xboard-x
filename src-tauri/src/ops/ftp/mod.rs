mod connection;
mod sftp;
pub mod terminal;
pub mod worker;

pub use terminal::shutdown_on_exit;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use ssh2::Session;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File as StdFile;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpListener;
use crate::win_process::sys_cmd;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, LazyLock};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

pub(super) const TRANSFER_BUF_SIZE: usize = 256 * 1024;
pub(super) const MAX_UPLOAD_CONCURRENCY: usize = 6;

#[derive(Clone)]
pub(super) struct UploadFileTask {
    pub(super) local: PathBuf,
    pub(super) remote: String,
    pub(super) name: String,
    pub(super) size: u64,
}

pub(super) enum SshCmd {
    Write(Vec<u8>),
    Resize { cols: u32, rows: u32 },
    ListDir {
        path: String,
        reply: Sender<Result<FtpListResult, String>>,
    },
    UploadBatch {
        dirs: Vec<String>,
        files: Vec<UploadFileTask>,
        reply: Sender<Result<(), String>>,
    },
    Download {
        remote: String,
        local: PathBuf,
        name: String,
        reply: Sender<Result<(), String>>,
    },
    MkDir {
        path: String,
        reply: Sender<Result<(), String>>,
    },
    Rename {
        from: String,
        to: String,
        reply: Sender<Result<(), String>>,
    },
    Remove {
        path: String,
        is_dir: bool,
        reply: Sender<Result<(), String>>,
    },
    Chmod {
        path: String,
        mode: u32,
        reply: Sender<Result<(), String>>,
    },
    DownloadDir {
        remote: String,
        local: PathBuf,
        name: String,
        reply: Sender<Result<(), String>>,
    },
    Exec {
        command: String,
        timeout_secs: u64,
        reply: Sender<Result<String, String>>,
    },
    Close,
}

pub(super) struct SessionHandle {
    tx: Sender<SshCmd>,
    stop: Arc<AtomicBool>,
    connect_req: Option<FtpConnectReq>,
}

pub(super) static SESSIONS: LazyLock<Mutex<HashMap<String, SessionHandle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Deserialize, Clone, Default)]
pub struct SshEnvPair {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct SshTunnelSpec {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub bind_host: String,
    #[serde(default)]
    pub bind_port: u16,
    #[serde(default)]
    pub dest_host: String,
    #[serde(default)]
    pub dest_port: u16,
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct FtpConnectReq {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub auth_mode: Option<String>,
    #[serde(default)]
    pub private_key_path: Option<String>,
    #[serde(default)]
    pub private_key_pass: Option<String>,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    #[serde(default)]
    pub keepalive_secs: Option<u32>,
    #[serde(default)]
    pub term_type: Option<String>,
    #[serde(default)]
    pub sftp_path: Option<String>,
    #[serde(default)]
    pub env: Option<Vec<SshEnvPair>>,
    #[serde(default)]
    pub tunnels: Option<Vec<SshTunnelSpec>>,
    #[serde(default)]
    pub proxy_mode: Option<String>,
    #[serde(default)]
    pub proxy_host: Option<String>,
    #[serde(default)]
    pub proxy_port: Option<u16>,
    #[serde(default)]
    pub proxy_username: Option<String>,
    #[serde(default)]
    pub proxy_password: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct FtpConnectResp {
    pub session_id: String,
    pub cwd: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct FtpDirEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct FtpListResult {
    pub cwd: String,
    pub entries: Vec<FtpDirEntry>,
}

#[derive(Debug, Deserialize)]
pub struct FtpWriteReq {
    pub session_id: String,
    pub data: String,
}

#[derive(Debug, Deserialize)]
pub struct FtpResizeReq {
    pub session_id: String,
    pub cols: u32,
    pub rows: u32,
}

#[derive(Clone, Serialize)]
pub(super) struct SshOutput {
    session_id: String,
    data: String,
}

#[derive(Clone, Serialize)]
pub(super) struct SshTransfer {
    session_id: String,
    kind: String,
    name: String,
    transferred: u64,
    total: u64,
    index: u32,
    count: u32,
}

