use super::*;
use super::connection::*;
use super::worker::{emit_output, is_timeout, is_transient_io, write_channel};

pub(super) fn format_mtime(t: i64) -> Option<String> {
    if t <= 0 {
        return None;
    }
    let dt = UNIX_EPOCH + Duration::from_secs(t as u64);
    let secs = dt.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    let days = secs / 86400;
    let rem = secs % 86400;
    let h = rem / 3600;
    let m = (rem % 3600) / 60;
    let s = rem % 60;
    Some(format!("{days}d {h:02}:{m:02}:{s:02}"))
}

pub(super) fn join_remote(dir: &str, name: &str) -> String {
    let dir = dir.trim().trim_end_matches('/');
    if dir.is_empty() {
        format!("/{}", name.trim_start_matches('/'))
    } else {
        format!("{}/{}", dir, name.trim_start_matches('/'))
    }
}

/// Keep Unix remote paths as-is. `Path::new("/www")` on Windows becomes `\www`,
/// which OpenSSH SFTP reports as "no such file".
pub(super) fn unix_path(path: &str) -> PathBuf {
    let normalized = if path.is_empty() { "/" } else { path };
    #[cfg(windows)]
    {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        PathBuf::from(OsString::from_wide(
            &normalized.encode_utf16().collect::<Vec<u16>>(),
        ))
    }
    #[cfg(not(windows))]
    {
        PathBuf::from(normalized)
    }
}

pub(super) fn path_to_unix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub(super) fn is_sane_unix_dir(path: &str) -> bool {
    let p = path.trim().trim_matches('\r').trim();
    if p.is_empty() || p.len() > 1024 || !p.starts_with('/') {
        return false;
    }
    !p.contains('%')
        && !p.contains('$')
        && !p.contains('\n')
        && !p.contains('\0')
        && !p.chars().any(|c| c.is_control())
}

pub(super) fn extract_xbwd(text: &str) -> Option<String> {
    let mut found = None;
    let mut rest = text;
    while let Some(start) = rest.find("XBPWD{") {
        let after = &rest[start + 6..];
        match after.find("}XBPWD") {
            Some(end) => {
                let cwd = after[..end].trim().trim_matches('\r').trim();
                if is_sane_unix_dir(cwd) {
                    found = Some(cwd.to_string());
                }
                rest = &after[end + 6..];
            }
            None => break,
        }
    }
    found
}

