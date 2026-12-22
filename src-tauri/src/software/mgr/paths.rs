use super::*;

pub(super) fn root_dir() -> PathBuf {
    app_data_dir().join("soft-services")
}

pub(super) fn default_install_root() -> PathBuf {
    if let Some(custom) = get_setting("soft_install_root") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    root_dir().join("apps")
}

pub(super) fn custom_install_dir_key(soft_id: &str, version: &str) -> String {
    format!("soft_install_dir_{soft_id}_{version}")
}

pub(super) fn cache_dir() -> PathBuf {
    root_dir().join("cache")
}

pub(super) fn app_install_dir(soft_id: &str, version: &str) -> PathBuf {
    if let Some(custom) = get_setting(&custom_install_dir_key(soft_id, version)) {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    let preferred = default_install_root().join(soft_id).join(version);
    if preferred.exists() {
        return preferred;
    }
    let legacy = root_dir().join("apps").join(soft_id).join(version);
    if legacy.exists() {
        return legacy;
    }
    preferred
}

pub(super) fn sanitize_ver_key(ver: &str) -> String {
    ver.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub(super) fn runtime_dir(soft_id: &str) -> PathBuf {
    root_dir().join("runtime").join(soft_id)
}

pub(super) fn has_legacy_runtime_files(base: &Path) -> bool {
    if !base.is_dir() {
        return false;
    }
    for name in [
        "my.ini",
        "redis.conf",
        "mongod.conf",
        "neo4j.conf",
        "config.yaml",
        "memcached.conf",
        "rabbitmq.conf",
        "minio.conf",
        "rustfs.conf",
        "Caddyfile",
    ] {
        if base.join(name).is_file() {
            return true;
        }
    }
    if base.join("conf").join("nginx.conf").is_file()
        || base.join("conf").join("httpd.conf").is_file()
        || base.join("data").join("postgresql.conf").is_file()
    {
        return true;
    }
    fs::read_dir(base.join("data"))
        .map(|mut d| d.next().is_some())
        .unwrap_or(false)
}

pub(super) fn runtime_dir_for(soft_id: &str, version: Option<&str>) -> PathBuf {
    let base = runtime_dir(soft_id);
    let Some(ver) = version.map(|s| s.trim()).filter(|s| !s.is_empty()) else {
        return base;
    };
    let ver_dir = base.join(format!("v-{}", sanitize_ver_key(ver)));
    if ver_dir.is_dir() {
        return ver_dir;
    }
    let legacy_key = format!("soft_legacy_rt_{soft_id}");
    if let Some(owner) = get_setting(&legacy_key).filter(|s| !s.trim().is_empty()) {
        return if owner == ver { base } else { ver_dir };
    }
    if has_legacy_runtime_files(&base) {
        let legacy_owner = fs::read_to_string(running_ver_file(soft_id))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| get_setting(&format!("soft_active_{soft_id}")).filter(|s| !s.trim().is_empty()))
            .unwrap_or_else(|| ver.to_string());
        let _ = set_setting(&legacy_key, &legacy_owner);
        if legacy_owner == ver {
            return base;
        }
    }
    ver_dir
}

pub(super) fn pid_file(soft_id: &str) -> PathBuf {
    root_dir().join("pids").join(format!("{soft_id}.pid"))
}

pub(super) fn pid_file_for(soft_id: &str, version: &str) -> PathBuf {
    root_dir()
        .join("pids")
        .join(format!("{soft_id}__{}.pid", sanitize_ver_key(version)))
}

pub(super) fn running_ver_file(soft_id: &str) -> PathBuf {
    root_dir().join("pids").join(format!("{soft_id}.ver"))
}

pub(super) fn effective_bin_name(bin_name: &str) -> &str {
    #[cfg(windows)]
    {
        bin_name
    }
    #[cfg(not(windows))]
    {
        match bin_name {
            "catalina.bat" => "catalina.sh",
            "python.exe" => "python3",
            _ => bin_name.strip_suffix(".exe").or_else(|| bin_name.strip_suffix(".bat")).unwrap_or(bin_name),
        }
    }
}

pub(super) fn find_binary_in_dir(dir: &Path, bin_name: &str, depth: u8) -> Option<PathBuf> {
    if depth == 0 || !dir.is_dir() {
        return None;
    }
    let target_name = effective_bin_name(bin_name);
    let direct = dir.join(target_name);
    if direct.is_file() {
        return Some(direct);
    }
    let sbin = dir.join("sbin").join(target_name);
    if sbin.is_file() {
        return Some(sbin);
    }
    let bin_sub = dir.join("bin").join(target_name);
    if bin_sub.is_file() {
        return Some(bin_sub);
    }
    #[cfg(target_os = "macos")]
    {
        let mac_home_bin = dir.join("Contents").join("Home").join("bin").join(target_name);
        if mac_home_bin.is_file() {
            return Some(mac_home_bin);
        }
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_binary_in_dir(&path, target_name, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

pub(super) struct AiCliSpec {
    pub(super) cmd: &'static str,
    pub(super) install_ps: &'static str,
    pub(super) uninstall_ps: &'static str,
    pub(super) default_cfg: &'static str,
}

pub(super) fn ai_cli_spec(soft_id: &str) -> Option<AiCliSpec> {
    match soft_id {
        "antigravity" => Some(AiCliSpec {
            cmd: "agy",
            install_ps: "npm install -g @google/antigravity",
            uninstall_ps: "npm uninstall -g @google/antigravity",
            default_cfg: "{\n}\n",
        }),
        "claude-code" => Some(AiCliSpec {
            cmd: "claude",
            install_ps: "npm install -g @anthropic-ai/claude-code",
            uninstall_ps: "npm uninstall -g @anthropic-ai/claude-code",
            default_cfg: "{\n}\n",
        }),
        "codex" => Some(AiCliSpec {
            cmd: "codex",
            install_ps: "npm install -g @openai/codex",
            uninstall_ps: "npm uninstall -g @openai/codex",
            default_cfg: "# OpenAI Codex CLI configuration\n",
        }),
        "copilot-cli" => Some(AiCliSpec {
            cmd: "copilot",
            install_ps: "npm install -g @github/copilot",
            uninstall_ps: "npm uninstall -g @github/copilot",
            default_cfg: "{\n  \"mcpServers\": {}\n}\n",
        }),
        "kimi" => Some(AiCliSpec {
            cmd: "kimi",
            install_ps: "irm https://code.kimi.com/kimi-code/install.ps1 | iex",
            uninstall_ps: "npm uninstall -g kimi-code",
            default_cfg: "# Kimi Code CLI configuration\n",
        }),
        "opencode" => Some(AiCliSpec {
            cmd: "opencode",
            install_ps: "npm install -g opencode-ai",
            uninstall_ps: "npm uninstall -g opencode-ai",
            default_cfg: "{\n}\n",
        }),
        _ => None,
    }
}

#[cfg(windows)]
pub(super) fn reg_read_env(hive_key: &str, name: &str) -> Option<String> {
    let out = sys_cmd("reg")
        .args(["query", hive_key, "/v", name])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if let Some(idx) = line.find("REG_EXPAND_SZ").or_else(|| line.find("REG_SZ")) {
            let after = &line[idx..];
            if let Some(sp) = after.find(char::is_whitespace) {
                let val = after[sp..].trim().to_string();
                if !val.is_empty() {
                    return Some(val);
                }
            }
        }
    }
    None
}

#[cfg(windows)]
pub(super) fn live_windows_path_dirs() -> Vec<PathBuf> {
    const SYS_ENV: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
    const USR_ENV: &str = r"HKCU\Environment";

    let java_home = reg_read_env(USR_ENV, "JAVA_HOME")
        .or_else(|| reg_read_env(SYS_ENV, "JAVA_HOME"))
        .or_else(|| std::env::var("JAVA_HOME").ok());
    let goroot = reg_read_env(USR_ENV, "GOROOT")
        .or_else(|| reg_read_env(SYS_ENV, "GOROOT"))
        .or_else(|| std::env::var("GOROOT").ok());

    let sys_path = reg_read_env(SYS_ENV, "Path").unwrap_or_default();
    let usr_path = reg_read_env(USR_ENV, "Path").unwrap_or_default();
    let merged = if sys_path.is_empty() && usr_path.is_empty() {
        std::env::var("PATH").unwrap_or_default()
    } else {
        format!("{sys_path};{usr_path}")
    };

    let mut dirs = Vec::new();
    for raw in merged.split(';') {
        let mut s = raw.trim().to_string();
        if s.is_empty() {
            continue;
        }
        if let Some(ref jh) = java_home {
            s = s.replace("%JAVA_HOME%", jh);
        }
        if let Some(ref gr) = goroot {
            s = s.replace("%GOROOT%", gr);
        }
        dirs.push(PathBuf::from(s));
    }
    dirs
}

pub(super) fn find_cli_in_dirs(cmd_name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    #[cfg(windows)]
    let candidates: Vec<String> = if cmd_name.contains('.') {
        vec![cmd_name.to_string()]
    } else {
        vec![
            format!("{cmd_name}.exe"),
            format!("{cmd_name}.cmd"),
            format!("{cmd_name}.bat"),
            cmd_name.to_string(),
        ]
    };
    #[cfg(not(windows))]
    let candidates: Vec<String> = vec![effective_bin_name(cmd_name).to_string()];

    for dir in dirs {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for name in &candidates {
            let full = dir.join(name);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

pub(super) fn current_path_dirs() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        live_windows_path_dirs()
    }
    #[cfg(not(windows))]
    {
        let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|v| std::env::split_paths(&v).collect())
            .unwrap_or_default();
        if let Some(home) = dirs::home_dir() {
            dirs.extend([home.join(".local/bin"), home.join(".cargo/bin")]);
        }
        #[cfg(target_os = "macos")]
        for root in ["/opt/homebrew/opt", "/usr/local/opt"] {
            for formula in ["ruby", "erlang", "mariadb", "httpd", "redis", "nginx", "php"] {
                let dir = Path::new(root).join(formula).join("bin");
                if dir.is_dir() { dirs.push(dir); }
            }
        }
        for extra in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/homebrew/sbin", "/usr/local/sbin", "/usr/sbin"] {
            let p = PathBuf::from(extra);
            if p.is_dir() && !dirs.iter().any(|d| d == &p) {
                dirs.push(p);
            }
        }
        dirs
    }
}

#[cfg(not(windows))]
pub(super) fn xboard_env_bin_dirs() -> Vec<PathBuf> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let content = match fs::read_to_string(home.join(".xboard").join("env.sh")) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut dirs_out = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        for var in ["export JAVA_HOME=", "export GOROOT=", "export GRADLE_HOME=", "export MAVEN_HOME="] {
            if let Some(rest) = trimmed.strip_prefix(var) {
                let val = rest.trim().trim_matches('"').trim_matches('\'');
                if !val.is_empty() {
                    let bin_dir = PathBuf::from(val).join("bin");
                    if bin_dir.is_dir() && !dirs_out.iter().any(|d| d == &bin_dir) {
                        dirs_out.push(bin_dir);
                    }
                }
            }
        }
        if let Some(rest) = trimmed.strip_prefix("export PATH=") {
            let val = rest.trim().trim_matches('"').trim_matches('\'');
            if let Some(first) = val.split(':').next() {
                if !first.is_empty() && !first.starts_with('$') {
                    let p = PathBuf::from(first);
                    if p.is_dir() && !dirs_out.iter().any(|d| d == &p) {
                        dirs_out.push(p);
                    }
                }
            }
        }
    }
    dirs_out
}

