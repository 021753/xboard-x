use super::*;
use super::installer::{current_auth, current_auth_for};
use super::lifecycle::*;
use super::paths::*;
use super::registry::*;

pub(super) fn to_slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

pub(super) fn default_config_content_for(
    soft_id: &str,
    version: Option<&str>,
    bin_path: Option<&Path>,
    port_override: Option<u16>,
) -> String {
    let rt = runtime_dir_for(soft_id, version);
    let mut text = match soft_id {
        "nginx" => {
            let logs = to_slash(&rt.join("logs"));
            let html = to_slash(&rt.join("html"));
            format!(
                r#"worker_processes  1;
error_log  "{logs}/error.log" info;
pid        "{logs}/nginx.pid";

events {{
    worker_connections  1024;
}}

http {{
    include       mime.types;
    default_type  application/octet-stream;
    access_log    "{logs}/access.log";
    sendfile      on;
    keepalive_timeout  65;

    server {{
        listen       8080;
        server_name  localhost;

        location / {{
            root   "{html}";
            index  index.html index.htm;
        }}
    }}
}}
"#
            )
        }
        "caddy" => r#":8088 {
    respond "Hello from Xboard Caddy!"
}
"#
        .to_string(),
        "frankenphp" => {
            let root = to_slash(&rt.join("public"));
            format!(
                r#":8085 {{
    root * "{root}"
    php_server
}}
"#
            )
        }
        "apache" => {
            let srvroot = bin_path
                .and_then(|p| p.parent())
                .and_then(|p| p.parent())
                .map(to_slash)
                .unwrap_or_default();
            let modules = [
                PathBuf::from(&srvroot).join("modules"),
                PathBuf::from(&srvroot).join("lib/httpd/modules"),
                #[cfg(target_os = "macos")]
                PathBuf::from("/usr/libexec/apache2"),
            ].into_iter().find(|dir| dir.join("mod_authz_core.so").is_file())
                .unwrap_or_else(|| PathBuf::from(&srvroot).join("modules"));
            let modules = to_slash(&modules);
            let runtime = to_slash(&rt);
            let docroot = to_slash(&rt.join("htdocs"));
            let errlog = to_slash(&rt.join("logs").join("error.log"));
            format!(
                r#"Define SRVROOT "{srvroot}"
ServerRoot "${{SRVROOT}}"
DefaultRuntimeDir "{runtime}"
PidFile "{runtime}/httpd.pid"
<IfModule !mpm_winnt_module>
    <IfModule !mpm_event_module>
        <IfModule !mpm_prefork_module>
            <IfModule !mpm_worker_module>
                LoadModule mpm_event_module "{modules}/mod_mpm_event.so"
            </IfModule>
        </IfModule>
    </IfModule>
</IfModule>
<IfModule !authz_core_module>
    LoadModule authz_core_module "{modules}/mod_authz_core.so"
</IfModule>
Listen 8082
ServerName localhost:8082
DocumentRoot "{docroot}"
<Directory "{docroot}">
    Options Indexes FollowSymLinks
    AllowOverride All
    Require all granted
</Directory>
ErrorLog "{errlog}"
"#
            )
        }
        "mysql" => {
            let basedir = bin_path
                .and_then(|p| p.parent())
                .and_then(|p| p.parent())
                .map(to_slash)
                .unwrap_or_default();
            let datadir = to_slash(&rt.join("data"));
            let errlog = to_slash(&rt.join("error.log"));
            #[cfg(not(windows))]
            {
                let ver_tag = sanitize_ver_key(version.unwrap_or("default"));
                let sock = format!("/tmp/xboard-mysql-{ver_tag}.sock");
                format!(
                    r#"[mysqld]
port=3306
basedir={basedir}
datadir={datadir}
socket={sock}
log-error={errlog}
mysqlx=0
character-set-server=utf8mb4
default-storage-engine=INNODB
max_connections=200
"#
                )
            }
            #[cfg(windows)]
            format!(
                r#"[mysqld]
port=3306
basedir={basedir}
datadir={datadir}
log-error={errlog}
character-set-server=utf8mb4
default-storage-engine=INNODB
max_connections=200
"#
            )
        }
        "mariadb" => {
            let datadir = to_slash(&rt.join("data"));
            let errlog = to_slash(&rt.join("error.log"));
            format!(
                r#"[mysqld]
port=3307
datadir={datadir}
log-error={errlog}
character-set-server=utf8mb4
"#
            )
        }
        "redis" => r#"bind 127.0.0.1
port 6379
dir ./data
logfile ./redis.log
appendonly yes
"#
        .to_string(),
        "postgresql" => r#"listen_addresses = '127.0.0.1'