pub(super) fn strip_xbwd(text: &str) -> String {
    text.lines()
        .filter(|line| {
            let t = line.trim();
            !t.contains("XBPWD") && !t.contains("printf '%s%s%s")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn read_shell_cwd(
    app: &AppHandle,
    session_id: &str,
    session: &Session,
    channel: &mut ssh2::Channel,
) -> Result<String, String> {
    let mut buf = [0u8; 8192];
    session.set_timeout(80);
    loop {
        match channel.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => emit_output(
                app,
                session_id,
                String::from_utf8_lossy(&buf[..n]).into_owned(),
            ),
            Err(e) if is_transient_io(&e) => break,
            Err(e) => return Err(format!("读取终端失败: {e}")),
        }
    }
    write_channel(
        channel,
        b"printf '%s%s%s\\n' 'XBPWD{' \"$PWD\" '}XBPWD'\n",
    )?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut acc = String::new();
    session.set_timeout(150);
    while Instant::now() < deadline {
        match channel.read(&mut buf) {
            Ok(0) => thread::sleep(Duration::from_millis(20)),
            Ok(n) => {
                acc.push_str(&String::from_utf8_lossy(&buf[..n]));
                if let Some(cwd) = extract_xbwd(&acc) {
                    let rest = strip_xbwd(&acc);
                    if !rest.trim().is_empty() {
                        emit_output(app, session_id, rest);
                    }
                    return Ok(cwd);
                }
            }
            Err(e) if is_transient_io(&e) => thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(format!("读取终端失败: {e}")),
        }
    }
    if !acc.is_empty() {
        emit_output(app, session_id, strip_xbwd(&acc));
    }
    Err("无法读取终端当前目录".into())
}

pub(super) fn emit_transfer(app: &AppHandle, payload: SshTransfer) {
    let _ = app.emit("ssh-transfer", payload);
}

pub(super) fn copy_with_progress(
    app: &AppHandle,
    session_id: &str,
    kind: &str,
    name: &str,
    index: u32,
    count: u32,
    total: u64,
    src: &mut impl Read,
    dst: &mut impl Write,
) -> Result<u64, String> {
    let mut buf = vec![0u8; TRANSFER_BUF_SIZE];
    let mut transferred = 0u64;
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut last_bytes = 0u64;

    let emit = |transferred: u64| {
        emit_transfer(
            app,
            SshTransfer {
                session_id: session_id.to_string(),
                kind: kind.to_string(),
                name: name.to_string(),
                transferred,
                total,
                index,
                count,
            },
        );
    };
    emit(0);

    loop {
        let n = src
            .read(&mut buf)
            .map_err(|e| format!("读取失败: {e}"))?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n])
            .map_err(|e| format!("写入失败: {e}"))?;
        transferred += n as u64;
        if transferred - last_bytes >= 256 * 1024 || last_emit.elapsed() >= Duration::from_millis(120)
        {
            emit(transferred);
            last_emit = Instant::now();
            last_bytes = transferred;
        }
    }
    dst.flush().ok();
    emit(transferred);
    Ok(transferred)
}

pub(super) fn shell_single_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

pub(super) fn try_exec_mkdir_batch(session: &Session, dirs: &[String]) -> bool {
    if dirs.len() < 2 {
        return false;
    }
    let dir_set: HashSet<&str> = dirs.iter().map(|d| d.as_str()).collect();
    let leaves: Vec<&str> = dirs
        .iter()
        .map(|d| d.as_str())
        .filter(|d| {
            let prefix = format!("{}/", d.trim_end_matches('/'));
            !dir_set.iter().any(|other| *other != *d && other.starts_with(&prefix))
        })
        .collect();
    let targets = if leaves.is_empty() {
        dirs.iter().map(|d| d.as_str()).collect::<Vec<_>>()
    } else {
        leaves
    };

    session.set_timeout(12_000);
    let mut ok = true;
    let mut idx = 0;
    while idx < targets.len() {
        let mut cmd = String::from("mkdir -p --");
        let mut batch_count = 0usize;
        while idx < targets.len() && batch_count < 60 {
            let quoted = shell_single_quote(targets[idx]);
            if batch_count > 0 && cmd.len() + 1 + quoted.len() > 16_000 {
                break;
            }
            cmd.push(' ');
            cmd.push_str(&quoted);
            idx += 1;
            batch_count += 1;
        }
        let step_ok = (|| -> bool {
            let Ok(mut ch) = session.channel_session() else {
                return false;
            };
            if ch.exec(&cmd).is_err() {
                return false;
            }
            let mut sink = [0u8; 512];
            while let Ok(n) = ch.read(&mut sink) {
                if n == 0 {
                    break;
                }
            }
            let _ = ch.wait_close();
            ch.exit_status().map(|code| code == 0).unwrap_or(false)
        })();
        if !step_ok {
            ok = false;
            break;
        }
    }
    session.set_timeout(0);
    ok
}

pub(super) fn ensure_remote_dirs_with_sftp(
    session: &Session,
    sftp: &ssh2::Sftp,
    dirs: &[String],
) -> Result<(), String> {
    if dirs.is_empty() {
        return Ok(());
    }
    if try_exec_mkdir_batch(session, dirs) {
        return Ok(());
    }
    for dir in dirs {
        match sftp.mkdir(&unix_path(dir), 0o755) {
            Ok(()) => {}
            Err(e) => {
                let lower = e.to_string().to_ascii_lowercase();
                if !(lower.contains("exist") || lower.contains("failure")) {
                    return Err(format!("创建文件夹失败({dir}): {e}"));
                }
            }
        }
    }
    Ok(())
}

