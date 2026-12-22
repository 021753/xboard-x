use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ssh2::Session;
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::thread;
use std::time::Duration;

fn default_ssh_port() -> u16 {
    22
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct DbSshTunnel {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub host: String,
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    #[serde(default)]
    pub username: String,
    /// "password" | "key"
    #[serde(default)]
    pub auth_mode: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub private_key_path: String,
    #[serde(default)]
    pub private_key_pass: String,
}

struct TunnelEntry {
    local_port: u16,
    alive: Arc<AtomicBool>,
}

static TUNNELS: LazyLock<Mutex<HashMap<String, TunnelEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn short_hash(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    h.finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn fingerprint(tunnel: Option<&DbSshTunnel>) -> String {
    let Some(t) = tunnel.filter(|t| t.enabled) else {
        return String::new();
    };
    let port = if t.port == 0 { 22 } else { t.port };
    format!(
        "ssh:{}:{}:{}:{}:{}:{}:{}",
        t.host.trim(),
        port,
        t.username.trim(),
        t.auth_mode.trim().to_ascii_lowercase(),
        short_hash(&t.password),
        t.private_key_path.trim(),
        short_hash(&t.private_key_pass),
    )
}

fn expand_tilde(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed
        .strip_prefix("~/")
        .or_else(|| trimmed.strip_prefix("~\\"))
    {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(trimmed)
}

fn open_ssh_session(t: &DbSshTunnel) -> Result<Session, String> {
    let host = t.host.trim();
    if host.is_empty() {
        return Err("请填写 SSH 隧道主机地址".into());
    }
    let user = t.username.trim();
    if user.is_empty() {
        return Err("请填写 SSH 隧道用户名".into());
    }
    let port = if t.port == 0 { 22 } else { t.port };
    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|e| format!("无法解析 SSH 主机 {host}:{port}: {e}"))?
        .next()
        .ok_or_else(|| format!("无法解析 SSH 主机 {host}:{port}"))?;

    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(8))
        .map_err(|e| format!("连接 SSH 服务器 {host}:{port} 失败: {e}"))?;
    let _ = tcp.set_nodelay(true);

    let mut sess = Session::new().map_err(|e| format!("初始化 SSH 会话失败: {e}"))?;
    sess.set_tcp_stream(tcp);
    sess.set_timeout(15_000);
    sess.handshake().map_err(|e| format!("SSH 握手失败: {e}"))?;

    let mode = t.auth_mode.trim().to_ascii_lowercase();
    if mode == "key" || mode == "pubkey" || mode == "publickey" {
        let key_path = expand_tilde(&t.private_key_path);
        if key_path.as_os_str().is_empty() || !key_path.exists() {
            return Err("SSH 私钥文件不存在，请检查路径".into());
        }
        let pass = if t.private_key_pass.is_empty() {
            None
        } else {
            Some(t.private_key_pass.as_str())
        };
        sess.userauth_pubkey_file(user, None, &key_path, pass)
            .map_err(|e| format!("SSH 私钥认证失败: {e}"))?;
    } else {
        sess.userauth_password(user, &t.password)
            .map_err(|e| format!("SSH 密码认证失败: {e}"))?;
    }

    if !sess.authenticated() {
        return Err("SSH 隧道认证未通过".into());
    }
    sess.set_timeout(0);
    Ok(sess)
}

fn http_connect(t: &DbSshTunnel, host: &str, port: u16) -> Result<TcpStream, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    if host.is_empty()
        || host
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "/?#@".contains(c))
    {
        return Err("无效的数据库主机".into());
    }
    let addr = (t.host.trim(), t.port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("无法解析 HTTP 代理")?;
    let timeout = Duration::from_secs(8);
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| format!("HTTP 代理连接失败：{e}"))?;
    let connect = || -> std::io::Result<()> {
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        let target = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]:{port}")
        } else {
            format!("{host}:{port}")
        };
        let mut socket = &stream;
        write!(socket, "CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n")?;
        if !t.username.is_empty() {
            let auth = STANDARD.encode(format!("{}:{}", t.username, t.password));
            write!(socket, "Proxy-Authorization: Basic {auth}\r\n")?;
        }
        socket.write_all(b"\r\n")?;
        // Do not consume any bytes of the MySQL greeting.
        let mut header = Vec::new();
        let start = std::time::Instant::now();
        while !header.ends_with(b"\r\n\r\n") {
            if header.len() >= 16384 || start.elapsed() > timeout {
                return Err(std::io::Error::other("代理响应超时或过长"));
            }
            let mut b = [0];
            socket.read_exact(&mut b)?;
            header.push(b[0]);
        }
        let response = String::from_utf8_lossy(&header);
        let mut status = response
            .lines()
            .next()
            .unwrap_or_default()
            .split_whitespace();
        let version = status.next();
        let code = status
            .next()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(0);
        if !matches!(version, Some("HTTP/1.0" | "HTTP/1.1")) || !(200..300).contains(&code) {
            return Err(std::io::Error::other(format!(
                "CONNECT 失败（{code}），请检查代理认证和目标端口权限"
            )));
        }
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(None)
    };
    connect().map_err(|e| format!("HTTP 代理：{e}"))?;
    Ok(stream)
}

