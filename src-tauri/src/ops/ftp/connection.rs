use super::*;
use super::terminal::bridge_channel;

pub(super) fn tcp_connect(host: &str, port: u16, timeout_secs: u64) -> Result<TcpStream, String> {
    let addr = format!("{}:{}", host.trim(), port);
    let timeout = Duration::from_secs(timeout_secs);
    let mut last_err = "无法解析主机地址".to_string();
    let sockets = addr
        .to_socket_addrs()
        .map_err(|e| format!("解析地址失败: {e}"))?;
    for socket in sockets {
        match TcpStream::connect_timeout(&socket, timeout) {
            Ok(stream) => return Ok(stream),
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(format!("连接服务器失败: {last_err}"))
}

pub(super) fn proxy_http_connect(mut stream: TcpStream, host: &str, port: u16) -> Result<TcpStream, String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let req = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("HTTP 代理请求失败: {e}"))?;
    let mut buf = [0u8; 1024];
    let n = stream
        .read(&mut buf)
        .map_err(|e| format!("HTTP 代理响应失败: {e}"))?;
    let text = String::from_utf8_lossy(&buf[..n]);
    if !text.contains(" 200 ") && !text.starts_with("HTTP/1.1 200") && !text.starts_with("HTTP/1.0 200") {
        return Err(format!("HTTP 代理拒绝: {}", text.lines().next().unwrap_or("未知错误")));
    }
    let _ = stream.set_read_timeout(None);
    let _ = stream.set_write_timeout(None);
    Ok(stream)
}

pub(super) fn proxy_socks5_connect(
    mut stream: TcpStream,
    host: &str,
    port: u16,
    username: &str,
    password: &str,
) -> Result<TcpStream, String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let authed = !username.is_empty();
    let hello = if authed {
        [5u8, 1, 2]
    } else {
        [5u8, 1, 0]
    };
    stream
        .write_all(&hello)
        .map_err(|e| format!("SOCKS5 握手失败: {e}"))?;
    let mut buf = [0u8; 2];
    stream
        .read_exact(&mut buf)
        .map_err(|e| format!("SOCKS5 握手失败: {e}"))?;
    if buf[0] != 5 {
        return Err("SOCKS5 代理协议错误".into());
    }
    if buf[1] == 2 {
        let user = username.as_bytes();
        let pass = password.as_bytes();
        if user.len() > 255 || pass.len() > 255 {
            return Err("SOCKS5 账号或密码长度不能超过 255 字节".into());
        }
        let mut auth = vec![1, user.len() as u8];
        auth.extend_from_slice(user);
        auth.push(pass.len() as u8);
        auth.extend_from_slice(pass);
        stream
            .write_all(&auth)
            .map_err(|e| format!("SOCKS5 认证失败: {e}"))?;
        let mut ok = [0u8; 2];
        stream
            .read_exact(&mut ok)
            .map_err(|e| format!("SOCKS5 认证失败: {e}"))?;
        if ok[1] != 0 {
            return Err("SOCKS5 账号密码错误".into());
        }
    } else if buf[1] != 0 {
        return Err("SOCKS5 代理需要不支持的认证".into());
    }
    let host_bytes = host.as_bytes();
    if host_bytes.len() > 255 {
        return Err("SOCKS5 目标主机名过长（不能超过 255 字节）".into());
    }
    let mut req = vec![5, 1, 0, 3, host_bytes.len() as u8];
    req.extend_from_slice(host_bytes);
    req.extend_from_slice(&port.to_be_bytes());
    stream
        .write_all(&req)
        .map_err(|e| format!("SOCKS5 连接失败: {e}"))?;
    let mut reply = [0u8; 4];
    stream
        .read_exact(&mut reply)
        .map_err(|e| format!("SOCKS5 连接失败: {e}"))?;
    if reply[1] != 0 {
        return Err("SOCKS5 目标连接失败".into());
    }
    let skip = match reply[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut n = [0u8; 1];
            stream.read_exact(&mut n).map_err(|e| e.to_string())?;
            n[0] as usize + 2
        }
        _ => 0,
    };
    if skip > 0 {
        let mut rest = vec![0u8; skip];
        stream.read_exact(&mut rest).map_err(|e| e.to_string())?;
    }
    let _ = stream.set_read_timeout(None);
    let _ = stream.set_write_timeout(None);
    Ok(stream)
}

pub(super) fn tcp_connect_req(req: &FtpConnectReq) -> Result<TcpStream, String> {
    let timeout = req.timeout_secs.unwrap_or(8).max(1);
    let mode = req.proxy_mode.as_deref().unwrap_or("off");
    if mode == "http" || mode == "socks5" {
        let phost = req.proxy_host.as_deref().unwrap_or("127.0.0.1");
        let pport = req.proxy_port.unwrap_or(7890);
        let stream = tcp_connect(phost, pport, timeout)?;
        let user = req.proxy_username.as_deref().unwrap_or("");
        let pass = req.proxy_password.as_deref().unwrap_or("");
        if mode == "http" {
            return proxy_http_connect(stream, &req.host, req.port);
        }
        return proxy_socks5_connect(stream, &req.host, req.port, user, pass);
    }
    tcp_connect(&req.host, req.port, timeout)
}

