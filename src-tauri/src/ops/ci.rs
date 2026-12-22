use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

use std::sync::LazyLock;

static RUNNING: LazyLock<Mutex<HashMap<String, i32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static CANCEL: LazyLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CiRequest {
    pub id: String,
    #[allow(dead_code)]
    pub name: String,
    pub git_url: String,
    pub branch: String,
    pub git_user: Option<String>,
    pub git_token: Option<String>,
    pub build_cmd: String,
    pub artifact: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CiLog {
    id: String,
    line: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CiDone {
    id: String,
    ok: bool,
    artifact: String,
    is_dir: bool,
    error: String,
}

fn workspace(id: &str) -> PathBuf {
    let safe: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    crate::settings::app_data_dir().join("ci-work").join(safe)
}

fn pct(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn with_auth(url: &str, user: &str, token: &str) -> String {
    if user.is_empty() && token.is_empty() {
        return url.to_string();
    }
    let cred = if user.is_empty() {
        pct(token)
    } else {
        format!("{}:{}", pct(user), pct(token))
    };
    if let Some(rest) = url.strip_prefix("https://") {
        format!("https://{cred}@{rest}")
    } else if let Some(rest) = url.strip_prefix("http://") {
        format!("http://{cred}@{rest}")
    } else {
        url.to_string()
    }
}

fn redact(line: &str, secrets: &[String]) -> String {
    let mut out = line.to_string();
    for secret in secrets {
        if secret.len() >= 3 {
            out = out.replace(secret, "***");
        }
    }
    out
}

fn emit_line(app: &AppHandle, id: &str, line: &str, secrets: &[String]) {
    let line = redact(line, secrets);
    let _ = app.emit(
        "ci-log",
        CiLog {
            id: id.to_string(),
            line,
        },
    );
}

fn finish(app: &AppHandle, id: &str, ok: bool, artifact: &Path, is_dir: bool, error: &str) {
    RUNNING.lock().remove(id);
    CANCEL.lock().remove(id);
    let _ = app.emit(
        "ci-done",
        CiDone {
            id: id.to_string(),
            ok,
            artifact: if ok {
                artifact.to_string_lossy().into_owned()
            } else {
                String::new()
            },
            is_dir,
            error: error.to_string(),
        },
    );
}

fn cancelled(id: &str) -> bool {
    CANCEL
        .lock()
        .get(id)
        .map(|f| f.load(Ordering::Relaxed))
        .unwrap_or(false)
}

fn run_cmd(
    app: &AppHandle,
    id: &str,
    program: &str,
    args: &[String],
    cwd: &Path,
    secrets: &[String],
) -> Result<(), String> {
    if cancelled(id) {
        return Err("已取消".into());
    }
    let mut cmd = crate::win_process::sys_cmd(program);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never");
    #[cfg(unix)]
    {
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(|e| format!("无法启动 {program}: {e}"))?;
    let pid = child.id() as i32;
    RUNNING.lock().insert(id.to_string(), pid);
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let app_out = app.clone();
    let app_err = app.clone();
    let id_out = id.to_string();
    let id_err = id.to_string();
    let sec_out = secrets.to_vec();
    let sec_err = secrets.to_vec();
    fn decode_console_line(raw: &[u8]) -> String {
        let trimmed = raw
            .strip_suffix(b"\n")
            .unwrap_or(raw);
        let trimmed = trimmed
            .strip_suffix(b"\r")
            .unwrap_or(trimmed);
        if let Ok(s) = std::str::from_utf8(trimmed) {
            return s.to_string();
        }
        #[cfg(windows)]
        {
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
            if !trimmed.is_empty() && trimmed.len() <= i32::MAX as usize {
                // CP_ACP = 0 (system active ANSI code page, e.g. CP936/GBK on zh-CN Windows)
                let needed = unsafe {
                    MultiByteToWideChar(
                        0,
                        0,
                        trimmed.as_ptr(),
                        trimmed.len() as i32,
                        std::ptr::null_mut(),
                        0,
                    )
                };
                if needed > 0 {
                    let mut wide = vec![0u16; needed as usize];
                    let written = unsafe {
                        MultiByteToWideChar(
                            0,
                            0,
                            trimmed.as_ptr(),
                            trimmed.len() as i32,
                            wide.as_mut_ptr(),
                            needed,
                        )
                    };
                    if written > 0 {
                        wide.truncate(written as usize);
                        return String::from_utf16_lossy(&wide);
                    }
                }
            }
        }
        String::from_utf8_lossy(trimmed).into_owned()
    }
    let h1 = std::thread::spawn(move || {
        if let Some(out) = stdout {
            use std::io::{BufRead, BufReader};
            let mut reader = BufReader::new(out);
            let mut buf = Vec::with_capacity(512);
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) => break,
                    Ok(_) => {
                        let line = decode_console_line(&buf);
                        emit_line(&app_out, &id_out, &line, &sec_out);
                    }
                    Err(_) => break,
                }
            }
        }
    });
    let h2 = std::thread::spawn(move || {
        if let Some(err) = stderr {
            use std::io::{BufRead, BufReader};
            let mut reader = BufReader::new(err);
            let mut buf = Vec::with_capacity(512);
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) => break,
                    Ok(_) => {
                        let line = decode_console_line(&buf);
                        emit_line(&app_err, &id_err, &line, &sec_err);
                    }
                    Err(_) => break,
                }
            }
        }
    });
    struct RunningGuard(String);
    impl Drop for RunningGuard {
        fn drop(&mut self) {
            let mut map = RUNNING.lock();
            if map.contains_key(&self.0) {
                map.insert(self.0.clone(), 0);
            }
        }
    }
    let _running_guard = RunningGuard(id.to_string());
    let status = loop {
        if cancelled(id) {
            kill_pid(pid);
            let _ = child.kill();
            let _ = child.wait();
            h1.join().ok();
            h2.join().ok();
            return Err("已取消".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => {
                h1.join().ok();
                h2.join().ok();
                return Err(format!("等待命令失败: {e}"));
            }
        }
    };
    h1.join().ok();
    h2.join().ok();
    drop(_running_guard);
    if status.success() {
        Ok(())
    } else {
        Err(format!("命令退出码 {}", status.code().unwrap_or(-1)))
    }
}