pub(super) struct BatchProgress {
    app: AppHandle,
    session_id: String,
    grand_total: u64,
    total_files: u32,
    transferred: AtomicU64,
    completed: AtomicU32,
    emit_gate: Mutex<(Instant, u64)>,
}

impl BatchProgress {
    fn new(app: AppHandle, session_id: String, grand_total: u64, total_files: u32) -> Self {
        Self {
            app,
            session_id,
            grand_total,
            total_files: total_files.max(1),
            transferred: AtomicU64::new(0),
            completed: AtomicU32::new(0),
            emit_gate: Mutex::new((Instant::now() - Duration::from_secs(1), 0)),
        }
    }

    fn emit_now(&self, name: &str) {
        let transferred = self.transferred.load(Ordering::Relaxed);
        let done = self.completed.load(Ordering::Acquire);
        let index = (done + 1).min(self.total_files);
        emit_transfer(
            &self.app,
            SshTransfer {
                session_id: self.session_id.clone(),
                kind: "upload".into(),
                name: name.to_string(),
                transferred,
                total: self.grand_total,
                index,
                count: self.total_files,
            },
        );
    }

    fn add_bytes(&self, delta: u64, name: &str) {
        let now_bytes = self
            .transferred
            .fetch_add(delta, Ordering::Relaxed)
            .saturating_add(delta);
        let should_emit = {
            let mut gate = self.emit_gate.lock();
            if now_bytes.saturating_sub(gate.1) >= 256 * 1024
                || gate.0.elapsed() >= Duration::from_millis(90)
            {
                gate.0 = Instant::now();
                gate.1 = now_bytes;
                true
            } else {
                false
            }
        };
        if should_emit {
            self.emit_now(name);
        }
    }

    fn finish_file(&self, name: &str) {
        let done = self.completed.fetch_add(1, Ordering::AcqRel) + 1;
        let now_bytes = self.transferred.load(Ordering::Relaxed);
        let should_emit = {
            let mut gate = self.emit_gate.lock();
            if done >= self.total_files
                || now_bytes.saturating_sub(gate.1) >= 128 * 1024
                || gate.0.elapsed() >= Duration::from_millis(80)
            {
                gate.0 = Instant::now();
                gate.1 = now_bytes;
                true
            } else {
                false
            }
        };
        if should_emit {
            let index = done.min(self.total_files);
            emit_transfer(
                &self.app,
                SshTransfer {
                    session_id: self.session_id.clone(),
                    kind: "upload".into(),
                    name: name.to_string(),
                    transferred: now_bytes,
                    total: self.grand_total,
                    index,
                    count: self.total_files,
                },
            );
        }
    }

    fn emit_final(&self, last_name: &str) {
        emit_transfer(
            &self.app,
            SshTransfer {
                session_id: self.session_id.clone(),
                kind: "upload".into(),
                name: last_name.to_string(),
                transferred: self.grand_total,
                total: self.grand_total,
                index: self.total_files,
                count: self.total_files,
            },
        );
    }
}

