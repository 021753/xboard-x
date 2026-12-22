use super::*;
use super::connection::*;
use super::worker::*;

pub(super) fn answer_unused(cmd: SshCmd) {
    match cmd {
        SshCmd::ListDir { reply, .. } => {
            let _ = reply.send(Err("当前连接没有文件管理".into()));
        }
        SshCmd::Exec { reply, .. } => {
            let _ = reply.send(Err("当前连接不支持远程命令执行".into()));
        }
        SshCmd::UploadBatch { reply, .. }
        | SshCmd::Download { reply, .. }
        | SshCmd::MkDir { reply, .. }
        | SshCmd::Rename { reply, .. }
        | SshCmd::Remove { reply, .. }
        | SshCmd::Chmod { reply, .. }
        | SshCmd::DownloadDir { reply, .. } => {
            let _ = reply.send(Err("当前连接没有文件管理".into()));
        }
        _ => {}
    }
}

pub(super) fn telnet_filter(input: &[u8], reply: &mut Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] != 255 {
            out.push(input[i]);
            i += 1;
            continue;
        }
        if i + 1 >= input.len() {
            break;
        }
        let cmd = input[i + 1];
        if cmd == 255 {
            out.push(255);
            i += 2;
            continue;
        }
        if cmd == 250 {
            i += 2;
            while i + 1 < input.len() && !(input[i] == 255 && input[i + 1] == 240) {
                i += 1;
            }
            i = (i + 2).min(input.len());
            continue;
        }
        if i + 2 < input.len() && matches!(cmd, 251 | 252 | 253 | 254) {
            let opt = input[i + 2];
            let resp = if cmd == 253 || cmd == 251 { 252 } else { 254 };
            reply.extend_from_slice(&[255, resp, opt]);
            i += 3;
            continue;
        }
        i += 2;
    }
    out
}

pub(super) fn byte_worker<R: Read, W: Write>(
    app: AppHandle,
    session_id: String,
    mut reader: R,
    mut writer: W,
    rx: Receiver<SshCmd>,
    use_telnet: bool,
) {
    let mut buf = [0u8; 8192];
    'outer: loop {
        loop {
            match rx.try_recv() {
                Ok(SshCmd::Write(bytes)) => {
                    if writer.write_all(&bytes).is_err() {
                        break 'outer;
                    }
                    let _ = writer.flush();
                }
                Ok(SshCmd::Close) => break 'outer,
                Ok(other) => answer_unused(other),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'outer,
            }
        }
        match reader.read(&mut buf) {
            Ok(0) => {
                emit_output(&app, &session_id, "\r\n连接已关闭\r\n".into());
                break;
            }
            Ok(n) => {
                if use_telnet {
                    let mut telnet_reply = Vec::new();
                    let text = telnet_filter(&buf[..n], &mut telnet_reply);
                    if !telnet_reply.is_empty() {
                        let _ = writer.write_all(&telnet_reply);
                        let _ = writer.flush();
                    }
                    if !text.is_empty() {
                        emit_output(&app, &session_id, String::from_utf8_lossy(&text).into_owned());
                    }
                } else if n > 0 {
                    emit_output(&app, &session_id, String::from_utf8_lossy(&buf[..n]).into_owned());
                }
            }
            Err(e) if is_timeout(&e) => thread::sleep(Duration::from_millis(12)),
            Err(e) => {
                emit_output(&app, &session_id, format!("\r\n读取失败: {e}\r\n"));
                break;
            }
        }
    }
    SESSIONS.lock().remove(&session_id);
}

#[derive(Debug, Deserialize)]
pub struct TermConnectReq {
    pub kind: String,
    pub host: String,
    pub port: u16,
    pub baud: Option<u32>,
}

#[tauri::command]
pub fn list_serial_ports() -> Result<Vec<String>, String> {
    let ports = serialport::available_ports().map_err(|e| format!("读取串口失败: {e}"))?;
    Ok(ports.into_iter().map(|p| p.port_name).collect())
}