fn kill_pid(pid: i32) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-pid, libc::SIGTERM);
    }
    #[cfg(windows)]
    {
        let _ = crate::win_process::sys_cmd("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .output();
    }
}

fn glob_match(path: &str, pat: &str) -> bool {
    fn rec(p: &[u8], g: &[u8]) -> bool {
        if g.is_empty() {
            return p.is_empty();
        }
        if g.starts_with(b"**") {
            let rest = if g.len() > 2 && g[2] == b'/' { &g[3..] } else { &g[2..] };
            if rec(p, rest) {
                return true;
            }
            for i in 0..=p.len() {
                if (i == 0 || p[i - 1] == b'/') && rec(&p[i..], rest) {
                    return true;
                }
            }
            return false;
        }
        if !g.is_empty() && g[0] == b'*' {
            let rest = &g[1..];
            let mut i = 0;
            loop {
                if rec(&p[i..], rest) {
                    return true;
                }
                if i >= p.len() || p[i] == b'/' {
                    return false;
                }
                i += 1;
            }
        }
        if p.is_empty() {
            return false;
        }
        if g[0] == p[0] {
            return rec(&p[1..], &g[1..]);
        }
        false
    }
    let path = path.trim_start_matches("./");
    let pat = pat.trim_start_matches("./");
    rec(path.as_bytes(), pat.as_bytes())
}