pub(super) fn authenticate(session: &Session, req: &FtpConnectReq) -> Result<(), String> {
    let user = req.username.trim();
    let mode = req.auth_mode.as_deref().unwrap_or("password");
    match mode {
        "none" => {
            let _ = session.userauth_password(user, "");
        }
        "agent" => {
            session
                .userauth_agent(user)
                .map_err(|e| format!("SSH Agent 认证失败: {e}"))?;
        }
        "key" => {
            let path = req
                .private_key_path
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "请选择私钥文件".to_string())?;
            let pass = req.private_key_pass.as_deref().filter(|s| !s.is_empty());
            session
                .userauth_pubkey_file(user, None, Path::new(path), pass)
                .map_err(|e| format!("私钥认证失败: {e}"))?;
        }
        _ => {
            session
                .userauth_password(user, &req.password)
                .map_err(|e| format!("认证失败: {e}"))?;
        }
    }
    if !session.authenticated() {
        return Err("SSH 认证失败，请检查认证方式、用户名或密钥".into());
    }
    Ok(())
}

pub(super) fn spawn_local_tunnels(req: &FtpConnectReq, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    let Some(tunnels) = req.tunnels.clone() else { return };
    for spec in tunnels {
        if spec.bind_port == 0 {
            continue;
        }
        if spec.kind == "remote" || spec.kind == "socks5-remote" {
            continue;
        }
        let req = req.clone();
        let stop = stop.clone();
        thread::Builder::new()
            .name(format!("fwd-{}", spec.bind_port))
            .spawn(move || {
                let bind_host = if spec.bind_host.trim().is_empty() {
                    "127.0.0.1".into()
                } else {
                    spec.bind_host.clone()
                };
                let Ok(listener) = TcpListener::bind((bind_host.as_str(), spec.bind_port)) else {
                    return;
                };
                let _ = listener.set_nonblocking(true);
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((tcp, _)) => {
                            let conn_req = req.clone();
                            let dest_host = spec.dest_host.clone();
                            let dest_port = spec.dest_port;
                            let conn_stop = stop.clone();
                            thread::spawn(move || {
                                let Ok(session) = open_session(&conn_req) else {
                                    let _ = tcp.shutdown(std::net::Shutdown::Both);
                                    return;
                                };
                                match session.channel_direct_tcpip(&dest_host, dest_port, None) {
                                    Ok(channel) => {
                                        bridge_channel(&session, channel, tcp, &conn_stop);
                                    }
                                    Err(_) => {
                                        let _ = tcp.shutdown(std::net::Shutdown::Both);
                                    }
                                }
                            });
                        }
                        Err(e) if e.kind() == ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(40));
                        }
                        Err(_) => {
                            thread::sleep(Duration::from_millis(50));
                        }
                    }
                }
            })
            .ok();
    }
}

pub(super) fn verify_host_key(session: &Session, host: &str, port: u16) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let Some((key_bytes, _key_type)) = session.host_key() else {
        return Err("无法获取远程服务器 SSH 主机密钥".into());
    };
    let mut hasher = Sha256::new();
    hasher.update(key_bytes);
    let fp: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let entry_key = format!("{}:{}", host.trim().to_ascii_lowercase(), port);
    let path = crate::settings::app_data_dir().join("known_hosts.json");
    let mut map: HashMap<String, String> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if let Some(expected) = map.get(&entry_key) {
        if expected != &fp {
            return Err(format!(
                "SSH 主机密钥指纹发生变更（可能存在中间人攻击）！目标 {entry_key} 预期 {}，实际 {}。若确认服务器已重装，请先从 known_hosts.json 中移除该主机记录。",
                &expected[..expected.len().min(16)],
                &fp[..fp.len().min(16)]
            ));
        }
        return Ok(());
    }
    map.insert(entry_key, fp);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&map) {
        let _ = std::fs::write(&path, json);
    }
    Ok(())
}

pub(super) fn open_session(req: &FtpConnectReq) -> Result<Session, String> {
    let tcp = tcp_connect_req(req)?;
    let _ = tcp.set_nodelay(true);
    let mut session = Session::new().map_err(|e| format!("创建 SSH 会话失败: {e}"))?;
    let timeout_ms = (req.timeout_secs.unwrap_or(10).clamp(3, 60) as u32) * 1000;
    session.set_timeout(timeout_ms);
    session.set_tcp_stream(tcp);
    session
        .handshake()
        .map_err(|e| format!("SSH 握手失败: {e}"))?;
    verify_host_key(&session, &req.host, req.port)?;
    authenticate(&session, req)?;
    session.set_timeout(0);
    let keep = req.keepalive_secs.unwrap_or(15);
    if keep > 0 {
        session.set_keepalive(true, keep);
    }
    Ok(session)
}