#[tauri::command]
pub async fn term_connect(app: AppHandle, req: TermConnectReq) -> Result<FtpConnectResp, String> {
    run_blocking(move || {
        let session_id = Uuid::new_v4().to_string();
        let (tx, rx) = mpsc::channel();
        SESSIONS.lock().insert(
            session_id.clone(),
            SessionHandle {
                tx,
                stop: Arc::new(AtomicBool::new(false)),
                connect_req: None,
            },
        );
        let kind = req.kind.clone();
        let host_label = req.host.clone();
        let port_label = req.port;
        let worker_id = session_id.clone();
        let spawn_result = thread::Builder::new()
            .name(format!("term-{worker_id}"))
            .spawn(move || {
                struct TermSessionGuard(String);
                impl Drop for TermSessionGuard {
                    fn drop(&mut self) {
                        SESSIONS.lock().remove(&self.0);
                    }
                }
                let _session_guard = TermSessionGuard(worker_id.clone());
                let result = if kind == "serial" {
                    let baud = req.baud.unwrap_or(115200);
                    match serialport::new(req.host.trim(), baud)
                        .timeout(Duration::from_millis(30))
                        .open()
                    {
                        Ok(port) => {
                            let reader = match port.try_clone() {
                                Ok(r) => r,
                                Err(e) => {
                                    emit_output(&app, &worker_id, format!("\r\n打开串口失败: {e}\r\n"));
                                    return;
                                }
                            };
                            byte_worker(app, worker_id, reader, port, rx, false);
                        }
                        Err(e) => emit_output(&app, &worker_id, format!("\r\n打开串口失败: {e}\r\n")),
                    }
                    Ok::<(), String>(())
                } else {
                    let is_telnet = kind.eq_ignore_ascii_case("telnet");
                    match tcp_connect(&req.host, req.port, 8) {
                        Ok(stream) => {
                            stream.set_read_timeout(Some(Duration::from_millis(30))).ok();
                            stream.set_write_timeout(Some(Duration::from_secs(8))).ok();
                            let reader = match stream.try_clone() {
                                Ok(r) => r,
                                Err(e) => {
                                    emit_output(&app, &worker_id, format!("\r\n连接失败: {e}\r\n"));
                                    return;
                                }
                            };
                            byte_worker(app, worker_id, reader, stream, rx, is_telnet);
                        }
                        Err(e) => emit_output(&app, &worker_id, format!("\r\n{e}\r\n")),
                    }
                    Ok(())
                };
                let _ = result;
            });
        spawn_result.map_err(|e| {
            SESSIONS.lock().remove(&session_id);
            format!("启动会话失败: {e}")
        })?;
        let message = if req.kind == "serial" {
            format!("已打开串口 {}", host_label.trim())
        } else {
            format!("已连接到 {}:{}", host_label.trim(), port_label)
        };
        Ok(FtpConnectResp {
            session_id,
            cwd: String::new(),
            message,
        })
    })
    .await
}

#[derive(Debug, Deserialize)]
pub struct TunnelConnectReq {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
}

pub(super) fn write_all_nb<W: Write>(
    writer: &mut W,
    mut data: &[u8],
    stop: &std::sync::atomic::AtomicBool,
) -> bool {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !data.is_empty() {
        if stop.load(std::sync::atomic::Ordering::Relaxed) || Instant::now() >= deadline {
            return false;
        }
        match writer.write(data) {
            Ok(0) => return false,
            Ok(n) => data = &data[n..],
            Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::Interrupted => {
                thread::sleep(Duration::from_millis(2));
            }
            Err(_) => return false,
        }
    }
    true
}