port = 5432
max_connections = 100
shared_buffers = 128MB
"#
        .to_string(),
        "mongodb" => {
            let dbpath = to_slash(&rt.join("data"));
            format!(
                r#"storage:
  dbPath: "{dbpath}"
net:
  port: 27017
  bindIp: 127.0.0.1
"#
            )
        }
        "neo4j" => r#"server.default_listen_address=127.0.0.1
server.bolt.listen_address=:7687
server.http.listen_address=:7474
"#
        .to_string(),
        "qdrant" => {
            let storage = to_slash(&rt.join("data"));
            format!(
                r#"storage:
  storage_path: "{storage}"
service:
  host: 127.0.0.1
  http_port: 6333
  grpc_port: 6334
"#
            )
        }
        "memcached" => r#"# Memcached 启动参数（一行一项或 key=value）
listen=127.0.0.1
port=11211
memory=64
"#
        .to_string(),
        "rabbitmq" => r#"listeners.tcp.default = 5672
management.tcp.port = 15672
"#
        .to_string(),
        "minio" => {
            let (_, user, pass) = current_auth("minio");
            format!(
                r#"# MinIO 环境变量配置（修改后保存并重启生效）
MINIO_ROOT_USER={user}
MINIO_ROOT_PASSWORD={pass}
MINIO_ADDRESS=:9000
MINIO_CONSOLE_ADDRESS=:9001
"#
            )
        }
        "rustfs" => {
            let (_, user, pass) = current_auth("rustfs");
            format!(
                r#"# RustFS 环境变量配置（修改后保存并重启生效）
RUSTFS_ACCESS_KEY={user}
RUSTFS_SECRET_KEY={pass}
RUSTFS_ADDRESS=:9000
"#
            )
        }
        _ => ai_cli_spec(soft_id)
            .map(|s| s.default_cfg.to_string())
            .unwrap_or_default(),
    };
    if let Some(p) = port_override {
        text = match soft_id {
            "mysql" => text.replacen("port=3306", &format!("port={p}"), 1),
            "mariadb" => text.replacen("port=3307", &format!("port={p}"), 1),
            "redis" => text.replacen("port 6379", &format!("port {p}"), 1),
            "postgresql" => text.replacen("port = 5432", &format!("port = {p}"), 1),
            "nginx" => text.replacen("listen       8080;", &format!("listen       {p};"), 1),
            "apache" => text
                .replacen("Listen 8082", &format!("Listen {p}"), 1)
                .replacen("ServerName localhost:8082", &format!("ServerName localhost:{p}"), 1),
            "caddy" => text.replacen(":8088 {", &format!(":{p} {{"), 1),
            "frankenphp" => text.replacen(":8085 {", &format!(":{p} {{"), 1),
            "mongodb" => text.replacen("port: 27017", &format!("port: {p}"), 1),
            "qdrant" => text.replacen("http_port: 6333", &format!("http_port: {p}"), 1),
            "memcached" => text.replacen("port=11211", &format!("port={p}"), 1),
            "rabbitmq" => text.replacen("listeners.tcp.default = 5672", &format!("listeners.tcp.default = {p}"), 1),
            "minio" => text.replacen("MINIO_ADDRESS=:9000", &format!("MINIO_ADDRESS=:{p}"), 1),
            "rustfs" => text.replacen("RUSTFS_ADDRESS=:9000", &format!("RUSTFS_ADDRESS=:{p}"), 1),
            "neo4j" => text.replacen("server.http.listen_address=:7474", &format!("server.http.listen_address=:{p}"), 1),
            _ => text,
        };
    }
    text
}

pub(super) fn pick_available_port_for_version(soft_id: &str, version: &str, default_port: u16) -> u16 {
    let mut used: Vec<u16> = Vec::new();
    // 收集同软件其他已安装版本已配置的端口
    let apps_dir = default_install_root().join(soft_id);
    if let Ok(rd) = fs::read_dir(&apps_dir) {
        for entry in rd.flatten() {
            if let Some(ver_name) = entry.file_name().to_str() {
                if ver_name != version {
                    if let Some(p) = read_configured_port_for(soft_id, Some(ver_name), None) {
                        used.push(p);
                    }
                }
            }
        }
    }
    let mut cand = default_port;
    for _ in 0..100 {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], cand));
        let listening = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok();
        if !used.contains(&cand) && !listening {
            return cand;
        }
        cand = cand.saturating_add(1);
    }
    default_port
}