pub(super) fn find_cli_on_path(cmd_name: &str) -> Option<PathBuf> {
    let dirs = current_path_dirs();
    find_cli_in_dirs(cmd_name, &dirs)
}

pub(super) fn config_file_path_for(soft_id: &str, version: Option<&str>) -> Option<PathBuf> {
    let rt = runtime_dir_for(soft_id, version);
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    match soft_id {
        "nginx" => Some(rt.join("conf").join("nginx.conf")),
        "apache" => Some(rt.join("conf").join("httpd.conf")),
        "caddy" => Some(rt.join("Caddyfile")),
        "frankenphp" => Some(rt.join("Caddyfile")),
        "mysql" => Some(rt.join("my.ini")),
        "mariadb" => Some(rt.join("my.ini")),
        "postgresql" => Some(rt.join("data").join("postgresql.conf")),
        "mongodb" => Some(rt.join("mongod.conf")),
        "neo4j" => Some(rt.join("neo4j.conf")),
        "qdrant" => Some(rt.join("config.yaml")),
        "redis" => Some(rt.join("redis.conf")),
        "memcached" => Some(rt.join("memcached.conf")),
        "rabbitmq" => Some(rt.join("rabbitmq.conf")),
        "minio" => Some(rt.join("minio.conf")),
        "rustfs" => Some(rt.join("rustfs.conf")),
        "antigravity" => Some(home.join(".gemini").join("antigravity-cli").join("settings.json")),
        "claude-code" => Some(home.join(".claude").join("settings.json")),
        "codex" => Some(home.join(".codex").join("config.toml")),
        "copilot-cli" => Some(home.join(".copilot").join("mcp-config.json")),
        "kimi" => Some(home.join(".kimi-code").join("config.toml")),
        "opencode" => Some(home.join(".config").join("opencode").join("opencode.json")),
        "git" => Some(home.join(".gitconfig")),
        _ => None,
    }
}