pub(super) fn upload_task_with_sftp(
    session: &Session,
    sftp: &mut ssh2::Sftp,
    task: &UploadFileTask,
    buf: &mut [u8],
    progress: &BatchProgress,
    cancel: &AtomicBool,
    session_stop: Option<&AtomicBool>,
) -> Result<(), String> {
    let mut src = StdFile::open(&task.local)
        .map_err(|e| format!("打开本地文件失败({}): {e}", task.name))?;
    let remote_path = unix_path(&task.remote);
    let mut dst = match sftp.create(&remote_path) {
        Ok(file) => file,
        Err(first_err) => {
            if let Ok(reopened) = session.sftp() {
                *sftp = reopened;
                sftp.create(&remote_path)
                    .map_err(|e| format!("创建远程文件失败({}): {e}", task.name))?
            } else {
                return Err(format!("创建远程文件失败({}): {first_err}", task.name));
            }
        }
    };

    loop {
        if cancel.load(Ordering::Relaxed)
            || session_stop.is_some_and(|s| s.load(Ordering::Relaxed))
        {
            return Err("上传已取消".into());
        }
        let n = src
            .read(buf)
            .map_err(|e| format!("读取本地文件失败({}): {e}", task.name))?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n])
            .map_err(|e| format!("写入远程文件失败({}): {e}", task.name))?;
        progress.add_bytes(n as u64, &task.name);
    }
    dst.flush()
        .map_err(|e| format!("刷盘远程文件失败({}): {e}", task.name))?;
    drop(dst);
    progress.finish_file(&task.name);
    Ok(())
}

pub(super) fn upload_batch_with_session(
    app: &AppHandle,
    session_id: &str,
    session: &Session,
    dirs: &[String],
    files: &[UploadFileTask],
) -> Result<(), String> {
    let mut sftp = session
        .sftp()
        .map_err(|e| format!("打开 SFTP 失败: {e}"))?;
    ensure_remote_dirs_with_sftp(session, &sftp, dirs)?;
    if files.is_empty() {
        return Ok(());
    }
    let grand_total: u64 = files.iter().map(|f| f.size).sum();
    let progress = BatchProgress::new(
        app.clone(),
        session_id.to_string(),
        grand_total,
        files.len() as u32,
    );
    let cancel = AtomicBool::new(false);
    let mut buf = vec![0u8; TRANSFER_BUF_SIZE];
    progress.emit_now(&files[0].name);
    for task in files {
        upload_task_with_sftp(session, &mut sftp, task, &mut buf, &progress, &cancel, None)?;
    }
    if let Some(last) = files.last() {
        progress.emit_final(&last.name);
    }
    Ok(())
}

