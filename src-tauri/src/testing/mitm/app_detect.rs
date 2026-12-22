use crate::win_process::sys_cmd;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct ClientApp {
    pub name: String,
    pub icon: String,
}

struct CacheEntry {
    at: Instant,
    app: ClientApp,
}

static PORT_CACHE: LazyLock<Mutex<HashMap<u16, CacheEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static ICON_CACHE: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static SENT_ICONS: LazyLock<Mutex<std::collections::HashSet<String>>> =
    LazyLock::new(|| Mutex::new(std::collections::HashSet::new()));

pub fn reset_icon_session() {
    SENT_ICONS.lock().clear();
}

pub fn lookup(addr: SocketAddr) -> ClientApp {
    let port = addr.port();
    if let Some(hit) = PORT_CACHE.lock().get(&port) {
        if hit.at.elapsed() < Duration::from_secs(8) {
            return maybe_strip_icon(hit.app.clone());
        }
    }
    let app = resolve(addr).unwrap_or_default();
    let mut cache = PORT_CACHE.lock();
    if cache.len() > 256 {
        cache.retain(|_, v| v.at.elapsed() < Duration::from_secs(12));
    }
    cache.insert(
        port,
        CacheEntry {
            at: Instant::now(),
            app: app.clone(),
        },
    );
    drop(cache);
    maybe_strip_icon(app)
}

fn maybe_strip_icon(mut app: ClientApp) -> ClientApp {
    if app.name.is_empty() || app.icon.is_empty() {
        return app;
    }
    let mut sent = SENT_ICONS.lock();
    if !sent.insert(app.name.clone()) {
        app.icon.clear();
    }
    app
}

fn resolve(addr: SocketAddr) -> Option<ClientApp> {
    let pid = pid_for_addr(addr)?;
    let path = exe_path(pid).unwrap_or_default();
    let bundle = app_bundle(&path);
    let name = display_name(bundle.as_deref(), &path, pid);
    if name.is_empty() {
        return None;
    }
    let icon = bundle
        .as_ref()
        .and_then(|b| icon_for_bundle(b))
        .unwrap_or_default();
    Some(ClientApp { name, icon })
}

fn pid_for_addr(addr: SocketAddr) -> Option<u32> {
    #[cfg(target_os = "macos")]
    {
        let spec = format!("-iTCP@{}:{}", addr.ip(), addr.port());
        let out = sys_cmd("lsof")
            .args(["-nP", &spec])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .skip(1)
            .filter_map(|line| {
                let cols: Vec<&str> = line.split_whitespace().collect();
                cols.get(1)?.parse().ok()
            })
            .next()
    }
    #[cfg(target_os = "windows")]
    {
        static WIN_TCP_SNAP: LazyLock<Mutex<(Instant, HashMap<u16, u32>)>> =
            LazyLock::new(|| Mutex::new((Instant::now() - Duration::from_secs(60), HashMap::new())));

        let target_port = addr.port();
        {
            let snap = WIN_TCP_SNAP.lock();
            if snap.0.elapsed() < Duration::from_millis(1200) {
                if let Some(&pid) = snap.1.get(&target_port) {
                    return Some(pid);
                }
            }
        }
        let self_pid = std::process::id();
        let out = sys_cmd("netstat").args(["-ano", "-p", "TCP"]).output().ok()?;
        let mut map = HashMap::new();
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 5 || !cols[0].eq_ignore_ascii_case("TCP") {
                continue;
            }
            if !cols[3].eq_ignore_ascii_case("ESTABLISHED") {
                continue;
            }
            let Some(local_port) = cols[1].rsplit(':').next().and_then(|s| s.parse::<u16>().ok()) else {
                continue;
            };
            let Some(pid) = cols[4].parse::<u32>().ok() else {
                continue;
            };
            if pid > 4 && pid != self_pid {
                map.entry(local_port).or_insert(pid);
            }
        }
        let found = map.get(&target_port).copied();
        *WIN_TCP_SNAP.lock() = (Instant::now(), map);
        found
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = addr;
        None
    }
}

fn exe_path(pid: u32) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0i8; 4096];
        let n = unsafe { libc::proc_pidpath(pid as i32, buf.as_mut_ptr() as *mut _, buf.len() as u32) };
        if n <= 0 {
            return None;
        }
        let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, n as usize) };
        Some(String::from_utf8_lossy(bytes).into_owned())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStringExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
            fn CloseHandle(h: *mut core::ffi::c_void) -> i32;
            fn QueryFullProcessImageNameW(
                h: *mut core::ffi::c_void,
                flags: u32,
                buf: *mut u16,
                size: *mut u32,
            ) -> i32;
        }
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(handle);
            if ok == 0 || size == 0 {
                return None;
            }
            let path = std::ffi::OsString::from_wide(&buf[..size as usize]);
            let s = path.to_string_lossy().into_owned();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = pid;
        None
    }
}