pub(super) fn log_files_for_ver(soft_id: &str, version: Option<&str>) -> Vec<SoftLogFile> {
    let rt = runtime_dir_for(soft_id, version);
    match soft_id {
        "nginx" => vec![
            SoftLogFile {
                name: "error".into(),
                label: "错误日志".into(),
                path: rt.join("logs").join("error.log").to_string_lossy().into_owned(),
            },
            SoftLogFile {
                name: "access".into(),
                label: "访问日志".into(),
                path: rt.join("logs").join("access.log").to_string_lossy().into_owned(),
            },
        ],
        "mysql" | "mariadb" => vec![SoftLogFile {
            name: "error".into(),
            label: "错误日志".into(),
            path: rt.join("error.log").to_string_lossy().into_owned(),
        }],
        "redis" => vec![SoftLogFile {
            name: "main".into(),
            label: "运行日志".into(),
            path: rt.join("redis.log").to_string_lossy().into_owned(),
        }],
        _ => vec![
            SoftLogFile {
                name: "stdout".into(),
                label: "运行日志".into(),
                path: rt.join("stdout.log").to_string_lossy().into_owned(),
            },
            SoftLogFile {
                name: "stderr".into(),
                label: "错误日志".into(),
                path: rt.join("stderr.log").to_string_lossy().into_owned(),
            },
        ],
    }
}


#[cfg(not(windows))]
pub(super) fn service_path() -> Result<std::ffi::OsString, String> {
    std::env::join_paths(xboard_env_bin_dirs().into_iter().chain(current_path_dirs()))
        .map_err(|e| format!("无法设置运行环境: {e}"))
}
