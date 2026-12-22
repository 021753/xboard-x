use super::*;
use super::connection::*;
use super::sftp::*;

pub(super) fn is_timeout(err: &std::io::Error) -> bool {
    matches!(err.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted)
}

pub(super) fn is_transient_io(err: &std::io::Error) -> bool {
    if is_timeout(err) {
        return true;
    }
    let msg = err.to_string().to_ascii_lowercase();
    msg.contains("would block")
        || msg.contains("eagain")
        || msg.contains("temporarily")
        || msg.contains("timeout")
        || msg.contains("transport read")
        || msg.contains("transport write")
}

pub(super) fn write_channel(channel: &mut ssh2::Channel, mut data: &[u8]) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !data.is_empty() {
        match channel.write(data) {
            Ok(0) => thread::sleep(Duration::from_millis(8)),
            Ok(n) => data = &data[n..],
            Err(e) if is_transient_io(&e) => {
                if Instant::now() > deadline {
                    return Err(format!("写入超时: {e}"));
                }
                thread::sleep(Duration::from_millis(8));
            }
            Err(e) => return Err(format!("写入失败: {e}")),
        }
    }
    let _ = channel.flush();
    Ok(())
}

pub(super) fn emit_output(app: &AppHandle, session_id: &str, data: String) {
    let _ = app.emit(
        "ssh-output",
        SshOutput {
            session_id: session_id.to_string(),
            data,
        },
    );
}