fn app_bundle(exe: &str) -> Option<PathBuf> {
    if exe.is_empty() {
        return None;
    }
    let path = Path::new(exe);
    let mut fallback = None;
    for anc in path.ancestors() {
        if anc.extension().and_then(|e| e.to_str()) != Some("app") {
            continue;
        }
        let stem = anc.file_stem()?.to_string_lossy();
        let lower = stem.to_ascii_lowercase();
        if lower.contains("helper") || lower.contains("plugin") || anc.to_string_lossy().contains("/Helpers/")
        {
            continue;
        }
        fallback = Some(anc.to_path_buf());
    }
    fallback.or_else(|| {
        path.ancestors()
            .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
            .map(|p| p.to_path_buf())
    })
}

fn display_name(bundle: Option<&Path>, exe: &str, pid: u32) -> String {
    if let Some(bundle) = bundle {
        if let Some(n) = defaults_read(bundle, "CFBundleDisplayName").or_else(|| defaults_read(bundle, "CFBundleName"))
        {
            return pretty_name(&n);
        }
        if let Some(stem) = bundle.file_stem() {
            return pretty_name(&stem.to_string_lossy());
        }
    }
    if !exe.is_empty() {
        if let Some(name) = Path::new(exe).file_stem() {
            return pretty_name(&name.to_string_lossy());
        }
    }
    let _ = pid;
    String::new()
}

fn pretty_name(raw: &str) -> String {
    let s = raw.trim().trim_matches('"');
    if s.is_empty() {
        return String::new();
    }
    if s.contains("Chrome") {
        return "Chrome".into();
    }
    if s.contains("Microsoft Edge") || s.eq_ignore_ascii_case("msedge") {
        return "Edge".into();
    }
    if s.contains("Firefox") {
        return "Firefox".into();
    }
    if s.contains("Safari") && !s.contains("WebKit") {
        return "Safari".into();
    }
    if s.contains("WeChat") || s.contains("微信") {
        return "微信".into();
    }
    if s.contains("Quark") || s.contains("夸克") {
        return "夸克".into();
    }
    if s.contains("Cursor") {
        return "Cursor".into();
    }
    s.to_string()
}

#[cfg(target_os = "macos")]
fn defaults_read(bundle: &Path, key: &str) -> Option<String> {
    let info = bundle.join("Contents/Info");
    let out = sys_cmd("defaults")
        .args(["read", info.to_str()?, key])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().trim_matches('"').to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(not(target_os = "macos"))]
fn defaults_read(_bundle: &Path, _key: &str) -> Option<String> {
    None
}

fn icon_for_bundle(bundle: &Path) -> Option<String> {
    let key = bundle.to_string_lossy().into_owned();
    if let Some(hit) = ICON_CACHE.lock().get(&key) {
        return Some(hit.clone());
    }
    let png = convert_icon(bundle)?;
    let url = format!("data:image/png;base64,{}", png);
    ICON_CACHE.lock().insert(key, url.clone());
    Some(url)
}

fn convert_icon(bundle: &Path) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let icns = find_icns(bundle)?;
        let out = std::env::temp_dir().join(format!(
            "xboard-icon-{}.png",
            bundle.file_stem()?.to_string_lossy().replace(' ', "_")
        ));
        let status = sys_cmd("sips")
            .args(["-s", "format", "png", "-Z", "64"])
            .arg(&icns)
            .args(["--out"])
            .arg(&out)
            .status()
            .ok()?;
        if !status.success() {
            return None;
        }
        let bytes = std::fs::read(&out).ok()?;
        let _ = std::fs::remove_file(&out);
        Some(b64(&bytes))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = bundle;
        None
    }
}

#[cfg(target_os = "macos")]
fn find_icns(bundle: &Path) -> Option<PathBuf> {
    let resources = bundle.join("Contents/Resources");
    if let Some(name) = defaults_read(bundle, "CFBundleIconFile") {
        let mut file = name;
        if !file.ends_with(".icns") && !file.ends_with(".png") {
            file.push_str(".icns");
        }
        let p = resources.join(&file);
        if p.exists() {
            return Some(p);
        }
    }
    for cand in ["AppIcon.icns", "app.icns", "icon.icns", "electron.icns"] {
        let p = resources.join(cand);
        if p.exists() {
            return Some(p);
        }
    }
    std::fs::read_dir(&resources)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("icns"))
}

#[allow(dead_code)]
fn b64(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let a = chunk[0] as u32;
        let b = chunk.get(1).copied().unwrap_or(0) as u32;
        let c = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (a << 16) | (b << 8) | c;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(T[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(T[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}