/// 使用独立 SSH/SFTP 连接池并发上传。若服务器拒绝建立独立连接则返回 None，由调用方回退到主会话单连接上传。
pub(super) fn try_upload_batch_concurrent(
    app: &AppHandle,
    session_id: &str,
    req: &FtpConnectReq,
    session_stop: &Arc<AtomicBool>,
    dirs: &[String],
    files: &[UploadFileTask],
) -> Option<Result<(), String>> {
    let desired = if files.is_empty() {
        1
    } else {
        files.len().clamp(1, MAX_UPLOAD_CONCURRENCY)
    };

    let sessions: Vec<Session> = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(desired);
        for _ in 0..desired {
            handles.push(scope.spawn(|| open_session(req).ok()));
        }
        handles
            .into_iter()
            .filter_map(|h| h.join().ok().flatten())
            .collect()
    });

    if sessions.is_empty() {
        return None;
    }

    // 批量建目录（先尝试 mkdir -p，不成功则复用当前已建好的 SFTP 通道）
    if !dirs.is_empty() {
        let sftp = match sessions[0].sftp() {
            Ok(s) => s,
            Err(e) => return Some(Err(format!("打开 SFTP 失败: {e}"))),
        };
        if let Err(e) = ensure_remote_dirs_with_sftp(&sessions[0], &sftp, dirs) {
            return Some(Err(e));
        }
    }

    if files.is_empty() {
        return Some(Ok(()));
    }

    // 大文件优先调度（LPT），减少尾部等待时间
    let mut sorted: Vec<UploadFileTask> = files.to_vec();
    sorted.sort_by(|a, b| b.size.cmp(&a.size));
    let first_name = sorted[0].name.clone();
    let last_name = sorted
        .last()
        .map(|f| f.name.clone())
        .unwrap_or_else(|| first_name.clone());
    let grand_total: u64 = sorted.iter().map(|f| f.size).sum();
    let total_files = sorted.len() as u32;

    let queue = Mutex::new(VecDeque::from(sorted));
    let progress = BatchProgress::new(app.clone(), session_id.to_string(), grand_total, total_files);
    let cancel = AtomicBool::new(false);
    let first_err: Mutex<Option<String>> = Mutex::new(None);
    progress.emit_now(&first_name);

    thread::scope(|scope| {
        for session in sessions {
            let queue_ref = &queue;
            let progress_ref = &progress;
            let cancel_ref = &cancel;
            let err_ref = &first_err;
            let stop_ref = session_stop.as_ref();
            scope.spawn(move || {
                let mut sftp = match session.sftp() {
                    Ok(s) => s,
                    Err(e) => {
                        let mut guard = err_ref.lock();
                        if guard.is_none() {
                            *guard = Some(format!("打开 SFTP 失败: {e}"));
                        }
                        cancel_ref.store(true, Ordering::Relaxed);
                        return;
                    }
                };
                let mut buf = vec![0u8; TRANSFER_BUF_SIZE];
                loop {
                    if cancel_ref.load(Ordering::Relaxed) || stop_ref.load(Ordering::Relaxed) {
                        break;
                    }
                    let task = {
                        let mut q = queue_ref.lock();
                        q.pop_front()
                    };
                    let Some(task) = task else {
                        break;
                    };
                    if let Err(e) = upload_task_with_sftp(
                        &session,
                        &mut sftp,
                        &task,
                        &mut buf,
                        progress_ref,
                        cancel_ref,
                        Some(stop_ref),
                    ) {
                        let mut guard = err_ref.lock();
                        if guard.is_none() {
                            *guard = Some(e);
                        }
                        cancel_ref.store(true, Ordering::Relaxed);
                        break;
                    }
                }
            });
        }
    });

    if let Some(err) = first_err.into_inner() {
        return Some(Err(err));
    }
    if session_stop.load(Ordering::Relaxed) {
        return Some(Err("终端已断开".into()));
    }
    progress.emit_final(&last_name);
    Some(Ok(()))
}

pub(super) fn download_with_session(
    app: &AppHandle,
    session_id: &str,
    session: &Session,
    remote: &str,
    local: &Path,
    name: &str,
) -> Result<(), String> {
    let sftp = session
        .sftp()
        .map_err(|e| format!("打开 SFTP 失败: {e}"))?;
    let total = sftp
        .stat(&unix_path(remote))
        .ok()
        .and_then(|s| s.size)
        .unwrap_or(0);
    let mut src = sftp
        .open(&unix_path(remote))
        .map_err(|e| format!("打开远程文件失败: {e}"))?;
    if let Some(parent) = local.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let mut dst = StdFile::create(local).map_err(|e| format!("创建本地文件失败: {e}"))?;
    copy_with_progress(
        app, session_id, "download", name, 1, 1, total, &mut src, &mut dst,
    )?;
    Ok(())
}

pub(super) fn mkdir_with_session(session: &Session, path: &str) -> Result<(), String> {
    let sftp = session
        .sftp()
        .map_err(|e| format!("打开 SFTP 失败: {e}"))?;
    sftp.mkdir(&unix_path(path), 0o755)
        .map_err(|e| format!("创建文件夹失败: {e}"))?;
    Ok(())
}

pub(super) fn assert_safe_remote(path: &str) -> Result<(), String> {
    let p = path.trim();
    if p.is_empty() || p == "/" || p == "." || p == ".." {
        return Err("路径无效".into());
    }
    if p.split('/').any(|part| part == "..") {
        return Err("路径无效".into());
    }
    Ok(())
}

pub(super) fn rename_with_session(session: &Session, from: &str, to: &str) -> Result<(), String> {
    assert_safe_remote(from)?;
    assert_safe_remote(to)?;
    let sftp = session
        .sftp()
        .map_err(|e| format!("打开 SFTP 失败: {e}"))?;
    sftp.rename(&unix_path(from), &unix_path(to), None)
        .map_err(|e| format!("重命名失败: {e}"))?;
    Ok(())
}