pub(super) fn ensure_runtime_files_for(
    soft_id: &str,
    version: Option<&str>,
    bin_path: Option<&Path>,
) -> Result<(), String> {
    let rt = runtime_dir_for(soft_id, version);
    fs::create_dir_all(&rt).map_err(|e| format!("创建运行目录失败: {e}"))?;

    if soft_id == "nginx" {
        let conf_dir = rt.join("conf");
        let logs_dir = rt.join("logs");
        let html_dir = rt.join("html");
        let temp_dir = rt.join("temp");
        for d in [&conf_dir, &logs_dir, &html_dir, &temp_dir] {
            fs::create_dir_all(d).map_err(|e| format!("创建 Nginx 目录失败: {e}"))?;
        }
        if let Some(bin) = bin_path {
            if let Some(install_root) = bin.parent() {
                let src_mime = install_root.join("conf").join("mime.types");
                let dst_mime = conf_dir.join("mime.types");
                if src_mime.is_file() && !dst_mime.is_file() {
                    let _ = fs::copy(src_mime, dst_mime);
                }
            }
        }
        let mime = conf_dir.join("mime.types");
        if !mime.exists() {
            let source = ["/opt/homebrew/etc/nginx/mime.types", "/usr/local/etc/nginx/mime.types", "/etc/nginx/mime.types"]
                .into_iter().find_map(|path| fs::read_to_string(path).ok())
                .unwrap_or_else(|| "types { text/html html htm; text/css css; application/javascript js; }".into());
            fs::write(mime, source).map_err(|e| format!("创建 MIME 配置失败: {e}"))?;
        }
        let idx = html_dir.join("index.html");
        if !idx.exists() {
            let _ = fs::write(
                &idx,
                "<!doctype html><html><head><meta charset=\"utf-8\"><title>Xboard Nginx</title></head><body style=\"font-family:sans-serif;padding:40px\"><h1>Welcome to Xboard Nginx</h1><p>Nginx 服务已正常运行。</p></body></html>",
            );
        }
    } else if matches!(
        soft_id,
        "redis" | "minio" | "rustfs" | "mysql" | "mariadb" | "postgresql" | "mongodb" | "qdrant" | "http-serve"
    ) {
        fs::create_dir_all(rt.join("data")).map_err(|e| format!("创建数据目录失败: {e}"))?;
    } else if soft_id == "apache" {
        fs::create_dir_all(rt.join("htdocs")).map_err(|e| format!("创建 Apache 目录失败: {e}"))?;
        fs::create_dir_all(rt.join("logs")).map_err(|e| format!("创建 Apache 日志目录失败: {e}"))?;
    } else if soft_id == "frankenphp" {
        fs::create_dir_all(rt.join("public")).map_err(|e| format!("创建 FrankenPHP 目录失败: {e}"))?;
    }

    if let Some(cfg_path) = config_file_path_for(soft_id, version) {
        if !cfg_path.exists() {
            if let Some(parent) = cfg_path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
            }
            let port_override = version.and_then(|v| {
                find_module(soft_id)
                    .ok()
                    .and_then(|d| d.default_port)
                    .map(|dp| pick_available_port_for_version(soft_id, v, dp))
            });
            let content = default_config_content_for(soft_id, version, bin_path, port_override);
            fs::write(&cfg_path, content).map_err(|e| format!("写入默认配置失败: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(windows)]
pub(super) fn is_pid_alive(pid: u32) -> bool {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn GetExitCodeProcess(handle: *mut core::ffi::c_void, exit_code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code: u32 = 0;
        let ok = GetExitCodeProcess(handle, &mut code) != 0;
        let _ = CloseHandle(handle);
        ok && code == STILL_ACTIVE
    }
}

#[cfg(not(windows))]
pub(super) fn is_pid_alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

pub(super) fn read_version_running_state(soft_id: &str, version: &str) -> (bool, Option<u32>) {
    let pf = pid_file_for(soft_id, version);
    if pf.is_file() {
        if let Some(pid) = fs::read_to_string(&pf)
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
        {
            if is_pid_alive(pid) {
                return (true, Some(pid));
            }
        }
        let _ = fs::remove_file(&pf);
    }
    // 兼容旧版单实例 PID 文件（升级后已运行的服务不断开）
    let legacy_pf = pid_file(soft_id);
    if legacy_pf.is_file() {
        if let Some(pid) = fs::read_to_string(&legacy_pf)
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
        {
            if is_pid_alive(pid) {
                let ver = fs::read_to_string(running_ver_file(soft_id))
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                if ver.as_deref() == Some(version) {
                    return (true, Some(pid));
                }
            } else {
                let _ = fs::remove_file(&legacy_pf);
                let _ = fs::remove_file(running_ver_file(soft_id));
            }
        }
    }
    (false, None)
}

pub(super) fn list_running_versions(soft_id: &str) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    let pids_dir = root_dir().join("pids");
    let prefix = format!("{soft_id}__");
    if let Ok(rd) = fs::read_dir(&pids_dir) {
        for entry in rd.flatten() {
            let fname = entry.file_name().to_string_lossy().into_owned();
            if let Some(rest) = fname.strip_prefix(&prefix) {
                if let Some(ver_key) = rest.strip_suffix(".pid") {
                    let path = entry.path();
                    if let Some(pid) = fs::read_to_string(&path)
                        .ok()
                        .and_then(|s| s.trim().parse::<u32>().ok())
                    {
                        if is_pid_alive(pid) {
                            let version = ver_key.strip_prefix("system_")
                                .map(|v| format!("system:{v}")).unwrap_or_else(|| ver_key.to_string());
                            out.push((version, pid));
                        } else {
                            let _ = fs::remove_file(&path);
                        }
                    } else {
                        let _ = fs::remove_file(&path);
                    }
                }
            }
        }
    }
    let legacy_pf = pid_file(soft_id);
    if legacy_pf.is_file() {
        if let Some(pid) = fs::read_to_string(&legacy_pf)
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
        {
            if is_pid_alive(pid) {
                let ver = fs::read_to_string(running_ver_file(soft_id))
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_default();
                if !out.iter().any(|(_, p)| *p == pid) {
                    out.push((ver, pid));
                }
            } else {
                let _ = fs::remove_file(&legacy_pf);
                let _ = fs::remove_file(running_ver_file(soft_id));
            }
        }
    }
    out
}

pub(super) fn read_running_state(soft_id: &str) -> (bool, Option<u32>, Option<String>) {
    let list = list_running_versions(soft_id);
    if let Some((ver, pid)) = list.into_iter().next() {
        let v = if ver.is_empty() { None } else { Some(ver) };
        return (true, Some(pid), v);
    }
    (false, None, None)
}

pub(super) fn emit_progress(app: &AppHandle, payload: SoftInstallProgress) {
    let _ = app.emit("soft-install-progress", payload);
}

pub(super) fn extract_semver_token(text: &str) -> Option<String> {
    for token in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-') {
        let trimmed = token.trim_start_matches('v').trim_matches('.');
        if trimmed.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
            && trimmed.contains('.')
            && trimmed.len() <= 24
        {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub(super) fn probe_bin_version(soft_id: &str, bin: &Path) -> String {
    let key = bin.to_string_lossy().into_owned();
    if let Some(cached) = SYS_VER_CACHE.lock().get(&key).cloned() {
        return cached;
    }
    // 对 .bat/.cmd 包装脚本（如 flutter.bat / gradle.bat），直接从路径提取版本号，避免冷启动耗时 5 秒+
    let is_script = bin
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"))
        .unwrap_or(false);
    if is_script || matches!(soft_id, "rabbitmq" | "erlang" | "tomcat") {
        let from_path = extract_semver_token(&key).unwrap_or_else(|| "installed".into());
        SYS_VER_CACHE.lock().insert(key, from_path.clone());
        return from_path;
    }
    let arg = match soft_id {
        "java" => "-version",
        "nginx" | "apache" => "-v",
        "golang" => "version",
        "node" | "php" | "redis" => "-v",
        _ => "--version",
    };
    let detected = sys_cmd(bin.as_os_str())
        .arg(arg)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()
        .and_then(|mut child| {
            let deadline = std::time::Instant::now() + Duration::from_secs(4);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) => {
                        if std::time::Instant::now() >= deadline {
                            let _ = child.kill();
                            let _ = child.wait();
                            return None;
                        }
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => return None,
                }
            }
            let out = child.wait_with_output().ok()?;
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            extract_semver_token(&combined)
        })
        .or_else(|| extract_semver_token(&key))
        .unwrap_or_else(|| "system".into());
    SYS_VER_CACHE.lock().insert(key, detected.clone());
    detected
}

pub(super) fn detect_system_binary_in_dirs(def: &ModuleDef, path_dirs: &[PathBuf]) -> Option<(PathBuf, PathBuf, String)> {
    let mut candidate: Option<PathBuf> = None;
    let env_vars: &[&str] = match def.id {
        "java" => &["JAVA_HOME"],
        "golang" => &["GOROOT"],
        "gradle" => &["GRADLE_HOME"],
        "flutter" => &["FLUTTER_ROOT"],
        "erlang" => &["ERLANG_HOME"],
        _ => &[],
    };
    for var in env_vars {
        if let Ok(val) = std::env::var(var) {
            let p = PathBuf::from(val.trim());
            if let Some(found) = find_binary_in_dir(&p, def.bin_name, 2) {
                if !found.starts_with(root_dir().join("apps")) {
                    candidate = Some(found);
                    break;
                }
            }
        }
    }
    if candidate.is_none() {
        #[cfg(target_os = "macos")]
        if def.id == "java" {
            if let Ok(out) = std::process::Command::new("/usr/libexec/java_home").output() {
                if out.status.success() {
                    let home = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !home.is_empty() {
                        let p = PathBuf::from(&home).join("bin").join("java");
                        if p.is_file() && !p.starts_with(root_dir().join("apps")) {
                            candidate = Some(p);
                        }
                    }
                }
            }
        }
    }
    if candidate.is_none() {
        let found = find_cli_in_dirs(def.bin_name, path_dirs);
        #[cfg(target_os = "macos")]
        let found = found.filter(|p| !(def.id == "java" && p == Path::new("/usr/bin/java")));
        candidate = found;
    }
    let bin = candidate?;
    if def.id == "mysql" && fs::canonicalize(&bin).ok()
        .is_some_and(|p| p.file_stem().is_some_and(|name| name == "mariadbd")) {
        return None;
    }
    let apps_root = root_dir().join("apps");
    if bin.starts_with(&apps_root) {
        return None;
    }
    let parent = bin.parent().unwrap_or(&bin);
    let install_dir = if parent
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("bin") || n.eq_ignore_ascii_case("sbin"))
        .unwrap_or(false)
    {
        parent.parent().unwrap_or(parent).to_path_buf()
    } else {
        parent.to_path_buf()
    };
    let ver = probe_bin_version(def.id, &bin);
    Some((install_dir, bin, ver))
}

pub(super) fn detect_system_binary(def: &ModuleDef) -> Option<(PathBuf, PathBuf, String)> {
    let dirs = current_path_dirs();
    detect_system_binary_in_dirs(def, &dirs)
}


#[tauri::command]
pub fn soft_read_config(soft_id: String, version: Option<String>) -> Result<String, String> {
    let def = find_module(&soft_id)?;
    let ver = version.filter(|s| !s.trim().is_empty());
    let ver_opt = ver.as_deref();
    if soft_id == "mysql" {
        if let Some(v) = ver_opt.filter(|v| v.starts_with("local:")) {
            let loc = super::local_detect::find_local_mysql_by_key(v)
                .ok_or_else(|| "未找到该本机 MySQL 实例".to_string())?;
            let cfg = loc
                .config_path
                .ok_or_else(|| format!("未在 {} 中检测到 my.ini / my.cnf 配置文件", loc.install_dir.display()))?;
            return fs::read_to_string(&cfg).map_err(|e| format!("读取配置失败: {e}"));
        }
    }
    let cfg = config_file_path_for(&soft_id, ver_opt)
        .ok_or_else(|| format!("{} 没有可编辑的配置文件", def.name))?;
    if !cfg.exists() {
        let resolved_ver = ver.or_else(|| get_setting(&format!("soft_active_{soft_id}")));
        let bin = resolved_ver.as_deref().and_then(|v| {
            if v.starts_with("system:") {
                detect_system_binary(def).map(|(_, bin, _)| bin)
            } else {
                find_binary_in_dir(&app_install_dir(&soft_id, v), def.bin_name, 3)
            }
        });
        ensure_runtime_files_for(&soft_id, resolved_ver.as_deref(), bin.as_deref())?;
    }
    fs::read_to_string(&cfg).map_err(|e| format!("读取配置失败: {e}"))
}

#[tauri::command]
pub fn soft_save_config(
    soft_id: String,
    content: String,
    version: Option<String>,
) -> Result<(), String> {
    let def = find_module(&soft_id)?;
    let ver = version.filter(|s| !s.trim().is_empty());
    if soft_id == "mysql" {
        if let Some(v) = ver.as_deref().filter(|v| v.starts_with("local:")) {
            let loc = super::local_detect::find_local_mysql_by_key(v)
                .ok_or_else(|| "未找到该本机 MySQL 实例".to_string())?;
            let cfg = loc
                .config_path
                .ok_or_else(|| format!("未在 {} 中检测到 my.ini / my.cnf 配置文件", loc.install_dir.display()))?;
            return fs::write(&cfg, &content).map_err(|e| format!("保存配置失败: {e}"));
        }
    }
    let cfg = config_file_path_for(&soft_id, ver.as_deref())
        .ok_or_else(|| format!("{} 没有可编辑的配置文件", def.name))?;
    if let Some(parent) = cfg.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    fs::write(&cfg, &content).map_err(|e| format!("保存配置失败: {e}"))?;

    if soft_id == "minio" || soft_id == "rustfs" {
        let (uk, pk) = if soft_id == "minio" {
            ("MINIO_ROOT_USER", "MINIO_ROOT_PASSWORD")
        } else {
            ("RUSTFS_ACCESS_KEY", "RUSTFS_SECRET_KEY")
        };
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let k = k.trim();
                let v = v.trim();
                if k == uk && !v.is_empty() {
                    let _ = set_setting(&format!("soft_user_{soft_id}"), v);
                } else if k == pk && !v.is_empty() {
                    let _ = set_setting(&format!("soft_pass_{soft_id}"), v);
                }
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub fn soft_reset_config(soft_id: String, version: Option<String>) -> Result<String, String> {
    let def = find_module(&soft_id)?;
    let ver = version.filter(|s| !s.trim().is_empty());
    let cfg = config_file_path_for(&soft_id, ver.as_deref())
        .ok_or_else(|| format!("{} 没有可编辑的配置文件", def.name))?;
    let resolved_ver = ver
        .clone()
        .or_else(|| get_setting(&format!("soft_active_{soft_id}")));
    let bin = resolved_ver
        .as_deref()
        .and_then(|v| find_binary_in_dir(&app_install_dir(&soft_id, v), def.bin_name, 3));
    let port_override = resolved_ver.as_deref().and_then(|v| {
        def.default_port
            .map(|dp| pick_available_port_for_version(&soft_id, v, dp))
    });
    let content = default_config_content_for(&soft_id, ver.as_deref(), bin.as_deref(), port_override);
    if let Some(parent) = cfg.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    fs::write(&cfg, &content).map_err(|e| format!("重置配置失败: {e}"))?;
    Ok(content)
}

#[tauri::command]
pub async fn soft_read_log(
    soft_id: String,
    log_name: String,
    version: Option<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        use std::io::{Read, Seek, SeekFrom};
        let _ = find_module(&soft_id)?;
        let ver = version.filter(|s| !s.trim().is_empty());
        let logs = log_files_for_ver(&soft_id, ver.as_deref());
        let target = logs
            .into_iter()
            .find(|l| l.name == log_name)
            .ok_or_else(|| "未找到指定日志文件".to_string())?;
        let path = PathBuf::from(&target.path);
        if !path.is_file() {
            return Ok(String::new());
        }
        let mut f = fs::File::open(&path).map_err(|e| format!("读取日志失败: {e}"))?;
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        const MAX_TAIL: u64 = 256 * 1024;
        if len > MAX_TAIL {
            let _ = f.seek(SeekFrom::End(-(MAX_TAIL as i64)));
        }
        let mut buf = Vec::with_capacity(len.min(MAX_TAIL) as usize);
        f.read_to_end(&mut buf)
            .map_err(|e| format!("读取日志失败: {e}"))?;
        let text = String::from_utf8_lossy(&buf);
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() > 500 {
            Ok(lines[lines.len() - 500..].join("\n"))
        } else {
            Ok(text.into_owned())
        }
    })
    .await
    .map_err(|e| format!("读取日志任务异常: {e}"))?
}

#[tauri::command]
pub fn soft_clear_log(
    soft_id: String,
    log_name: String,
    version: Option<String>,
) -> Result<(), String> {
    let _ = find_module(&soft_id)?;
    let ver = version.filter(|s| !s.trim().is_empty());
    let logs = log_files_for_ver(&soft_id, ver.as_deref());
    let target = logs
        .into_iter()
        .find(|l| l.name == log_name)
        .ok_or_else(|| "未找到指定日志文件".to_string())?;
    let path = PathBuf::from(&target.path);
    if path.is_file() {
        fs::write(&path, "").map_err(|e| format!("清空日志失败: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn soft_save_credentials(
    soft_id: String,
    username: String,
    password: String,
    version: Option<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        soft_save_credentials_sync(soft_id, username, password, version)
    })
    .await
    .map_err(|e| format!("保存凭证失败: {e}"))?
}

pub(super) fn parse_port_token(raw: &str) -> Option<u16> {
    let cleaned = raw
        .split('#')
        .next()
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '{');
    if let Some((_, after_colon)) = cleaned.rsplit_once(':') {
        if let Ok(p) = after_colon.trim().parse::<u16>() {
            if p > 0 {
                return Some(p);
            }
        }
    }
    cleaned.parse::<u16>().ok().filter(|&p| p > 0)
}

pub(super) fn read_configured_port_for(
    soft_id: &str,
    version: Option<&str>,
    default_port: Option<u16>,
) -> Option<u16> {
    let Some(cfg) = config_file_path_for(soft_id, version) else {
        return default_port;
    };
    let Ok(text) = fs::read_to_string(&cfg) else {
        return default_port;
    };
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        match soft_id {
            "mysql" | "mariadb" | "postgresql" | "memcached" => {
                if let Some((k, v)) = t.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("port") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            "redis" => {
                let mut parts = t.split_whitespace();
                if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                    if k.eq_ignore_ascii_case("port") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            "nginx" => {
                let mut parts = t.split_whitespace();
                if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                    if k.eq_ignore_ascii_case("listen") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            "apache" => {
                let mut parts = t.split_whitespace();
                if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                    if k.eq_ignore_ascii_case("Listen") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            "caddy" | "frankenphp" => {
                if let Some(first) = t.split_whitespace().next() {
                    if first.contains(':') {
                        if let Some(p) = parse_port_token(first) {
                            return Some(p);
                        }
                    }
                }
            }
            "mongodb" => {
                if let Some((k, v)) = t.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("port") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            "qdrant" => {
                if let Some((k, v)) = t.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("http_port") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            "neo4j" => {
                if let Some((k, v)) = t.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("server.http.listen_address") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            "rabbitmq" => {
                if let Some((k, v)) = t.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("listeners.tcp.default") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            "minio" => {
                if let Some((k, v)) = t.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("MINIO_ADDRESS") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            "rustfs" => {
                if let Some((k, v)) = t.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("RUSTFS_ADDRESS") {
                        if let Some(p) = parse_port_token(v) {
                            return Some(p);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    default_port
}

pub(super) fn read_ini_port_for(soft_id: &str, version: Option<&str>, default_port: u16) -> u16 {
    read_configured_port_for(soft_id, version, Some(default_port)).unwrap_or(default_port)
}

pub(super) fn wait_tcp_ready(port: u16, timeout_ms: u64) -> bool {
    let start = std::time::Instant::now();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    while start.elapsed() < Duration::from_millis(timeout_ms) {
        if std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    false
}

pub(super) fn escape_sql_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "\\'")
}

pub(super) fn write_mysql_reset_sql(
    soft_id: &str,
    version: Option<&str>,
    user: &str,
    new_pass: &str,
) -> Result<(), String> {
    let rt = runtime_dir_for(soft_id, version);
    fs::create_dir_all(&rt).map_err(|e| format!("创建运行目录失败: {e}"))?;
    let u = escape_sql_str(if user.is_empty() { "root" } else { user });
    let p = escape_sql_str(new_pass);
    let sql = format!(
        "ALTER USER '{u}'@'localhost' IDENTIFIED BY '{p}';\nFLUSH PRIVILEGES;\n"
    );
    fs::write(rt.join("init_reset_pwd.sql"), sql)
        .map_err(|e| format!("写入密码重置脚本失败: {e}"))
}

pub(super) fn apply_mysql_password_live(
    soft_id: &str,
    version: Option<&str>,
    user: &str,
    old_pass: &str,
    new_pass: &str,
) -> Result<(), String> {
    use mysql::prelude::Queryable;
    let default_port = if soft_id == "mariadb" { 3307 } else { 3306 };
    let port = read_ini_port_for(soft_id, version, default_port);
    let target_user = if user.is_empty() { "root" } else { user };
    let mut candidates: Vec<&str> = Vec::new();
    for c in [old_pass, "", new_pass] {
        if !candidates.contains(&c) {
            candidates.push(c);
        }
    }
    let mut last_err = String::new();
    for cand in candidates {
        let mut opts = mysql::OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(port)
            .tcp_connect_timeout(Some(Duration::from_secs(5)))
            .read_timeout(Some(Duration::from_secs(5)))
            .write_timeout(Some(Duration::from_secs(5)))
            .user(Some(target_user));
        if !cand.is_empty() {
            opts = opts.pass(Some(cand));
        }
        match mysql::Conn::new(opts) {
            Ok(mut conn) => {
                let u = escape_sql_str(target_user);
                let p = escape_sql_str(new_pass);
                conn.query_drop(format!(
                    "ALTER USER '{u}'@'localhost' IDENTIFIED BY '{p}'"
                ))
                .map_err(|e| format!("修改密码 SQL 执行失败: {e}"))?;
                let _ = conn.query_drop(format!(
                    "ALTER USER '{u}'@'127.0.0.1' IDENTIFIED BY '{p}'"
                ));
                let _ = conn.query_drop(format!(
                    "ALTER USER '{u}'@'%' IDENTIFIED BY '{p}'"
                ));
                let _ = conn.query_drop("FLUSH PRIVILEGES");
                return Ok(());
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }
    }
    Err(last_err)
}

pub(super) fn soft_save_credentials_sync(
    soft_id: String,
    username: String,
    password: String,
    version: Option<String>,
) -> Result<String, String> {
    let def = find_module(&soft_id)?;
    let user = username.trim().to_string();
    let pass = password.trim().to_string();
    if (soft_id == "minio" || soft_id == "rustfs") && (user.len() < 3 || pass.len() < 8) {
        return Err(format!("{} 账号至少 3 位，密码至少 8 位", def.name));
    }

    let ver = version.filter(|s| !s.trim().is_empty());
    let ver_opt = ver.as_deref();
    let ver_label = ver_opt
        .map(|v| format!("{} {v}", def.name))
        .unwrap_or_else(|| def.name.to_string());

    let (_, _, old_pass) = current_auth_for(&soft_id, ver_opt);
    if let Some(v) = ver_opt {
        let vk = sanitize_ver_key(v);
        set_setting(&format!("soft_user_{soft_id}__{vk}"), &user)?;
        set_setting(&format!("soft_pass_{soft_id}__{vk}"), &pass)?;
    } else {
        set_setting(&format!("soft_user_{soft_id}"), &user)?;
        set_setting(&format!("soft_pass_{soft_id}"), &pass)?;
    }

    let (is_running, target_ver) = if let Some(v) = ver_opt {
        let (r, _) = read_version_running_state(&soft_id, v);
        (r, Some(v.to_string()))
    } else {
        let (r, _, rv) = read_running_state(&soft_id);
        (r, rv)
    };

    if soft_id == "mysql" || soft_id == "mariadb" {
        let target_user = if user.is_empty() { "root" } else { user.as_str() };
        if is_running {
            if apply_mysql_password_live(&soft_id, ver_opt, target_user, &old_pass, &pass).is_ok() {
                return Ok(format!("{ver_label} 账号密码已修改并立即生效"));
            }
            // 在线修改失败（如旧密码未知）时，使用 --init-file 重启重置
            write_mysql_reset_sql(&soft_id, ver_opt, target_user, &pass)?;
            let _ = soft_stop_sync(soft_id.clone(), target_ver.clone());
            std::thread::sleep(Duration::from_millis(500));
            soft_start_sync(soft_id.clone(), target_ver)?;
            return Ok(format!("{ver_label} 密码已通过安全重置并重启生效"));
        } else {
            write_mysql_reset_sql(&soft_id, ver_opt, target_user, &pass)?;
            return Ok(format!("{ver_label} 密码已保存，下次启动服务时将自动生效"));
        }
    }

    if soft_id == "redis" {
        if pass.chars().any(|c| c == '\r' || c == '\n' || c.is_control()) {
            return Err("Redis 密码不能包含换行或控制字符".into());
        }
        if let Some(cfg) = config_file_path_for("redis", ver_opt) {
            let _ = ensure_runtime_files_for("redis", ver_opt, None);
            if let Ok(content) = fs::read_to_string(&cfg) {
                let mut lines: Vec<String> = content
                    .lines()
                    .filter(|l| !l.trim_start().starts_with("requirepass"))
                    .map(|l| l.to_string())
                    .collect();
                if !pass.is_empty() {
                    let escaped = pass.replace('\\', "\\\\").replace('"', "\\\"");
                    lines.push(format!("requirepass \"{escaped}\""));
                }
                let _ = fs::write(&cfg, format!("{}\n", lines.join("\n")));
            }
        }
    } else if soft_id == "minio" || soft_id == "rustfs" {
        if let Some(cfg) = config_file_path_for(&soft_id, ver_opt) {
            let _ = ensure_runtime_files_for(&soft_id, ver_opt, None);
            let (uk, pk) = if soft_id == "minio" {
                ("MINIO_ROOT_USER", "MINIO_ROOT_PASSWORD")
            } else {
                ("RUSTFS_ACCESS_KEY", "RUSTFS_SECRET_KEY")
            };
            if let Ok(content) = fs::read_to_string(&cfg) {
                let mut has_u = false;
                let mut has_p = false;
                let mut lines: Vec<String> = content
                    .lines()
                    .map(|l| {
                        let t = l.trim();
                        if let Some((k, _)) = t.split_once('=') {
                            let k = k.trim();
                            if k == uk {
                                has_u = true;
                                return format!("{uk}={user}");
                            }
                            if k == pk {
                                has_p = true;
                                return format!("{pk}={pass}");
                            }
                        }
                        l.to_string()
                    })
                    .collect();
                if !has_u {
                    lines.push(format!("{uk}={user}"));
                }
                if !has_p {
                    lines.push(format!("{pk}={pass}"));
                }
                let _ = fs::write(&cfg, format!("{}\n", lines.join("\n")));
            }
        }
    }

    if is_running && (soft_id == "minio" || soft_id == "rustfs" || soft_id == "redis") {
        let _ = soft_stop_sync(soft_id.clone(), target_ver.clone());
        std::thread::sleep(Duration::from_millis(350));
        soft_start_sync(soft_id.clone(), target_ver)?;
        return Ok(format!("{ver_label} 账号密码已保存并自动重启生效"));
    }
    Ok(format!("{ver_label} 账号密码已保存，重启或启动服务后生效"))
}

#[tauri::command]
pub fn soft_open_dir(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let target = if p.is_file() {
        p.parent().unwrap_or(&p).to_path_buf()
    } else {
        p
    };
    if !target.exists() {
        fs::create_dir_all(&target).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    #[cfg(windows)]
    {
        sys_cmd("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("打开目录失败: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("打开目录失败: {e}"))?;
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("打开目录失败: {e}"))?;
    }
    Ok(())
}