fn forward_connection(
    mut local: TcpStream,
    tunnel: DbSshTunnel,
    target_host: String,
    target_port: u16,
) {
    let _ = local.set_nodelay(true);
    if tunnel.auth_mode == "http-connect" {
        let Ok(mut remote) = http_connect(&tunnel, &target_host, target_port) else {
            return;
        };
        let (Ok(mut reader), Ok(mut writer)) = (local.try_clone(), remote.try_clone()) else {
            return;
        };
        thread::spawn(move || {
            let _ = std::io::copy(&mut reader, &mut writer);
            let _ = writer.shutdown(std::net::Shutdown::Both);
        });
        let _ = std::io::copy(&mut remote, &mut local);
        let _ = local.shutdown(std::net::Shutdown::Both);
        return;
    }
    let sess = match open_ssh_session(&tunnel) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut channel = match sess.channel_direct_tcpip(&target_host, target_port, None) {
        Ok(c) => c,
        Err(_) => return,
    };
    let _ = local.set_nonblocking(true);
    sess.set_blocking(false);

    let mut buf_l = [0u8; 16 * 1024];
    let mut buf_r = [0u8; 16 * 1024];
    let mut local_eof = false;
    let mut remote_eof = false;

    loop {
        let mut active = false;

        if !local_eof {
            match local.read(&mut buf_l) {
                Ok(0) => {
                    local_eof = true;
                    let _ = channel.send_eof();
                }
                Ok(n) => {
                    active = true;
                    if write_all_nonblocking(&mut channel, &buf_l[..n]).is_err() {
                        break;
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(_) => break,
            }
        }

        if !remote_eof {
            match channel.read(&mut buf_r) {
                Ok(0) => {
                    if channel.eof() {
                        remote_eof = true;
                        let _ = local.shutdown(std::net::Shutdown::Write);
                    }
                }
                Ok(n) => {
                    active = true;
                    if write_all_nonblocking(&mut local, &buf_r[..n]).is_err() {
                        break;
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(_) => break,
            }
        }

        if local_eof && remote_eof {
            break;
        }
        if !active {
            thread::sleep(Duration::from_millis(4));
        }
    }
    let _ = channel.close();
}

fn write_all_nonblocking<W: Write>(writer: &mut W, mut data: &[u8]) -> Result<(), ()> {
    let mut spins = 0u32;
    while !data.is_empty() {
        match writer.write(data) {
            Ok(0) => return Err(()),
            Ok(n) => {
                data = &data[n..];
                spins = 0;
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::Interrupted => {
                spins += 1;
                if spins > 5000 {
                    return Err(());
                }
                thread::sleep(Duration::from_millis(2));
            }
            Err(_) => return Err(()),
        }
    }
    Ok(())
}

/// 若启用了 SSH 隧道，建立（或复用）本机 TCP 转发端口，返回 `("127.0.0.1", local_port)`；
/// 未启用时直接原样返回 `(target_host, target_port)`。
pub fn resolve_target(
    target_host: &str,
    target_port: u16,
    tunnel: Option<&DbSshTunnel>,
) -> Result<(String, u16), String> {
    let Some(t) = tunnel.filter(|t| t.enabled) else {
        return Ok((target_host.to_string(), target_port));
    };
    let remote_host = if target_host.trim().is_empty() {
        "127.0.0.1".to_string()
    } else {
        target_host.trim().to_string()
    };
    let key = format!("{}->{}:{}", fingerprint(Some(t)), remote_host, target_port);

    {
        let map = TUNNELS.lock();
        if let Some(entry) = map.get(&key) {
            if entry.alive.load(Ordering::Relaxed) {
                return Ok(("127.0.0.1".to_string(), entry.local_port));
            }
        }
    }

    // 首次建立前同步验证 SSH 认证和目标端口可达性，确保错误信息能立即返回前端
    if t.auth_mode == "http-connect" {
        http_connect(t, &remote_host, target_port)?;
    } else {
        let probe_sess = open_ssh_session(t)?;
        {
            let mut probe_ch = probe_sess
                .channel_direct_tcpip(&remote_host, target_port, None)
                .map_err(|e| format!("SSH 隧道转发至 {remote_host}:{target_port} 失败: {e}"))?;
            let _ = probe_ch.close();
        }
        drop(probe_sess);
    }

    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| format!("绑定本地 SSH 隧道端口失败: {e}"))?;
    let local_port = listener
        .local_addr()
        .map_err(|e| format!("获取本地隧道端口失败: {e}"))?
        .port();

    let _ = listener.set_nonblocking(true);
    let alive = Arc::new(AtomicBool::new(true));
    let alive_bg = alive.clone();
    let tunnel_bg = t.clone();
    let target_host_bg = remote_host.clone();

    thread::spawn(move || {
        while alive_bg.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let t_clone = tunnel_bg.clone();
                    let h_clone = target_host_bg.clone();
                    thread::spawn(move || {
                        forward_connection(stream, t_clone, h_clone, target_port);
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(50));
                }
            }
        }
        alive_bg.store(false, Ordering::Relaxed);
    });

    let mut map = TUNNELS.lock();
    if let Some(existing) = map.get(&key) {
        if existing.alive.load(Ordering::Relaxed) {
            alive.store(false, Ordering::Relaxed);
            return Ok(("127.0.0.1".to_string(), existing.local_port));
        }
    }
    map.insert(key, TunnelEntry { local_port, alive });
    Ok(("127.0.0.1".to_string(), local_port))
}

pub fn shutdown_on_exit() {
    let entries: Vec<TunnelEntry> = TUNNELS.lock().drain().map(|(_, e)| e).collect();
    for entry in entries {
        entry.alive.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod mysql_transport_tests {
    use super::*;

    #[test]
    fn http_proxy_keeps_greeting_and_rejects_failed_auth() {
        for code in [200, 407] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let proxy = DbSshTunnel {
                enabled: true,
                host: "127.0.0.1".into(),
                port: listener.local_addr().unwrap().port(),
                username: "user".into(),
                password: "pass".into(),
                auth_mode: "http-connect".into(),
                ..Default::default()
            };
            let server = thread::spawn(move || {
                let (mut sock, _) = listener.accept().unwrap();
                let mut data = Vec::new();
                while !data.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    sock.read_exact(&mut byte).unwrap();
                    data.push(byte[0]);
                }
                let request = String::from_utf8(data).unwrap();
                assert!(request.starts_with("CONNECT db.test:3306 HTTP/1.1\r\n"));
                assert!(request.contains("Proxy-Authorization: Basic dXNlcjpwYXNz\r\n"));
                write!(sock, "HTTP/1.1 {code} Test\r\n\r\nhello").unwrap();
            });
            let result = http_connect(&proxy, "db.test", 3306);
            server.join().unwrap();
            if code == 407 {
                assert!(result.unwrap_err().contains("407"));
            } else {
                let mut greeting = [0; 5];
                result.unwrap().read_exact(&mut greeting).unwrap();
                assert_eq!(&greeting, b"hello");
            }
        }
    }
}