pub(super) fn remove_tree(sftp: &ssh2::Sftp, path: &Path, is_dir: bool, depth: u8) -> Result<(), String> {
    if depth > 48 {
        return Err("目录层级过深，无法删除".into());
    }
    if is_dir {
        let entries = sftp
            .readdir(path)
            .map_err(|e| format!("读取目录失败: {e}"))?;
        for (entry_path, stat) in entries {
            let name = entry_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.is_empty() || name == "." || name == ".." {
                continue;
            }
            remove_tree(sftp, &entry_path, stat.is_dir(), depth + 1)?;
        }
        sftp.rmdir(path)
            .map_err(|e| format!("删除文件夹失败: {e}"))?;
    } else {
        sftp.unlink(path)
            .map_err(|e| format!("删除文件失败: {e}"))?;
    }
    Ok(())
}

pub(super) fn remove_with_session(session: &Session, path: &str, is_dir: bool) -> Result<(), String> {
    assert_safe_remote(path)?;
    let sftp = session
        .sftp()
        .map_err(|e| format!("打开 SFTP 失败: {e}"))?;
    remove_tree(&sftp, &unix_path(path), is_dir, 0)
}

pub(super) fn chmod_with_session(session: &Session, path: &str, mode: u32) -> Result<(), String> {
    assert_safe_remote(path)?;
    if mode > 0o777 {
        return Err("权限无效".into());
    }
    let sftp = session
        .sftp()
        .map_err(|e| format!("打开 SFTP 失败: {e}"))?;
    let mut stat = sftp
        .stat(&unix_path(path))
        .map_err(|e| format!("读取属性失败: {e}"))?;
    stat.perm = Some(mode);
    sftp.setstat(&unix_path(path), stat)
        .map_err(|e| format!("修改权限失败: {e}"))?;
    Ok(())
}

pub(super) fn download_tree(
    app: &AppHandle,
    session_id: &str,
    session: &Session,
    remote: &str,
    local: &Path,
) -> Result<(), String> {
    let sftp = session
        .sftp()
        .map_err(|e| format!("打开 SFTP 失败: {e}"))?;
    download_tree_inner(app, session_id, session, &sftp, remote, local, 0)
}

pub(super) fn download_tree_inner(
    app: &AppHandle,
    session_id: &str,
    session: &Session,
    sftp: &ssh2::Sftp,
    remote: &str,
    local: &Path,
    depth: usize,
) -> Result<(), String> {
    if depth > 48 {
        return Err("目录层级过深（可能存在符号链接循环），已中止下载".into());
    }
    std::fs::create_dir_all(local).map_err(|e| format!("创建本地文件夹失败: {e}"))?;
    let entries = sftp
        .readdir(&unix_path(remote))
        .map_err(|e| format!("读取目录失败: {e}"))?;
    for (entry_path, stat) in entries {
        let name = entry_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        let dest = local.join(&name);
        let remote_child = {
            let as_unix = path_to_unix(&entry_path);
            if as_unix.starts_with('/') {
                as_unix
            } else {
                join_remote(remote, &name)
            }
        };
        if stat.is_dir() {
            download_tree_inner(app, session_id, session, sftp, &remote_child, &dest, depth + 1)?;
        } else {
            download_with_session(app, session_id, session, &remote_child, &dest, &name)?;
        }
    }
    Ok(())
}