pub(super) fn session_worker(
    app: AppHandle,
    session_id: String,
    session: Session,
    rx: Receiver<SshCmd>,
    term_type: String,
    env: Vec<SshEnvPair>,
) {
    session.set_timeout(15_000);
    let mut channel = match session.channel_session() {
        Ok(ch) => ch,
        Err(e) => {
            emit_output(&app, &session_id, format!("\r\n创建终端失败: {e}\r\n"));
            return;
        }
    };
    let term = if term_type.trim().is_empty() {
        "xterm-256color"
    } else {
        term_type.trim()
    };
    if let Err(e) = channel.request_pty(term, None, Some((120, 32, 0, 0))) {
        emit_output(&app, &session_id, format!("\r\n申请 PTY 失败: {e}\r\n"));
        return;
    }
    for pair in env {
        if pair.name.trim().is_empty() {
            continue;
        }
        let _ = channel.setenv(&pair.name, &pair.value);
    }
    if let Err(e) = channel.shell() {
        emit_output(&app, &session_id, format!("\r\n启动 Shell 失败: {e}\r\n"));
        return;
    }

    const PTY_TIMEOUT_MS: u32 = 80;
    session.set_blocking(true);
    session.set_timeout(PTY_TIMEOUT_MS);

    let restore_pty = || {
        session.set_blocking(true);
        session.set_timeout(PTY_TIMEOUT_MS);
    };

    let mut buf = [0u8; 8192];
    let mut last_keepalive = Instant::now();
    let mut hard_fail = 0u8;
    'outer: loop {
        loop {
            match rx.try_recv() {
                Ok(SshCmd::Write(bytes)) => {
                    if let Err(e) = write_channel(&mut channel, &bytes) {
                        emit_output(&app, &session_id, format!("\r\n{e}\r\n"));
                        break 'outer;
                    }
                }
                Ok(SshCmd::Resize { cols, rows }) => {
                    let _ = channel.request_pty_size(cols, rows, Some(0), Some(0));
                }
                Ok(SshCmd::ListDir { path, reply }) => {
                    session.set_timeout(12_000);
                    let resolved = if path.trim().is_empty() {
                        match read_shell_cwd(&app, &session_id, &session, &mut channel) {
                            Ok(cwd) if is_sane_unix_dir(&cwd) => cwd,
                            Err(e) => {
                                restore_pty();
                                let _ = reply.send(Err(e));
                                continue;
                            }
                            _ => {
                                restore_pty();
                                let _ = reply.send(Err("无法读取终端当前目录".into()));
                                continue;
                            }
                        }
                    } else {
                        path
                    };
                    let result = list_dir_with_session(&session, &resolved);
                    restore_pty();
                    let _ = reply.send(result);
                }
                Ok(SshCmd::UploadBatch { dirs, files, reply }) => {
                    session.set_timeout(0);
                    let result =
                        upload_batch_with_session(&app, &session_id, &session, &dirs, &files);
                    restore_pty();
                    let _ = reply.send(result);
                }
                Ok(SshCmd::Download {
                    remote,
                    local,
                    name,
                    reply,
                }) => {
                    session.set_timeout(0);
                    let result = download_with_session(
                        &app, &session_id, &session, &remote, &local, &name,
                    );
                    restore_pty();
                    let _ = reply.send(result);
                }
                Ok(SshCmd::MkDir { path, reply }) => {
                    session.set_timeout(12_000);
                    let result = mkdir_with_session(&session, &path);
                    restore_pty();
                    let _ = reply.send(result);
                }
                Ok(SshCmd::Rename { from, to, reply }) => {
                    session.set_timeout(12_000);
                    let result = rename_with_session(&session, &from, &to);
                    restore_pty();
                    let _ = reply.send(result);
                }
                Ok(SshCmd::Remove { path, is_dir, reply }) => {
                    session.set_timeout(60_000);
                    let result = remove_with_session(&session, &path, is_dir);
                    restore_pty();
                    let _ = reply.send(result);
                }
                Ok(SshCmd::Chmod { path, mode, reply }) => {
                    session.set_timeout(12_000);
                    let result = chmod_with_session(&session, &path, mode);
                    restore_pty();
                    let _ = reply.send(result);
                }
                Ok(SshCmd::DownloadDir {
                    remote,
                    local,
                    name,
                    reply,
                }) => {
                    session.set_timeout(0);
                    let dest = local.join(&name);
                    let result = download_tree(&app, &session_id, &session, &remote, &dest);
                    restore_pty();
                    let _ = reply.send(result);
                }
                Ok(SshCmd::Exec {
                    command,
                    timeout_secs,
                    reply,
                }) => {
                    let secs = timeout_secs.clamp(8, 300);
                    session.set_timeout(2_000);
                    let result = exec_with_session(&session, &command, Duration::from_secs(secs));
                    restore_pty();
                    let _ = reply.send(result);
                }
                Ok(SshCmd::Close) => break 'outer,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'outer,
            }
        }

        if last_keepalive.elapsed() >= Duration::from_secs(15) {
            let _ = session.keepalive_send();
            last_keepalive = Instant::now();
        }

        match channel.read(&mut buf) {
            Ok(0) => {
                hard_fail = 0;
                if channel.eof() {
                    emit_output(&app, &session_id, "\r\n连接已关闭\r\n".into());
                    break;
                }
            }
            Ok(n) => {
                hard_fail = 0;
                emit_output(
                    &app,
                    &session_id,
                    String::from_utf8_lossy(&buf[..n]).into_owned(),
                );
            }
            Err(e) if is_transient_io(&e) => {
                hard_fail = 0;
            }
            Err(e) => {
                hard_fail = hard_fail.saturating_add(1);
                if hard_fail >= 3 {
                    emit_output(&app, &session_id, format!("\r\n读取失败: {e}\r\n"));
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    let _ = channel.close();
    SESSIONS.lock().remove(&session_id);
}

pub(super) async fn run_blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("任务中断: {e}"))?
}

#[tauri::command]
pub async fn ftp_test_connection(req: FtpConnectReq) -> Result<String, String> {
    run_blocking(move || {
        if req.host.trim().is_empty() {
            return Err("请填写主机".into());
        }
        if req.username.trim().is_empty() {
            return Err("请填写用户名".into());
        }
        let _session = open_session(&req)?;
        Ok(format!(
            "连接成功：{}@{}:{}",
            req.username.trim(),
            req.host.trim(),
            req.port
        ))
    })
    .await
}

#[tauri::command]
pub async fn ftp_connect(app: AppHandle, req: FtpConnectReq) -> Result<FtpConnectResp, String> {
    run_blocking(move || {
        let session = open_session(&req)?;
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        spawn_local_tunnels(&req, stop.clone());
        let session_id = Uuid::new_v4().to_string();
        let (tx, rx) = mpsc::channel();
        SESSIONS.lock().insert(
            session_id.clone(),
            SessionHandle {
                tx: tx.clone(),
                stop,
                connect_req: Some(req.clone()),
            },
        );
        let worker_id = session_id.clone();
        let term = req
            .term_type
            .clone()
            .unwrap_or_else(|| "xterm-256color".into());
        let env = req.env.clone().unwrap_or_default();
        let cwd = req
            .sftp_path
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "/".into());
        thread::Builder::new()
            .name(format!("ssh-{worker_id}"))
            .spawn(move || session_worker(app, worker_id, session, rx, term, env))
            .map_err(|e| format!("启动终端线程失败: {e}"))?;
        Ok(FtpConnectResp {
            session_id,
            cwd,
            message: format!("已连接到 {}:{}", req.host, req.port),
        })
    })
    .await
}