fn find_artifact(root: &Path, pattern: &str) -> Result<(PathBuf, bool), String> {
    let pattern = pattern.trim().trim_start_matches("./");
    if pattern.is_empty() {
        return Err("没有配置产物路径".into());
    }
    if pattern.contains("..") || Path::new(pattern).is_absolute() {
        return Err("产物路径不允许包含上级目录或绝对路径".into());
    }
    let root_canon = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let direct = root.join(pattern);
    if direct.exists() {
        let direct_canon = direct.canonicalize().unwrap_or_else(|_| direct.clone());
        if !direct_canon.starts_with(&root_canon) {
            return Err("产物路径超出工作目录范围".into());
        }
    }
    if direct.is_dir() {
        return Ok((direct, true));
    }
    if direct.is_file() && !pattern.contains('*') {
        return Ok((direct, false));
    }
    let mut best: Option<(PathBuf, std::time::SystemTime)> = None;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name == "node_modules" || name == ".git" {
                continue;
            }
            if path.is_dir() {
                if pattern.contains('*') {
                    stack.push(path);
                }
                continue;
            }
            let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            if glob_match(&rel, pattern) {
                let modified = entry.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                if best.as_ref().map(|(_, t)| modified > *t).unwrap_or(true) {
                    best = Some((path, modified));
                }
            }
        }
    }
    best.map(|(p, _)| (p, false))
        .ok_or_else(|| format!("没有找到产物: {pattern}"))
}

fn git_sync(app: &AppHandle, req: &CiRequest, dir: &Path, secrets: &[String]) -> Result<(), String> {
    let branch = if req.branch.trim().is_empty() {
        "main"
    } else {
        req.branch.trim()
    };
    let url = req.git_url.trim();
    if url.is_empty() {
        return Err("请填写 Git 地址".into());
    }
    let authed = with_auth(url, req.git_user.as_deref().unwrap_or("").trim(), req.git_token.as_deref().unwrap_or("").trim());
    fs::create_dir_all(dir.parent().unwrap_or(dir)).map_err(|e| format!("创建工作目录失败: {e}"))?;
    let git_dir = dir.join(".git");
    if git_dir.is_dir() {
        emit_line(app, &req.id, &format!("[Git] 更新 {url} ({branch})"), secrets);
        run_cmd(app, &req.id, "git", &["remote".into(), "set-url".into(), "origin".into(), authed.clone()], dir, secrets)?;
        run_cmd(
            app,
            &req.id,
            "git",
            &["fetch".into(), "--depth".into(), "1".into(), "origin".into(), branch.into()],
            dir,
            secrets,
        )?;
        run_cmd(app, &req.id, "git", &["reset".into(), "--hard".into(), "FETCH_HEAD".into()], dir, secrets)?;
        run_cmd(app, &req.id, "git", &["clean".into(), "-fd".into()], dir, secrets)?;
    } else {
        if dir.exists() {
            fs::remove_dir_all(dir).map_err(|e| format!("清理旧目录失败: {e}"))?;
        }
        emit_line(app, &req.id, &format!("[Git] 克隆 {url} ({branch})"), secrets);
        let parent = dir.parent().unwrap_or(dir);
        fs::create_dir_all(parent).ok();
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("repo");
        run_cmd(
            app,
            &req.id,
            "git",
            &[
                "clone".into(),
                "--depth".into(),
                "1".into(),
                "--branch".into(),
                branch.into(),
                authed,
                name.into(),
            ],
            parent,
            secrets,
        )?;
    }
    Ok(())
}