pub(super) fn exec_with_session(session: &Session, command: &str, timeout: Duration) -> Result<String, String> {
    let cmd = command.trim();
    if cmd.is_empty() {
        return Err("命令为空".into());
    }
    if cmd.len() > 32_000 {
        return Err("命令过长".into());
    }
    let mut channel = session
        .channel_session()
        .map_err(|e| format!("打开执行通道失败: {e}"))?;
    channel
        .exec(cmd)
        .map_err(|e| format!("执行命令失败: {e}"))?;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut buf = [0u8; 8192];
    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    loop {
        if Instant::now() >= deadline {
            timed_out = true;
            break;
        }
        match channel.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                stdout.extend_from_slice(&buf[..n]);
                if stdout.len() > 256 * 1024 {
                    break;
                }
            }
            Err(e) if is_timeout(&e) => continue,
            Err(_) => break,
        }
    }
    let mut err_ch = channel.stderr();
    loop {
        if Instant::now() >= deadline {
            timed_out = true;
            break;
        }
        match err_ch.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                stderr.extend_from_slice(&buf[..n]);
                if stderr.len() > 16 * 1024 {
                    break;
                }
            }
            Err(e) if is_timeout(&e) => break,
            Err(_) => break,
        }
    }
    let _ = channel.wait_close();
    let code = channel.exit_status().unwrap_or(-1);
    let mut out = String::from_utf8_lossy(&stdout).into_owned();
    let err = String::from_utf8_lossy(&stderr).into_owned();
    if !err.trim().is_empty() {
        if !out.ends_with('\n') && !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&err);
    }
    if timed_out {
        if !out.ends_with('\n') && !out.is_empty() {
            out.push('\n');
        }
        out.push_str("… 命令超时，可稍后刷新查看结果");
    }
    if out.len() > 48 * 1024 {
        let mut end = 48 * 1024;
        while end > 0 && !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
        out.push_str("\n… 输出已截断");
    }
    if out.trim().is_empty() {
        out = format!("(无输出，exit {code})");
    }
    Ok(out)
}

pub(super) fn dir_entries(entries: Vec<(PathBuf, ssh2::FileStat)>) -> Vec<FtpDirEntry> {
    let mut result = Vec::new();
    for (entry_path, stat) in entries {
        let name = entry_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        result.push(FtpDirEntry {
            name,
            is_dir: stat.is_dir(),
            size: stat.size.unwrap_or(0) as u64,
            modified: stat.mtime.and_then(|t| format_mtime(t as i64)),
        });
    }
    result.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
    result
}

pub(super) fn try_readdir(sftp: &ssh2::Sftp, path: &str) -> Result<Vec<FtpDirEntry>, String> {
    sftp.readdir(&unix_path(path))
        .map(dir_entries)
        .map_err(|e| format!("读取目录失败: {e}"))
}

pub(super) fn list_dir_with_session(session: &Session, path: &str) -> Result<FtpListResult, String> {
    let sftp = session
        .sftp()
        .map_err(|e| format!("打开 SFTP 失败: {e}"))?;
    let requested = if path.trim().is_empty() {
        "/"
    } else {
        path.trim()
    };
    let mut candidates: Vec<String> = vec![requested.to_string()];
    if requested != "/" && requested != "." && !requested.starts_with('/') {
        candidates.push(format!("/{requested}"));
        if let Ok(home) = sftp.realpath(&unix_path(".")) {
            let home = path_to_unix(&home);
            let home = home.trim_end_matches('/');
            if !home.is_empty() {
                candidates.push(format!(
                    "{home}/{}",
                    requested.trim_start_matches('/')
                ));
            }
        }
        if requested == "wwwroot" || requested == "www/wwwroot" {
            candidates.push("/www/wwwroot".into());
        }
    }
    candidates.push(".".into());

    let mut last_err = "读取目录失败".to_string();
    let mut seen = HashSet::new();
    for cand in candidates {
        if !seen.insert(cand.clone()) {
            continue;
        }
        match try_readdir(&sftp, &cand) {
            Ok(entries) => {
                let cwd = sftp
                    .realpath(&unix_path(&cand))
                    .ok()
                    .map(|p| path_to_unix(&p))
                    .filter(|p| !p.is_empty())
                    .unwrap_or(cand);
                return Ok(FtpListResult { cwd, entries });
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