#[tauri::command]
pub fn ftp_disconnect(session_id: String) -> Result<(), String> {
    if let Some(handle) = SESSIONS.lock().remove(&session_id) {
        handle.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = handle.tx.send(SshCmd::Close);
    }
    Ok(())
}

#[tauri::command]
pub async fn ftp_exec(
    session_id: String,
    command: String,
    timeout_secs: Option<u64>,
) -> Result<String, String> {
    run_blocking(move || {
        let secs = timeout_secs.unwrap_or(22).clamp(8, 300);
        let tx = worker_tx(&session_id)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(SshCmd::Exec {
            command,
            timeout_secs: secs,
            reply: reply_tx,
        })
        .map_err(|_| "终端已断开".to_string())?;
        wait_reply(reply_rx, Duration::from_secs(secs.saturating_add(4)))
    })
    .await
}

#[tauri::command]
pub async fn ftp_list_dir(session_id: String, path: String) -> Result<FtpListResult, String> {
    run_blocking(move || {
        let tx = {
            let sessions = SESSIONS.lock();
            sessions
                .get(&session_id)
                .map(|h| h.tx.clone())
                .ok_or_else(|| "会话不存在或已断开".to_string())?
        };
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(SshCmd::ListDir {
            path,
            reply: reply_tx,
        })
        .map_err(|_| "终端已断开".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(12))
            .map_err(|_| "读取目录超时".to_string())?
    })
    .await
}

pub(super) fn worker_tx(session_id: &str) -> Result<Sender<SshCmd>, String> {
    SESSIONS
        .lock()
        .get(session_id)
        .map(|h| h.tx.clone())
        .ok_or_else(|| "会话不存在或已断开".to_string())
}

pub(super) fn wait_reply<T>(rx: Receiver<Result<T, String>>, timeout: Duration) -> Result<T, String> {
    rx.recv_timeout(timeout)
        .map_err(|_| "操作超时".to_string())?
}

pub(super) fn walk_upload_tree(
    path: &Path,
    remote_parent: &str,
    dirs: &mut Vec<String>,
    files: &mut Vec<UploadFileTask>,
    depth: u8,
) -> Result<(), String> {
    if depth > 48 {
        return Err("目录层级过深，无法上传".into());
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| "无效的本地路径".to_string())?;
    let meta = path
        .symlink_metadata()
        .map_err(|e| format!("读取本地路径失败: {e}"))?;
    if meta.is_dir() {
        let remote = join_remote(remote_parent, &name);
        dirs.push(remote.clone());
        for entry in std::fs::read_dir(path).map_err(|e| format!("读取本地文件夹失败: {e}"))? {
            let entry = entry.map_err(|e| format!("读取本地文件夹失败: {e}"))?;
            walk_upload_tree(&entry.path(), &remote, dirs, files, depth.saturating_add(1))?;
        }
        Ok(())
    } else if meta.is_file() {
        let remote = join_remote(remote_parent, &name);
        files.push(UploadFileTask {
            local: path.to_path_buf(),
            remote,
            name,
            size: meta.len(),
        });
        Ok(())
    } else {
        Ok(())
    }
}

pub(super) fn collect_uploads(
    paths: Vec<PathBuf>,
    remote_dir: &str,
) -> Result<(Vec<String>, Vec<UploadFileTask>), String> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for path in paths {
        walk_upload_tree(&path, remote_dir, &mut dirs, &mut files, 0)?;
    }
    dirs.sort_by_key(|d| d.matches('/').count());
    dirs.dedup();
    if files.is_empty() && dirs.is_empty() {
        return Err("没有可上传的文件".into());
    }
    Ok((dirs, files))
}

#[derive(Debug, Serialize)]
pub struct LocalUploadItem {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
}