fn execute(app: AppHandle, req: CiRequest) {
    let id = req.id.clone();
    struct JobRunningGuard(String);
    impl Drop for JobRunningGuard {
        fn drop(&mut self) {
            RUNNING.lock().remove(&self.0);
        }
    }
    let _job_guard = JobRunningGuard(id.clone());
    let dir = workspace(&id);
    let token = req.git_token.clone().unwrap_or_default();
    let user = req.git_user.clone().unwrap_or_default();
    let mut secrets = Vec::new();
    if token.trim().len() >= 3 {
        let raw = token.trim().to_string();
        let encoded = pct(&raw);
        secrets.push(raw);
        if !secrets.contains(&encoded) {
            secrets.push(encoded);
        }
    }
    if user.trim().len() >= 3 && user.contains(':') {
        secrets.push(user.trim().to_string());
    }
    emit_line(&app, &id, "========== 开始构建 ==========", &secrets);
    emit_line(&app, &id, &format!("[Workspace] {}", dir.display()), &secrets);
    let result: Result<(PathBuf, bool, bool), String> = (|| {
        git_sync(&app, &req, &dir, &secrets)?;
        let cmd = req.build_cmd.trim();
        if cmd.is_empty() {
            emit_line(&app, &id, "[Build] 未配置构建命令，跳过", &secrets);
        } else {
            emit_line(&app, &id, "[Build] 执行构建命令", &secrets);
            #[cfg(windows)]
            {
                run_cmd(&app, &id, "cmd", &["/C".into(), cmd.to_string()], &dir, &secrets)?;
            }
            #[cfg(not(windows))]
            {
                run_cmd(&app, &id, "sh", &["-lc".into(), cmd.to_string()], &dir, &secrets)?;
            }
        }
        let pattern = req.artifact.trim();
        if pattern.is_empty() {
            emit_line(&app, &id, "[Artifact] 未配置产物，只构建不上传", &secrets);
            return Ok((dir.clone(), false, false));
        }
        emit_line(&app, &id, &format!("[Artifact] 查找 {pattern}"), &secrets);
        let (path, is_dir) = find_artifact(&dir, pattern)?;
        emit_line(&app, &id, &format!("[Artifact] {}", path.display()), &secrets);
        Ok((path, is_dir, true))
    })();
    match result {
        Ok((path, is_dir, has_artifact)) => {
            emit_line(&app, &id, "========== 构建成功 ==========", &secrets);
            if has_artifact {
                finish(&app, &id, true, &path, is_dir, "");
            } else {
                finish(&app, &id, true, &dir, true, "");
            }
        }
        Err(e) => {
            let e = redact(&e, &secrets);
            emit_line(&app, &id, &format!("[错误] {e}"), &secrets);
            emit_line(&app, &id, "========== 构建失败 ==========", &secrets);
            finish(&app, &id, false, Path::new(""), false, &e);
        }
    }
}

#[tauri::command]
pub fn ci_start(app: AppHandle, job: CiRequest) -> Result<(), String> {
    let id = job.id.trim().to_string();
    if id.is_empty() {
        return Err("缺少任务编号".into());
    }
    {
        let mut running = RUNNING.lock();
        if running.contains_key(&id) {
            return Err("这个任务正在构建".into());
        }
        // 原子占位，避免双击在线程启动前并发创建重复构建
        running.insert(id.clone(), 0);
    }
    let flag = Arc::new(AtomicBool::new(false));
    CANCEL.lock().insert(id.clone(), flag);
    std::thread::spawn(move || execute(app, job));
    Ok(())
}

#[tauri::command]
pub async fn ci_cancel(id: String) -> Result<(), String> {
    if let Some(flag) = CANCEL.lock().get(&id) {
        flag.store(true, Ordering::Relaxed);
    }
    let pid = RUNNING.lock().get(&id).copied();
    if let Some(pid) = pid {
        let _ = tokio::task::spawn_blocking(move || kill_pid(pid)).await;
    }
    Ok(())
}

#[tauri::command]
pub fn ci_active() -> Vec<String> {
    RUNNING.lock().keys().cloned().collect()
}

pub fn shutdown_on_exit() {
    for flag in CANCEL.lock().values() {
        flag.store(true, Ordering::Relaxed);
    }
    let pids: Vec<i32> = RUNNING.lock().drain().map(|(_, pid)| pid).collect();
    for pid in pids {
        kill_pid(pid);
    }
}