pub(super) fn bridge_channel(
    session: &Session,
    mut channel: ssh2::Channel,
    mut tcp: TcpStream,
    stop: &std::sync::atomic::AtomicBool,
) {
    session.set_blocking(false);
    let _ = tcp.set_nonblocking(true);
    let _ = tcp.set_nodelay(true);
    let mut buf = [0u8; 16384];
    let mut idle_ms: u64 = 1;
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        let mut active = false;
        match tcp.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                active = true;
                if !write_all_nb(&mut channel, &buf[..n], stop) {
                    break;
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
        match channel.read(&mut buf) {
            Ok(0) => {
                if channel.eof() {
                    break;
                }
            }
            Ok(n) => {
                active = true;
                if !write_all_nb(&mut tcp, &buf[..n], stop) {
                    break;
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
        if active {
            idle_ms = 1;
        } else {
            thread::sleep(Duration::from_millis(idle_ms));
            idle_ms = (idle_ms * 2).min(15);
        }
    }
    session.set_blocking(true);
    let _ = channel.close();
    let _ = tcp.shutdown(std::net::Shutdown::Both);
}

#[tauri::command]
pub async fn tunnel_connect(req: TunnelConnectReq) -> Result<FtpConnectResp, String> {
    run_blocking(move || {
        let base_req = FtpConnectReq {
            host: req.host.clone(),
            port: req.port,
            username: req.username.clone(),
            password: req.password.clone(),
            ..Default::default()
        };
        // 预先验证 SSH 连通性与认证，失败时立即报错
        let _probe = open_session(&base_req)?;
        drop(_probe);

        let listener = TcpListener::bind(("127.0.0.1", req.local_port))
            .map_err(|e| format!("本地端口 {} 无法监听: {e}", req.local_port))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("设置监听失败: {e}"))?;
        let session_id = Uuid::new_v4().to_string();
        let (tx, rx) = mpsc::channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        SESSIONS.lock().insert(
            session_id.clone(),
            SessionHandle {
                tx,
                stop: stop.clone(),
                connect_req: None,
            },
        );
        let worker_id = session_id.clone();
        let remote_host = req.remote_host.clone();
        let remote_port = req.remote_port;
        if let Err(e) = thread::Builder::new()
            .name(format!("tunnel-{worker_id}"))
            .spawn(move || {
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    match rx.try_recv() {
                        Ok(SshCmd::Close) | Err(TryRecvError::Disconnected) => {
                            stop.store(true, std::sync::atomic::Ordering::Relaxed);
                            break;
                        }
                        Ok(other) => answer_unused(other),
                        Err(TryRecvError::Empty) => {}
                    }
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let conn_req = base_req.clone();
                            let r_host = remote_host.clone();
                            let r_port = remote_port;
                            let conn_stop = stop.clone();
                            thread::spawn(move || {
                                let Ok(session) = open_session(&conn_req) else {
                                    let _ = stream.shutdown(std::net::Shutdown::Both);
                                    return;
                                };
                                match session.channel_direct_tcpip(&r_host, r_port, None) {
                                    Ok(channel) => {
                                        bridge_channel(&session, channel, stream, &conn_stop);
                                    }
                                    Err(e) => {
                                        let _ = stream.shutdown(std::net::Shutdown::Both);
                                        eprintln!("打开隧道通道失败: {e}");
                                    }
                                }
                            });
                        }
                        Err(e) if is_timeout(&e) => thread::sleep(Duration::from_millis(30)),
                        Err(_) => thread::sleep(Duration::from_millis(50)),
                    }
                }
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
                SESSIONS.lock().remove(&worker_id);
            })
        {
            SESSIONS.lock().remove(&session_id);
            return Err(format!("启动隧道失败: {e}"));
        }
        Ok(FtpConnectResp {
            session_id,
            cwd: format!("127.0.0.1:{}", req.local_port),
            message: format!(
                "隧道已建立 127.0.0.1:{} → {}:{}",
                req.local_port, req.remote_host, req.remote_port
            ),
        })
    })
    .await
}

#[derive(Debug, Deserialize)]
pub struct RdpOpenReq {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
}

#[tauri::command]
pub async fn rdp_open(req: RdpOpenReq) -> Result<String, String> {
    run_blocking(move || {
        if !cfg!(windows) {
            return Err("远程桌面目前只支持在 Windows 上打开".into());
        }
        let host = req.host.trim().to_string();
        if host.is_empty() {
            return Err("请填写主机".into());
        }
        let stored_cred = !req.username.trim().is_empty() && !req.password.is_empty();
        if stored_cred {
            let _ = sys_cmd("cmdkey")
                .args([
                    format!("/generic:TERMSRV/{host}"),
                    format!("/user:{}", req.username.trim()),
                    format!("/pass:{}", req.password),
                ])
                .status();
        }
        sys_cmd("mstsc")
            .arg(format!("/v:{host}:{}", req.port))
            .spawn()
            .map_err(|e| format!("打开远程桌面失败: {e}"))?;
        if stored_cred {
            let cleanup_host = host.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(15));
                let _ = sys_cmd("cmdkey")
                    .arg(format!("/delete:TERMSRV/{cleanup_host}"))
                    .status();
            });
        }
        Ok(format!("已打开远程桌面 {host}:{}", req.port))
    })
    .await
}

pub fn shutdown_on_exit() {
    let handles: Vec<SessionHandle> = SESSIONS.lock().drain().map(|(_, h)| h).collect();
    for handle in handles {
        handle.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        drop(handle.tx);
    }
}