pub(super) fn dir_size(path: &Path, depth: u8) -> u64 {
    if depth > 48 {
        return 0;
    }
    let mut total = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            total = total.saturating_add(meta.len());
        } else if meta.is_dir() {
            total = total.saturating_add(dir_size(&entry.path(), depth.saturating_add(1)));
        }
    }
    total
}

pub(super) fn local_upload_item(path: &Path) -> Result<LocalUploadItem, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| "无效的本地路径".to_string())?;
    let meta = path
        .symlink_metadata()
        .map_err(|e| format!("读取本地路径失败: {e}"))?;
    if meta.is_dir() {
        Ok(LocalUploadItem {
            path: path.to_string_lossy().into_owned(),
            name,
            size: dir_size(path, 0),
            is_dir: true,
        })
    } else if meta.is_file() {
        Ok(LocalUploadItem {
            path: path.to_string_lossy().into_owned(),
            name,
            size: meta.len(),
            is_dir: false,
        })
    } else {
        Err("不支持的文件类型".into())
    }
}

#[tauri::command]
pub async fn ftp_pick_local(folders: bool) -> Result<Vec<LocalUploadItem>, String> {
    run_blocking(move || {
        let paths = if folders {
            rfd::FileDialog::new()
                .set_title("选择要上传的文件夹")
                .pick_folders()
                .unwrap_or_default()
        } else {
            rfd::FileDialog::new()
                .set_title("选择要上传的文件")
                .pick_files()
                .unwrap_or_default()
        };
        paths.iter().map(|p| local_upload_item(p)).collect()
    })
    .await
}

#[tauri::command]
pub async fn ftp_inspect_local(paths: Vec<String>) -> Result<Vec<LocalUploadItem>, String> {
    run_blocking(move || {
        let mut items = Vec::new();
        for path in paths {
            match local_upload_item(Path::new(&path)) {
                Ok(item) => items.push(item),
                Err(_) => continue,
            }
        }
        Ok(items)
    })
    .await
}

#[tauri::command]
pub async fn ftp_upload(
    app: AppHandle,
    session_id: String,
    remote_dir: String,
    local_paths: Option<Vec<String>>,
) -> Result<Vec<String>, String> {
    let picked: Vec<PathBuf> = if let Some(paths) = local_paths {
        if paths.is_empty() {
            return Err("没有可上传的文件".into());
        }
        paths.into_iter().map(PathBuf::from).collect()
    } else {
        run_blocking(|| {
            rfd::FileDialog::new()
                .set_title("选择要上传的文件")
                .pick_files()
                .ok_or_else(|| "已取消".to_string())
        })
        .await?
    };
    if picked.is_empty() {
        return Err("已取消".into());
    }
    run_blocking(move || {
        let (dirs, files) = collect_uploads(picked, &remote_dir)?;
        let names: Vec<String> = files.iter().map(|f| f.name.clone()).collect();
        let (tx, stop, connect_req) = {
            let sessions = SESSIONS.lock();
            let handle = sessions
                .get(&session_id)
                .ok_or_else(|| "会话不存在或已断开".to_string())?;
            (
                handle.tx.clone(),
                handle.stop.clone(),
                handle.connect_req.clone(),
            )
        };

        if let Some(req) = connect_req {
            if let Some(res) =
                try_upload_batch_concurrent(&app, &session_id, &req, &stop, &dirs, &files)
            {
                res?;
                return Ok(names);
            }
        }

        // 若服务器限制并发连接或非 SSH 会话，则无缝回退到主会话复用单 SFTP 通道上传
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(SshCmd::UploadBatch {
            dirs,
            files,
            reply: reply_tx,
        })
        .map_err(|_| "终端已断开".to_string())?;
        wait_reply(reply_rx, Duration::from_secs(3600))?;
        Ok(names)
    })
    .await
}

pub(super) fn safe_local_name(name: &str, fallback: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err("文件名无效".into());
    }
    let cleaned: String = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .unwrap_or(fallback)
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return Err("文件名无效".into());
    }
    Ok(cleaned)
}

#[tauri::command]
pub async fn ftp_download(
    session_id: String,
    remote_path: String,
    file_name: String,
    local_path: Option<String>,
) -> Result<String, String> {
    let safe_name = safe_local_name(&file_name, "download.bin")?;
    let default_name = safe_name.clone();
    let local = match local_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some("temp") | Some("__temp__") => {
            let dir = std::env::temp_dir().join("xboard-open");
            let _ = tokio::fs::create_dir_all(&dir).await;
            dir.join(&safe_name)
        }
        Some(path) => PathBuf::from(path),
        None => {
            run_blocking(move || {
                rfd::FileDialog::new()
                    .set_title("保存文件")
                    .set_file_name(&default_name)
                    .save_file()
                    .ok_or_else(|| "已取消".to_string())
            })
            .await?
        }
    };
    run_blocking(move || {
        let tx = worker_tx(&session_id)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(SshCmd::Download {
            remote: remote_path,
            local: local.clone(),
            name: file_name,
            reply: reply_tx,
        })
        .map_err(|_| "终端已断开".to_string())?;
        wait_reply(reply_rx, Duration::from_secs(3600))?;
        Ok(local.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
pub async fn ftp_mkdir(session_id: String, path: String) -> Result<(), String> {
    run_blocking(move || {
        let tx = worker_tx(&session_id)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(SshCmd::MkDir {
            path,
            reply: reply_tx,
        })
        .map_err(|_| "终端已断开".to_string())?;
        wait_reply(reply_rx, Duration::from_secs(12))
    })
    .await
}

#[tauri::command]
pub async fn ftp_rename(session_id: String, from: String, to: String) -> Result<(), String> {
    run_blocking(move || {
        let tx = worker_tx(&session_id)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(SshCmd::Rename {
            from,
            to,
            reply: reply_tx,
        })
        .map_err(|_| "终端已断开".to_string())?;
        wait_reply(reply_rx, Duration::from_secs(12))
    })
    .await
}

#[tauri::command]
pub async fn ftp_remove(session_id: String, path: String, is_dir: bool) -> Result<(), String> {
    run_blocking(move || {
        let tx = worker_tx(&session_id)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(SshCmd::Remove {
            path,
            is_dir,
            reply: reply_tx,
        })
        .map_err(|_| "终端已断开".to_string())?;
        wait_reply(reply_rx, Duration::from_secs(120))
    })
    .await
}

#[tauri::command]
pub async fn ftp_chmod(session_id: String, path: String, mode: u32) -> Result<(), String> {
    run_blocking(move || {
        let tx = worker_tx(&session_id)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(SshCmd::Chmod {
            path,
            mode,
            reply: reply_tx,
        })
        .map_err(|_| "终端已断开".to_string())?;
        wait_reply(reply_rx, Duration::from_secs(12))
    })
    .await
}

#[tauri::command]
pub async fn ftp_download_dir(
    session_id: String,
    remote_path: String,
    dir_name: String,
) -> Result<String, String> {
    let safe_dir = safe_local_name(&dir_name, "folder")?;
    let local = run_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择保存文件夹")
            .pick_folder()
            .ok_or_else(|| "已取消".to_string())
    })
    .await?;
    let saved = local.join(&safe_dir);
    run_blocking(move || {
        let tx = worker_tx(&session_id)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(SshCmd::DownloadDir {
            remote: remote_path,
            local,
            name: safe_dir,
            reply: reply_tx,
        })
        .map_err(|_| "终端已断开".to_string())?;
        wait_reply(reply_rx, Duration::from_secs(3600))?;
        Ok(saved.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
pub fn ftp_write(req: FtpWriteReq) -> Result<(), String> {
    let tx = {
        let sessions = SESSIONS.lock();
        sessions
            .get(&req.session_id)
            .map(|h| h.tx.clone())
            .ok_or_else(|| "会话不存在或已断开".to_string())?
    };
    tx.send(SshCmd::Write(req.data.into_bytes()))
        .map_err(|_| "终端已断开".to_string())?;
    Ok(())
}

#[tauri::command]
pub fn ftp_resize(req: FtpResizeReq) -> Result<(), String> {
    let tx = {
        let sessions = SESSIONS.lock();
        sessions
            .get(&req.session_id)
            .map(|h| h.tx.clone())
            .ok_or_else(|| "会话不存在或已断开".to_string())?
    };
    tx.send(SshCmd::Resize {
        cols: req.cols.max(20),
        rows: req.rows.max(8),
    })
    .map_err(|_| "终端已断开".to_string())?;
    Ok(())
}

