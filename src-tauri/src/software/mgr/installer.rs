use super::*;
use super::config::*;
use super::lifecycle::*;
use super::paths::*;
use super::registry::*;

#[derive(Debug, Clone, Deserialize)]
pub(super) struct CloudSoftVersion {
    version: String,
    url: String,
    #[serde(default, rename = "mirrorUrl")]
    mirror_url: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct CloudSoftVersionsResp {
    #[serde(default)]
    versions: HashMap<String, Vec<CloudSoftVersion>>,
}

pub(super) static CLOUD_VERSIONS_CACHE: LazyLock<
    Mutex<(Option<std::time::Instant>, HashMap<String, Vec<CloudSoftVersion>>)>,
> = LazyLock::new(|| Mutex::new((None, HashMap::new())));

pub(super) fn current_os_param() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "mac"
    }
    #[cfg(target_os = "linux")]
    {
        "linux"
    }
    #[cfg(windows)]
    {
        "win"
    }
}

pub(super) fn current_arch_param() -> &'static str {
    #[cfg(target_arch = "aarch64")]
    {
        "arm64"
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        "x86"
    }
}

fn package_url(def: &ModuleDef, version: &str, raw: &str) -> Option<String> {
    if ai_cli_spec(def.id).is_some() {
        return (def.id != "kimi" || cfg!(windows)).then(|| raw.to_owned());
    }
    let target = platform::current();
    let win = def.versions.iter().find(|v| v.version == version).map(|v| v.url_win);
    if win != Some(raw) && target.accepts(raw) {
        return Some(raw.to_owned());
    }
    if cfg!(target_os = "macos") && matches!(def.id, "mysql" | "java") {
        return candidate_download_urls(def.id, version, "").into_iter()
            .map(|(_, u)| u).find(|u| target.accepts(u));
    }
    target.bundled(def.id, version, win?).filter(|u| target.accepts(u))
}

pub(super) async fn fetch_cloud_soft_versions(force: bool) -> HashMap<String, Vec<CloudSoftVersion>> {
    if !force {
        let guard = CLOUD_VERSIONS_CACHE.lock();
        if let Some(ts) = guard.0 {
            if ts.elapsed() < Duration::from_secs(120) && !guard.1.is_empty() {
                return guard.1.clone();
            }
        }
    }
    let client = match reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(6))
        .user_agent(concat!("Xboard-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
    {
        Ok(c) => c,
        Err(_) => return CLOUD_VERSIONS_CACHE.lock().1.clone(),
    };
    let os_param = current_os_param();
    let arch_param = current_arch_param();
    for base in crate::account::api_bases() {
        let url = format!("{base}/api/cloud/soft-versions?os={os_param}&arch={arch_param}");
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(parsed) = resp.json::<CloudSoftVersionsResp>().await {
                    let mut guard = CLOUD_VERSIONS_CACHE.lock();
                    guard.0 = Some(std::time::Instant::now());
                    if !parsed.versions.is_empty() {
                        guard.1 = parsed.versions.clone();
                    }
                    return guard.1.clone();
                }
            }
        }
    }
    CLOUD_VERSIONS_CACHE.lock().1.clone()
}

// Keep formula names in the native allowlist, never accept shell text from the UI.
fn brew_source(id: &str) -> Option<(&'static str, &'static str)> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let formula = match id {
        "apache" => "httpd",
        "nginx" => "nginx",
        "mariadb" => "mariadb",
        "redis" => "redis",
        "memcached" => "memcached",
        "erlang" => "erlang",
        "php" => "php",
        "python" => "python",
        "git" => "git",
        "perl" => "perl",
        "ruby" => "ruby",
        _ => return None,
    };
    let brew = if cfg!(target_arch = "aarch64") {
        "/opt/homebrew/bin/brew"
    } else {
        "/usr/local/bin/brew"
    };
    Path::new(brew).is_file().then_some((brew, formula))
}

#[tauri::command]
pub async fn soft_install_brew(soft_id: String) -> Result<(), String> {
    let (brew, formula) = brew_source(&soft_id).ok_or("未找到适配的 Homebrew 安装源")?;
    tauri::async_runtime::spawn_blocking(move || {
        let out = sys_cmd(brew).args(["install", formula]).output()
            .map_err(|e| format!("无法运行 Homebrew: {e}"))?;
        if !out.status.success() {
            return Err(format!("Homebrew 安装失败: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(())
    }).await.map_err(|e| format!("安装任务异常: {e}"))?
}

#[tauri::command]
pub async fn soft_list_all() -> Result<Vec<SoftModuleInfo>, String> {
    let cloud_versions = fetch_cloud_soft_versions(false).await;
    tokio::task::spawn_blocking(move || soft_list_all_sync(&cloud_versions))
        .await
        .map_err(|e| format!("读取软件列表失败: {e}"))?
}

pub(super) fn default_auth_for(soft_id: &str) -> Option<(&'static str, &'static str)> {
    match soft_id {
        "minio" => Some(("minioadmin", "minioadmin123")),
        "rustfs" => Some(("rustfsadmin", "rustfsadmin123")),
        "mysql" | "mariadb" => Some(("root", "")),
        "redis" => Some(("", "")),
        "postgresql" => Some(("postgres", "postgres")),
        _ => None,
    }
}

pub(super) fn console_url_for(soft_id: &str) -> Option<&'static str> {
    match soft_id {
        "minio" => Some("http://127.0.0.1:9001"),
        "rustfs" => Some("http://127.0.0.1:9000"),
        "neo4j" => Some("http://127.0.0.1:7474"),
        "qdrant" => Some("http://127.0.0.1:6333/dashboard"),
        "rabbitmq" => Some("http://127.0.0.1:15672"),
        "nginx" => Some("http://127.0.0.1:8080"),
        "caddy" => Some("http://127.0.0.1:8088"),
        "apache" => Some("http://127.0.0.1:8082"),
        "frankenphp" => Some("http://127.0.0.1:8085"),
        "http-serve" => Some("http://127.0.0.1:8089"),
        _ => None,
    }
}

pub(super) fn current_auth_for(soft_id: &str, version: Option<&str>) -> (bool, String, String) {
    let Some((def_u, def_p)) = default_auth_for(soft_id) else {
        return (false, String::new(), String::new());
    };
    let ver_key = version
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(sanitize_ver_key);
    let u = ver_key
        .as_deref()
        .and_then(|vk| get_setting(&format!("soft_user_{soft_id}__{vk}")))
        .or_else(|| get_setting(&format!("soft_user_{soft_id}")))
        .unwrap_or_else(|| def_u.to_string());
    let p = ver_key
        .as_deref()
        .and_then(|vk| get_setting(&format!("soft_pass_{soft_id}__{vk}")))
        .or_else(|| get_setting(&format!("soft_pass_{soft_id}")))
        .unwrap_or_else(|| def_p.to_string());
    (true, u, p)
}

pub(super) fn current_auth(soft_id: &str) -> (bool, String, String) {
    current_auth_for(soft_id, None)
}

pub(super) fn soft_list_all_sync(
    cloud_versions: &HashMap<String, Vec<CloudSoftVersion>>,
) -> Result<Vec<SoftModuleInfo>, String> {
    let path_dirs = current_path_dirs();
    // 并行预热所有本机已装二进制的版本探测，将首次加载耗时从串行 5s+ 压到 ~150ms
    std::thread::scope(|s| {
        for def in MODULES {
            if ai_cli_spec(def.id).is_some() {
                continue;
            }
            let dirs_ref = &path_dirs;
            s.spawn(move || {
                let _ = detect_system_binary_in_dirs(def, dirs_ref);
            });
        }
    });
    let mut out = Vec::with_capacity(MODULES.len());
    for def in MODULES {
        let active_key = format!("soft_active_{}", def.id);
        let active_ver = get_setting(&active_key).filter(|s| !s.trim().is_empty());
        let (mut running, mut pid, mut running_ver) = if def.is_service {
            read_running_state(def.id)
        } else {
            (false, None, None)
        };

        let mut versions = Vec::with_capacity(def.versions.len() + 4);
        let mut first_installed: Option<String> = None;
        let cli_spec = ai_cli_spec(def.id);
        if def.id == "mysql" {
            for loc in super::local_detect::detect_local_mysql_services(&path_dirs) {
                if first_installed.is_none() {
                    first_installed = Some(loc.version_key.clone());
                }
                if loc.running && !running {
                    running = true;
                    pid = loc.pid;
                    running_ver = Some(loc.version_key.clone());
                }
                let is_active = active_ver.as_deref() == Some(loc.version_key.as_str());
                versions.push(SoftVersionInfo {
                    version: loc.version_key,
                    label: loc.label,
                    url: String::new(),
                    installed: true,
                    active: is_active,
                    running: loc.running,
                    pid: loc.pid,
                    port: loc.port,
                    config_path: loc.config_path.map(|p| p.to_string_lossy().into_owned()),
                    auth_user: String::new(),
                    auth_pass: String::new(),
                    install_dir: loc.install_dir.to_string_lossy().into_owned(),
                    bin_path: loc.bin_path.to_string_lossy().into_owned(),
                });
            }
        } else if cli_spec.is_none() {
            if let Some((sys_dir, sys_bin, sys_ver)) = detect_system_binary_in_dirs(def, &path_dirs) {
                let ver_tag = format!("system:{sys_ver}");
                first_installed = Some(ver_tag.clone());
                let is_active = active_ver.as_deref() == Some(ver_tag.as_str());
                let (running, pid) = read_version_running_state(def.id, &ver_tag);
                versions.push(SoftVersionInfo {
                    version: ver_tag.clone(),
                    label: format!("{} {} (本机已有)", def.name, sys_ver),
                    url: String::new(),
                    installed: true,
                    active: is_active,
                    running,
                    pid,
                    port: read_configured_port_for(def.id, Some(&ver_tag), def.default_port),
                    config_path: config_file_path_for(def.id, Some(&ver_tag)).map(|p| p.to_string_lossy().into_owned()),
                    auth_user: String::new(),
                    auth_pass: String::new(),
                    install_dir: sys_dir.to_string_lossy().into_owned(),
                    bin_path: sys_bin.to_string_lossy().into_owned(),
                });
            }
        }
        let effective_versions: Vec<(String, String)> =
            if let Some(cloud_list) = cloud_versions.get(def.id).filter(|l| !l.is_empty()) {
                let mut merged: Vec<(String, String)> = cloud_list
                    .iter()
                    .map(|cv| {
                        let preferred = if platform::current().accepts(&cv.mirror_url) {
                            cv.mirror_url.clone()
                        } else {
                            cv.url.clone()
                        };
                        (cv.version.clone(), preferred)
                    })
                    .collect();
                let no_compatible_source = !merged.iter()
                    .any(|(v, url)| package_url(def, v, url).is_some());
                for bv in def.versions {
                    if !merged.iter().any(|(ver, _)| ver == bv.version) {
                        let d = app_install_dir(def.id, bv.version);
                        if no_compatible_source || find_binary_in_dir(&d, def.bin_name, 3).is_some() {
                            merged.push((bv.version.to_string(), bv.url_win.to_string()));
                        }
                    }
                }
                merged
            } else {
                def.versions
                    .iter()
                    .map(|v| (v.version.to_string(), v.url_win.to_string()))
                    .collect()
            };

        for (ver_str, url_str) in effective_versions {
            let (dir, bin) = if let Some(ref spec) = cli_spec {
                let mut cli_dirs = Vec::new();
                if let Some(prefix) = get_setting(&custom_install_dir_key(def.id, &ver_str)).filter(|p| !p.is_empty()) {
                    let dir = PathBuf::from(prefix);
                    cli_dirs.push(if cfg!(windows) { dir } else { dir.join("bin") });
                }
                #[cfg(not(windows))]
                cli_dirs.extend(xboard_env_bin_dirs());
                cli_dirs.extend(path_dirs.iter().cloned());
                let found = find_cli_in_dirs(spec.cmd, &cli_dirs);
                let d = found
                    .as_ref()
                    .and_then(|p| p.parent())
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| app_install_dir(def.id, &ver_str));
                (d, found)
            } else {
                let d = app_install_dir(def.id, &ver_str);
                let b = find_binary_in_dir(&d, def.bin_name, 3);
                (d, b)
            };
            let installed = bin.is_some();
            let url_str = match package_url(def, &ver_str, &url_str) {
                Some(url) => url,
                None if installed => String::new(),
                None => continue,
            };
            if installed && first_installed.is_none() {
                first_installed = Some(ver_str.clone());
            }
            let (is_ver_running, ver_pid) = if def.is_service && installed {
                read_version_running_state(def.id, &ver_str)
            } else {
                (false, None)
            };
            let ver_port = if def.is_service && installed {
                read_configured_port_for(def.id, Some(&ver_str), def.default_port)
            } else {
                None
            };
            let ver_cfg = if def.has_config && installed {
                config_file_path_for(def.id, Some(&ver_str)).map(|p| p.to_string_lossy().into_owned())
            } else {
                None
            };
            let (_, ver_auth_u, ver_auth_p) = if def.is_service && installed {
                current_auth_for(def.id, Some(&ver_str))
            } else {
                (false, String::new(), String::new())
            };
            let is_active = active_ver.as_deref() == Some(ver_str.as_str());
            versions.push(SoftVersionInfo {
                version: ver_str.clone(),
                label: format!("{}-{}", def.name, ver_str),
                url: url_str,
                installed,
                active: is_active,
                running: is_ver_running,
                pid: ver_pid,
                port: ver_port,
                config_path: ver_cfg,
                auth_user: ver_auth_u,
                auth_pass: ver_auth_p,
                install_dir: dir.to_string_lossy().into_owned(),
                bin_path: bin
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            });
        }

        let real_path_bin = if !def.is_service && cli_spec.is_none() {
            #[cfg(not(windows))]
            let active_search_dirs: Vec<PathBuf> = {
                let mut combined = xboard_env_bin_dirs();
                combined.extend(path_dirs.iter().cloned());
                combined
            };
            #[cfg(windows)]
            let active_search_dirs = path_dirs.clone();
            find_cli_in_dirs(def.bin_name, &active_search_dirs).map(|p| {
                fs::canonicalize(&p)
                    .unwrap_or(p)
                    .to_string_lossy()
                    .to_lowercase()
            })
        } else {
            None
        };

        let mut matched_real: Option<String> = None;
        if let Some(ref real_bin) = real_path_bin {
            for item in &mut versions {
                if !item.installed || item.bin_path.is_empty() {
                    item.active = false;
                    continue;
                }
                let p = PathBuf::from(&item.bin_path);
                let norm = fs::canonicalize(&p)
                    .unwrap_or(p)
                    .to_string_lossy()
                    .to_lowercase();
                if &norm == real_bin {
                    item.active = true;
                    matched_real = Some(item.version.clone());
                } else {
                    item.active = false;
                }
            }
        }

        let effective_active = if matched_real.is_some() {
            matched_real
        } else {
            let fallback = active_ver.filter(|v| versions.iter().any(|item| item.installed && &item.version == v))
                .or(first_installed);
            if let Some(ref eff) = fallback {
                if !versions.iter().any(|v| v.active) {
                    if let Some(item) = versions.iter_mut().find(|v| v.installed && &v.version == eff) {
                        item.active = true;
                    }
                }
            }
            fallback
        };

        let primary_ver = running_ver.as_deref().or(effective_active.as_deref());
        let cfg = config_file_path_for(def.id, primary_ver).map(|p| p.to_string_lossy().into_owned());
        let (supports_auth, auth_user, auth_pass) = current_auth(def.id);
        let module_port = read_configured_port_for(def.id, primary_ver, def.default_port);
        let logs = if def.is_service {
            log_files_for_ver(def.id, primary_ver)
        } else {
            Vec::new()
        };
        out.push(SoftModuleInfo {
            brew_formula: brew_source(def.id).map(|(_, formula)| formula.to_string()),
            id: def.id.to_string(),
            name: def.name.to_string(),
            category: def.category.to_string(),
            description: def.description.to_string(),
            website: def.website.to_string(),
            is_service: def.is_service,
            default_port: module_port,
            running,
            pid,
            active_version: effective_active,
            running_version: running_ver,
            has_config: def.has_config,
            config_path: cfg,
            log_files: logs,
            versions,
            supports_auth,
            auth_user,
            auth_pass,
            console_url: console_url_for(def.id).map(String::from),
        });
    }
    Ok(out)
}

#[cfg(windows)]
pub(super) fn find_7z_bin() -> Option<PathBuf> {
    if let Some(p) = find_cli_on_path("7z.exe") {
        return Some(p);
    }
    for candidate in [
        r"C:\Program Files\7-Zip\7z.exe",
        r"C:\Program Files (x86)\7-Zip\7z.exe",
    ] {
        let p = PathBuf::from(candidate);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

#[cfg(windows)]
pub(super) fn extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dest_dir).map_err(|e| format!("创建解压目录失败: {e}"))?;
    let is_7z = zip_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("7z"))
        .unwrap_or(false);

    // 优先使用 Windows 内置 BSD tar（Win11 23H2+ 原生支持 .zip / .7z / .tar.*）
    let tar_out = sys_cmd("tar")
        .args([
            "-xf",
            &zip_path.to_string_lossy(),
            "-C",
            &dest_dir.to_string_lossy(),
        ])
        .output();
    if let Ok(out) = tar_out {
        if out.status.success() {
            return Ok(());
        }
    }

    // .7z 无法用 PowerShell Expand-Archive 解压，尝试 7-Zip
    if is_7z {
        if let Some(seven_z) = find_7z_bin() {
            let out = sys_cmd(seven_z)
                .args([
                    "x",
                    "-y",
                    &format!("-o{}", dest_dir.to_string_lossy()),
                    &zip_path.to_string_lossy(),
                ])
                .output()
                .map_err(|e| format!("调用 7-Zip 解压失败: {e}"))?;
            if out.status.success() {
                return Ok(());
            }
            return Err(format!(
                "7-Zip 解压失败: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        return Err(
            "当前系统内置 tar 不支持解压 .7z 压缩包，且未检测到 7-Zip，请先安装 7-Zip 后重试"
                .into(),
        );
    }

    // .zip 兜底 PowerShell Expand-Archive
    let ps_cmd = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        zip_path.to_string_lossy().replace('\'', "''"),
        dest_dir.to_string_lossy().replace('\'', "''")
    );
    let out = sys_cmd("powershell")
        .args(["-NoProfile", "-Command", &ps_cmd])
        .output()
        .map_err(|e| format!("调用解压命令失败: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "解压失败: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub(super) fn extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dest_dir).map_err(|e| format!("创建解压目录失败: {e}"))?;
    let name_lower = zip_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut magic = [0u8; 6];
    let magic_len = fs::File::open(zip_path)
        .and_then(|mut f| std::io::Read::read(&mut f, &mut magic))
        .unwrap_or(0);
    let is_gzip = name_lower.ends_with(".tar.gz")
        || name_lower.ends_with(".tgz")
        || (magic_len >= 2 && magic[0] == 0x1f && magic[1] == 0x8b);
    let is_xz = name_lower.ends_with(".tar.xz")
        || (magic_len >= 6 && magic == [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00]);

    let out = if is_gzip {
        std::process::Command::new("tar")
            .args([
                "-xzf",
                &zip_path.to_string_lossy(),
                "-C",
                &dest_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| format!("解压 tar.gz 失败: {e}"))?
    } else if is_xz {
        std::process::Command::new("tar")
            .args([
                "-xJf",
                &zip_path.to_string_lossy(),
                "-C",
                &dest_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| format!("解压 tar.xz 失败: {e}"))?
    } else {
        std::process::Command::new("unzip")
            .args(["-o", &zip_path.to_string_lossy(), "-d", &dest_dir.to_string_lossy()])
            .output()
            .map_err(|e| format!("解压失败: {e}"))?
    };
    if !out.status.success() {
        return Err(format!(
            "解压失败: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn soft_get_install_root() -> String {
    default_install_root().to_string_lossy().to_string()
}

#[tauri::command]
pub fn soft_set_install_root(path: String) -> Result<String, String> {
    let trimmed = path.trim().to_string();
    if !trimmed.is_empty() {
        let p = PathBuf::from(&trimmed);
        fs::create_dir_all(&p).map_err(|e| format!("无法创建安装目录 {}: {e}", p.display()))?;
    }
    set_setting("soft_install_root", &trimmed)?;
    Ok(default_install_root().to_string_lossy().to_string())
}

pub(super) fn candidate_download_urls(soft_id: &str, version: &str, primary_url: &str) -> Vec<(&'static str, String)> {
    let mut list: Vec<(&'static str, String)> = Vec::new();
    #[cfg(target_os = "macos")]
    {
        match soft_id {
            "mysql" => {
                let parts: Vec<&str> = version.split('.').collect();
                let major = parts.first().and_then(|s| s.parse::<u32>().ok()).unwrap_or(8);
                let minor = parts.get(1).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                let patch = parts.get(2).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                let major_minor = format!("{major}.{minor}");

                #[cfg(target_arch = "aarch64")]
                let arch_primary = "arm64";
                #[cfg(not(target_arch = "aarch64"))]
                let arch_primary = "x86_64";

                let mac_tags: Vec<&str> = if major >= 9 {
                    if minor >= 2 {
                        vec!["macos15", "macos14"]
                    } else {
                        vec!["macos14", "macos15"]
                    }
                } else if major == 8 && minor >= 4 {
                    vec!["macos15", "macos14", "macos13"]
                } else if major == 8 {
                    if patch >= 40 {
                        vec!["macos15", "macos14", "macos13", "macos12"]
                    } else if patch >= 33 {
                        vec!["macos13", "macos14", "macos12"]
                    } else if patch >= 28 {
                        vec!["macos12", "macos11", "macos13"]
                    } else {
                        vec!["macos11", "macos12", "macos10.15"]
                    }
                } else {
                    vec!["macos10.15", "macos10.14", "macos10.13", "macos10.12"]
                };

                let arch_for_ver = if major >= 8 { arch_primary } else { "x86_64" };
                let in_china_mirror = (major == 5 && (minor <= 6 || (minor == 7 && patch <= 38)))
                    || (major == 8 && minor == 0 && patch <= 29);

                for tag in &mac_tags {
                    let filename = format!("mysql-{version}-{tag}-{arch_for_ver}.tar.gz");
                    if in_china_mirror {
                        list.push((
                            "华为云镜像 (macOS)",
                            format!("https://repo.huaweicloud.com/mysql/Downloads/MySQL-{major_minor}/{filename}"),
                        ));
                        list.push((
                            "阿里云镜像 (macOS)",
                            format!("https://mirrors.aliyun.com/mysql/MySQL-{major_minor}/{filename}"),
                        ));
                    }
                    list.push((
                        "MySQL 官方源 (macOS)",
                        format!("https://cdn.mysql.com/archives/mysql-{major_minor}/{filename}"),
                    ));
                }
                return list;
            }
            "java" => {
                let major = version.split('.').next().unwrap_or("11").trim();
                #[cfg(target_arch = "aarch64")]
                let arch = "aarch64";
                #[cfg(not(target_arch = "aarch64"))]
                let arch = "x64";
                list.push((
                    "Amazon Corretto (macOS)",
                    format!(
                        "https://corretto.aws/downloads/latest/amazon-corretto-{major}-{arch}-macos-jdk.tar.gz"
                    ),
                ));
                list.push((
                    "Adoptium Temurin (macOS)",
                    format!(
                        "https://api.adoptium.net/v3/binary/latest/{major}/ga/mac/{arch}/jdk/hotspot/normal/eclipse"
                    ),
                ));
                return list;
            }
            "node" => {
                #[cfg(target_arch = "aarch64")]
                let arch = "arm64";
                #[cfg(not(target_arch = "aarch64"))]
                let arch = "x64";
                list.push((
                    "淘宝镜像 (macOS)",
                    format!("https://npmmirror.com/mirrors/node/v{version}/node-v{version}-darwin-{arch}.tar.gz"),
                ));
                list.push((
                    "华为云镜像 (macOS)",
                    format!("https://mirrors.huaweicloud.com/nodejs/v{version}/node-v{version}-darwin-{arch}.tar.gz"),
                ));
                list.push((
                    "官方源 (macOS)",
                    format!("https://nodejs.org/dist/v{version}/node-v{version}-darwin-{arch}.tar.gz"),
                ));
                return list;
            }
            "golang" => {
                #[cfg(target_arch = "aarch64")]
                let arch = "arm64";
                #[cfg(not(target_arch = "aarch64"))]
                let arch = "amd64";
                list.push((
                    "中国镜像 (macOS)",
                    format!("https://golang.google.cn/dl/go{version}.darwin-{arch}.tar.gz"),
                ));
                list.push((
                    "官方源 (macOS)",
                    format!("https://go.dev/dl/go{version}.darwin-{arch}.tar.gz"),
                ));
                return list;
            }
            _ => {}
        }
    }
    if cfg!(target_os = "macos") {
        return vec![("官方源", primary_url.to_owned())];
    }
    match soft_id {
        "mysql" => {
            let parts: Vec<&str> = version.split('.').collect();
            let major_minor = if parts.len() >= 2 {
                format!("{}.{}", parts[0], parts[1])
            } else {
                String::new()
            };
            let major = parts.first().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
            let minor = parts.get(1).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
            let patch = parts.get(2).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
            // 华为云/阿里云/搜狐国内镜像同步到了 8.0.29 / 5.7.38 / 5.6.51 / 5.5.62
            let in_china_mirror = (major == 5 && (minor <= 6 || (minor == 7 && patch <= 38)))
                || (major == 8 && minor == 0 && patch <= 29);

            if primary_url.contains("repo.huaweicloud.com") {
                list.push(("官方源", primary_url.to_string()));
                if !major_minor.is_empty() {
                    list.push((
                        "阿里云镜像",
                        format!("https://mirrors.aliyun.com/mysql/MySQL-{major_minor}/mysql-{version}-winx64.zip"),
                    ));
                    list.push((
                        "备用源",
                        format!("https://cdn.mysql.com/archives/mysql-{major_minor}/mysql-{version}-winx64.zip"),
                    ));
                }
                return list;
            }
            if in_china_mirror && !major_minor.is_empty() {
                list.push((
                    "华为云镜像",
                    format!(
                        "https://repo.huaweicloud.com/mysql/Downloads/MySQL-{major_minor}/mysql-{version}-winx64.zip"
                    ),
                ));
                list.push((
                    "阿里云镜像",
                    format!(
                        "https://mirrors.aliyun.com/mysql/MySQL-{major_minor}/mysql-{version}-winx64.zip"
                    ),
                ));
            }
        }
        "postgresql" => {
            // 优先直接走数据库/官方高速直链（与 FlyEnv 一致，避免免费公共 gh-proxy 限速）；
            // 仅当主链接不可用时再兜底国内 GitHub 镜像
            list.push(("官方源", primary_url.to_string()));
            let tag = if version.matches('.').count() == 1 {
                format!("{version}.0")
            } else {
                version.to_string()
            };
            let gh_url = format!(
                "https://github.com/theseus-rs/postgresql-binaries/releases/download/{tag}/postgresql-{tag}-x86_64-pc-windows-msvc.tar.gz"
            );
            list.push(("备用源 1", format!("https://ghfast.top/{gh_url}")));
            list.push(("备用源 2", format!("https://gh-proxy.com/{gh_url}")));
            return list;
        }
        "mariadb" => {
            list.push((
                "清华镜像",
                format!(
                    "https://mirrors.tuna.tsinghua.edu.cn/mariadb/mariadb-{version}/winx64-packages/mariadb-{version}-winx64.zip"
                ),
            ));
            list.push((
                "阿里云镜像",
                format!(
                    "https://mirrors.aliyun.com/mariadb/mariadb-{version}/winx64-packages/mariadb-{version}-winx64.zip"
                ),
            ));
        }
        "node" => {
            if let Some(rest) = primary_url.strip_prefix("https://nodejs.org/dist/") {
                list.push(("淘宝镜像", format!("https://npmmirror.com/mirrors/node/{rest}")));
                list.push(("华为云镜像", format!("https://mirrors.huaweicloud.com/nodejs/{rest}")));
            }
        }
        "python" => {
            if let Some(rest) = primary_url.strip_prefix("https://www.python.org/ftp/python/") {
                list.push(("华为云镜像", format!("https://mirrors.huaweicloud.com/python/{rest}")));
                list.push(("淘宝镜像", format!("https://npmmirror.com/mirrors/python/{rest}")));
            }
        }
        "golang" => {
            if let Some(rest) = primary_url.strip_prefix("https://go.dev/dl/") {
                list.push(("Go 国内源", format!("https://golang.google.cn/dl/{rest}")));
                list.push(("阿里云镜像", format!("https://mirrors.aliyun.com/golang/{rest}")));
            }
        }
        "tomcat" => {
            if let Some(rest) = primary_url.strip_prefix("https://archive.apache.org/dist/tomcat/") {
                list.push(("华为云镜像", format!("https://mirrors.huaweicloud.com/apache/tomcat/{rest}")));
                list.push(("阿里云镜像", format!("https://mirrors.aliyun.com/apache/tomcat/{rest}")));
            }
        }
        "java" => {
            // 主链为阿里云上海 OSS (Alibaba Dragonwell OpenJDK，国内满速直连)，失败时兜底 Microsoft OpenJDK / Azul CDN
            list.push(("官方源", primary_url.to_string()));
            let major = version.split('.').next().unwrap_or("");
            match major {
                "25" => list.push(("备用源", "https://aka.ms/download-jdk/microsoft-jdk-25-windows-x64.zip".to_string())),
                "21" => list.push(("备用源", "https://aka.ms/download-jdk/microsoft-jdk-21-windows-x64.zip".to_string())),
                "17" => list.push(("备用源", "https://aka.ms/download-jdk/microsoft-jdk-17-windows-x64.zip".to_string())),
                "11" => list.push(("备用源", "https://aka.ms/download-jdk/microsoft-jdk-11-windows-x64.zip".to_string())),
                "8" => list.push(("备用源", "https://cdn.azul.com/zulu/bin/zulu8.98.0.201-ca-jdk8.0.514-win_x64.zip".to_string())),
                _ => {}
            }
            return list;
        }
        "rustfs" => {
            #[cfg(target_os = "macos")]
            {
                list.push(("官方源", primary_url.to_string()));
                #[cfg(target_arch = "aarch64")]
                {
                    let gh_ver = format!(
                        "https://github.com/rustfs/rustfs/releases/download/{version}/rustfs-macos-aarch64-v{version}.zip"
                    );
                    list.push(("国内加速源 1", format!("https://gh-proxy.com/{gh_ver}")));
                    list.push(("国内加速源 2", format!("https://ghfast.top/{gh_ver}")));
                    list.push(("备用源", gh_ver));
                }
                return list;
            }
            #[cfg(not(target_os = "macos"))]
            if primary_url.starts_with("https://github.com/") {
                list.push(("国内加速源 1", format!("https://gh-proxy.com/{primary_url}")));
                list.push(("国内加速源 2", format!("https://ghfast.top/{primary_url}")));
                list.push(("国内加速源 3", format!("https://cdn.gh-proxy.org/{primary_url}")));
            }
        }
        "redis" => {
            if primary_url.starts_with("https://gitee.com/") {
                list.push(("Gitee 镜像", primary_url.to_string()));
                if let Some(rest) = primary_url.strip_prefix("https://gitee.com/") {
                    let gh = format!("https://github.com/{rest}");
                    list.push(("国内加速源 1", format!("https://gh-proxy.com/{gh}")));
                    list.push(("国内加速源 2", format!("https://ghfast.top/{gh}")));
                    list.push(("国内加速源 3", format!("https://cdn.gh-proxy.org/{gh}")));
                    list.push(("官方源", gh));
                }
                return list;
            }
            if primary_url.starts_with("https://github.com/") {
                list.push(("国内加速源 1", format!("https://gh-proxy.com/{primary_url}")));
                list.push(("国内加速源 2", format!("https://ghfast.top/{primary_url}")));
                list.push(("国内加速源 3", format!("https://cdn.gh-proxy.org/{primary_url}")));
            }
        }
        _ => {
            if primary_url.starts_with("https://github.com/") {
                list.push(("国内加速源 1", format!("https://gh-proxy.com/{primary_url}")));
                list.push(("国内加速源 2", format!("https://ghfast.top/{primary_url}")));
                list.push(("国内加速源 3", format!("https://cdn.gh-proxy.org/{primary_url}")));
            }
        }
    }
    list.push(("官方源", primary_url.to_string()));
    list
}

pub(super) fn parse_content_range_total(val: &str) -> Option<u64> {
    // e.g. "bytes 0-0/274123456"
    let total_str = val.rsplit('/').next()?.trim();
    if total_str == "*" {
        return None;
    }
    total_str.parse::<u64>().ok()
}

pub(super) fn write_at_offset(file: &fs::File, mut offset: u64, mut data: &[u8]) -> std::io::Result<()> {
    while !data.is_empty() {
        #[cfg(windows)]
        let n = {
            use std::os::windows::fs::FileExt;
            file.seek_write(data, offset)?
        };
        #[cfg(unix)]
        let n = {
            use std::os::unix::fs::FileExt;
            file.write_at(data, offset)?
        };
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "failed to write chunk bytes",
            ));
        }
        offset += n as u64;
        data = &data[n..];
    }
    Ok(())
}

pub(super) fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1024.0 * 1024.0 {
        format!("{:.1} MB/s", bytes_per_sec / (1024.0 * 1024.0))
    } else if bytes_per_sec >= 1024.0 {
        format!("{:.0} KB/s", bytes_per_sec / 1024.0)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

pub(super) struct ProbedSource {
    #[allow(dead_code)]
    label: &'static str,
    final_url: String,
    total: u64,
    supports_range: bool,
}

pub(super) async fn probe_download_source(
    client: &reqwest::Client,
    candidates: &[(&'static str, String)],
    cancel_token: &Arc<CancelToken>,
) -> Result<Option<ProbedSource>, String> {
    let mut last_err = String::new();
    for (label, cand_url) in candidates.iter() {
        let probe_timeout = if *label == "官方源" || *label == "自定义镜像" {
            Duration::from_secs(20)
        } else {
            Duration::from_secs(8)
        };
        let req = client
            .get(cand_url)
            .header(reqwest::header::RANGE, "bytes=0-0")
            .timeout(probe_timeout);
        let res = tokio::select! {
            _ = cancel_token.wait_cancelled() => return Ok(None),
            r = req.send() => r,
        };
        match res {
            Ok(resp) => {
                let status = resp.status();
                // 避免镜像站返回 HTML 错误页被误判为成功
                let is_html = resp
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .map(|s| s.to_ascii_lowercase().contains("text/html"))
                    .unwrap_or(false);
                if is_html {
                    last_err = format!("{label} 返回了网页而非安装包");
                    continue;
                }
                if status == reqwest::StatusCode::PARTIAL_CONTENT {
                    let total = resp
                        .headers()
                        .get(reqwest::header::CONTENT_RANGE)
                        .and_then(|v| v.to_str().ok())
                        .and_then(parse_content_range_total)
                        .unwrap_or(0);
                    let final_url = resp.url().to_string();
                    return Ok(Some(ProbedSource {
                        label,
                        final_url,
                        total,
                        supports_range: total > 0,
                    }));
                }
                if status.is_success() {
                    let total = resp.content_length().unwrap_or(0);
                    let supports_range = total > 0
                        && resp
                            .headers()
                            .get(reqwest::header::ACCEPT_RANGES)
                            .and_then(|v| v.to_str().ok())
                            .map(|s| s.eq_ignore_ascii_case("bytes"))
                            .unwrap_or(false);
                    let final_url = resp.url().to_string();
                    return Ok(Some(ProbedSource {
                        label,
                        final_url,
                        total,
                        supports_range,
                    }));
                }
                last_err = format!("{label} 返回 HTTP {}", status.as_u16());
            }
            Err(e) => {
                last_err = format!("{label} 连接失败: {e}");
            }
        }
    }
    Err(if last_err.is_empty() {
        "所有下载源均不可用".into()
    } else {
        last_err
    })
}

pub(super) async fn download_parallel_chunks(
    app: &AppHandle,
    client: &reqwest::Client,
    soft_id: &str,
    version: &str,
    source: &ProbedSource,
    tmp_file: &Path,
    cancel_token: &Arc<CancelToken>,
) -> Result<bool, String> {
    use std::sync::atomic::{AtomicU64, Ordering};

    const CONCURRENCY: u64 = 4;
    let total = source.total;
    let file = fs::File::create(tmp_file).map_err(|e| format!("创建临时文件失败: {e}"))?;
    file.set_len(total)
        .map_err(|e| format!("预分配磁盘空间失败: {e}"))?;
    let shared_file = Arc::new(file);
    let downloaded = Arc::new(AtomicU64::new(0));

    let chunk_size = total.div_ceil(CONCURRENCY);
    let mut join_set: tokio::task::JoinSet<Result<(), String>> = tokio::task::JoinSet::new();

    for idx in 0..CONCURRENCY {
        let start = idx * chunk_size;
        if start >= total {
            break;
        }
        let end = ((idx + 1) * chunk_size - 1).min(total - 1);
        let client_c = client.clone();
        let url_c = source.final_url.clone();
        let file_c = Arc::clone(&shared_file);
        let dl_c = Arc::clone(&downloaded);
        let cancel_c = Arc::clone(cancel_token);

        join_set.spawn(async move {
            let mut cursor = start;
            let mut attempt = 0u8;
            while cursor <= end {
                let range_header = format!("bytes={cursor}-{end}");
                let resp = tokio::select! {
                    _ = cancel_c.wait_cancelled() => return Ok(()),
                    r = client_c
                        .get(&url_c)
                        .header(reqwest::header::RANGE, &range_header)
                        .send() => r,
                };
                let resp = match resp {
                    Ok(r) if r.status().is_success() => r,
                    Ok(r) => {
                        attempt += 1;
                        if attempt > 2 {
                            return Err(format!("分片 {idx} 返回 HTTP {}", r.status().as_u16()));
                        }
                        tokio::time::sleep(Duration::from_millis(600)).await;
                        continue;
                    }
                    Err(e) => {
                        attempt += 1;
                        if attempt > 2 {
                            return Err(format!("分片 {idx} 下载失败: {e}"));
                        }
                        tokio::time::sleep(Duration::from_millis(600)).await;
                        continue;
                    }
                };
                let mut stream = resp.bytes_stream();
                let mut chunk_err = false;
                let mut write_buf: Vec<u8> = Vec::with_capacity(256 * 1024);
                let mut buf_start = cursor;
                loop {
                    let next = tokio::select! {
                        _ = cancel_c.wait_cancelled() => return Ok(()),
                        c = stream.next() => c,
                    };
                    let Some(item) = next else {
                        break;
                    };
                    match item {
                        Ok(bytes) => {
                            let remain = (end - cursor + 1) as usize;
                            let take = bytes.len().min(remain);
                            if take > 0 {
                                write_buf.extend_from_slice(&bytes[..take]);
                                cursor += take as u64;
                                dl_c.fetch_add(take as u64, Ordering::Relaxed);
                                if write_buf.len() >= 256 * 1024 || cursor > end {
                                    let flush_data = std::mem::replace(
                                        &mut write_buf,
                                        Vec::with_capacity(256 * 1024),
                                    );
                                    let off = buf_start;
                                    buf_start = cursor;
                                    let f = Arc::clone(&file_c);
                                    tokio::task::spawn_blocking(move || {
                                        write_at_offset(&f, off, &flush_data)
                                    })
                                    .await
                                    .map_err(|e| format!("写入线程异常: {e}"))?
                                    .map_err(|e| format!("写入文件失败: {e}"))?;
                                }
                            }
                            if cursor > end {
                                break;
                            }
                        }
                        Err(e) => {
                            if !write_buf.is_empty() {
                                let flush_data = std::mem::take(&mut write_buf);
                                let off = buf_start;
                                let f = Arc::clone(&file_c);
                                let _ = tokio::task::spawn_blocking(move || {
                                    write_at_offset(&f, off, &flush_data)
                                })
                                .await;
                            }
                            attempt += 1;
                            if attempt > 2 {
                                return Err(format!("分片 {idx} 中断: {e}"));
                            }
                            chunk_err = true;
                            tokio::time::sleep(Duration::from_millis(600)).await;
                            break;
                        }
                    }
                }
                if !write_buf.is_empty() {
                    let flush_data = std::mem::take(&mut write_buf);
                    let off = buf_start;
                    let f = Arc::clone(&file_c);
                    tokio::task::spawn_blocking(move || write_at_offset(&f, off, &flush_data))
                        .await
                        .map_err(|e| format!("写入线程异常: {e}"))?
                        .map_err(|e| format!("写入文件失败: {e}"))?;
                }
                if !chunk_err && cursor <= end {
                    attempt += 1;
                    if attempt > 2 {
                        return Err(format!("分片 {idx} 数据不完整"));
                    }
                }
            }
            Ok(())
        });
    }

    let started = std::time::Instant::now();
    let mut ticker = tokio::time::interval(Duration::from_millis(500));
    let mb_total = total as f64 / (1024.0 * 1024.0);

    loop {
        tokio::select! {
            _ = cancel_token.wait_cancelled() => {
                join_set.abort_all();
                while join_set.join_next().await.is_some() {}
                drop(shared_file);
                let _ = fs::remove_file(tmp_file);
                return Ok(false);
            }
            _ = ticker.tick() => {
                let cur = downloaded.load(Ordering::Relaxed).min(total);
                let elapsed = started.elapsed().as_secs_f64().max(0.2);
                let speed = cur as f64 / elapsed;
                let pct = ((cur * 85) / total).clamp(2, 85) as u8;
                let mb_done = cur as f64 / (1024.0 * 1024.0);
                let speed_txt = format_speed(speed);
                emit_progress(
                    app,
                    SoftInstallProgress {
                        soft_id: soft_id.to_string(),
                        version: version.to_string(),
                        stage: "downloading".into(),
                        percent: pct,
                        done: false,
                        success: false,
                        message: format!("正在下载 {mb_done:.1} / {mb_total:.1} MB · {speed_txt}"),
                    },
                );
            }
            joined = join_set.join_next() => {
                match joined {
                    Some(Ok(Ok(()))) => {}
                    Some(Ok(Err(e))) => {
                        join_set.abort_all();
                        while join_set.join_next().await.is_some() {}
                        drop(shared_file);
                        let _ = fs::remove_file(tmp_file);
                        return Err(e);
                    }
                    Some(Err(e)) => {
                        join_set.abort_all();
                        while join_set.join_next().await.is_some() {}
                        drop(shared_file);
                        let _ = fs::remove_file(tmp_file);
                        return Err(format!("下载任务异常: {e}"));
                    }
                    None => break,
                }
            }
        }
    }

    drop(shared_file);
    Ok(true)
}

#[tauri::command]
pub async fn soft_install(
    app: AppHandle,
    soft_id: String,
    version: String,
    install_dir: Option<String>,
) -> Result<(), String> {
    let def = find_module(&soft_id)?;
    let custom_dir = install_dir
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(ref d) = custom_dir {
        let p = PathBuf::from(d);
        if p.parent().is_none() {
            return Err("安装路径不能直接为磁盘根目录，请选择子目录".into());
        }
    }
    if let Some(spec) = ai_cli_spec(&soft_id) {
        if !cfg!(windows) && soft_id == "kimi" {
            return Err("当前系统请通过 Kimi 官网安装".into());
        }
        let npm_pkg = spec
            .install_ps
            .strip_prefix("npm install -g ")
            .map(|s| s.trim().to_string());
        if let (Some(_), Some(ref d)) = (&npm_pkg, &custom_dir) {
            let _ = fs::create_dir_all(d);
            let _ = set_setting(&custom_install_dir_key(&soft_id, &version), d);
        }
        let display_cmd = match (&npm_pkg, &custom_dir) {
            (Some(pkg), Some(d)) => format!("npm install -g {pkg} --prefix {d}"),
            _ => spec.install_ps.to_string(),
        };
        emit_progress(
            &app,
            SoftInstallProgress {
                soft_id: soft_id.clone(),
                version: version.clone(),
                stage: "downloading".into(),
                percent: 25,
                done: false,
                success: false,
                message: format!("正在执行安装命令：{display_cmd}"),
            },
        );
        let fallback_script = spec.install_ps.to_string();
        let prefix_dir = custom_dir.clone();
        let res = tokio::task::spawn_blocking(move || {
            let out = if let Some(pkg) = npm_pkg {
                let mut args = vec!["install".to_string(), "-g".to_string(), pkg];
                if let Some(d) = prefix_dir {
                    args.push("--prefix".to_string());
                    args.push(d);
                }
                #[cfg(windows)]
                let mut cmd = sys_cmd("npm.cmd");
                #[cfg(not(windows))]
                let mut cmd = std::process::Command::new("npm");
                #[cfg(not(windows))]
                cmd.env("PATH", service_path()?);
                cmd.args(&args)
                    .output()
                    .map_err(|e| format!("执行 npm 安装失败: {e}"))?
            } else {
                #[cfg(windows)]
                {
                    sys_cmd("powershell")
                        .args(["-NoProfile", "-Command", &fallback_script])
                        .output()
                        .map_err(|e| format!("执行安装命令失败: {e}"))?
                }
                #[cfg(not(windows))]
                {
                    std::process::Command::new("sh")
                        .args(["-lc", &fallback_script])
                        .output()
                        .map_err(|e| format!("执行安装命令失败: {e}"))?
                }
            };
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Err(if !stderr.is_empty() { stderr } else { stdout });
            }
            Ok(())
        })
        .await
        .map_err(|e| format!("安装任务异常: {e}"))?;

        if let Err(err) = res {
            emit_progress(
                &app,
                SoftInstallProgress {
                    soft_id: soft_id.clone(),
                    version: version.clone(),
                    stage: "error".into(),
                    percent: 0,
                    done: true,
                    success: false,
                    message: err.clone(),
                },
            );
            return Err(format!("安装 {} 失败: {err}", def.name));
        }

        emit_progress(
            &app,
            SoftInstallProgress {
                soft_id,
                version: version.clone(),
                stage: "done".into(),
                percent: 100,
                done: true,
                success: true,
                message: format!("{} 安装完成", def.name),
            },
        );
        return Ok(());
    }
    let cloud_versions = fetch_cloud_soft_versions(false).await;
    let cloud_hit = cloud_versions
        .get(&soft_id)
        .and_then(|list| list.iter().find(|v| v.version == version))
        .cloned();
    let (raw_url, custom_mirror) = if let Some(cv) = cloud_hit {
        let m = cv.mirror_url.trim().to_string();
        (cv.url, if m.is_empty() { None } else { Some(m) })
    } else {
        let ver_def = def
            .versions
            .iter()
            .find(|v| v.version == version)
            .ok_or_else(|| format!("未找到 {} 版本 {}", def.name, version))?;
        (ver_def.url_win.to_string(), None)
    };
    let url = package_url(def, &version, &raw_url)
        .or_else(|| custom_mirror.clone().filter(|u| platform::current().accepts(u)))
        .ok_or_else(|| format!("{} {} 暂无当前系统适配包，请从官网安装后刷新", def.name, version))?;
    let install_dir = if let Some(ref d) = custom_dir {
        PathBuf::from(d)
    } else {
        app_install_dir(&soft_id, &version)
    };
    let cache = cache_dir();
    fs::create_dir_all(&cache).map_err(|e| format!("创建缓存目录失败: {e}"))?;

    let cancel_key = format!("{soft_id}::{version}");
    let cancel_token = Arc::new(CancelToken::new());
    INSTALL_CANCEL_MAP
        .lock()
        .insert(cancel_key.clone(), Arc::clone(&cancel_token));
    let _cancel_guard = CancelGuard(cancel_key);

    emit_progress(
        &app,
        SoftInstallProgress {
            soft_id: soft_id.clone(),
            version: version.clone(),
            stage: "downloading".into(),
            percent: 2,
            done: false,
            success: false,
            message: format!("开始下载 {} {}", def.name, version),
        },
    );

    // 使用 HTTP/1.1 避免 reqwest h2 默认 64KB 流窗口在高延迟海外链路上把单连接锁死在 ~300KB/s，
    // 让每个并发连接拥有独立 TCP 拥塞窗口（与 FlyEnv 的 Node axios / curl 行为一致）
    let client = reqwest::Client::builder()
        .http1_only()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(1800))
        .pool_max_idle_per_host(12)
        .tcp_nodelay(true)
        .redirect(reqwest::redirect::Policy::limited(10))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| format!("初始化下载客户端失败: {e}"))?;

    let mut candidates = candidate_download_urls(&soft_id, &version, &url);
    if !candidates.iter().any(|(_, u)| u == &url) {
        candidates.insert(0, ("指定源", url));
    }
    if let Some(m) = custom_mirror {
        candidates.insert(0, ("自定义镜像", m));
    }
    candidates.retain(|(_, u)| platform::current().accepts(u));
    emit_progress(
        &app,
        SoftInstallProgress {
            soft_id: soft_id.clone(),
            version: version.clone(),
            stage: "downloading".into(),
            percent: 2,
            done: false,
            success: false,
            message: format!("正在连接下载 {} {}...", def.name, version),
        },
    );

    let probed = match probe_download_source(&client, &candidates, &cancel_token).await {
        Ok(Some(p)) => p,
        Ok(None) => {
            emit_progress(
                &app,
                SoftInstallProgress {
                    soft_id: soft_id.clone(),
                    version: version.clone(),
                    stage: "cancelled".into(),
                    percent: 0,
                    done: true,
                    success: false,
                    message: "已取消下载".into(),
                },
            );
            return Ok(());
        }
        Err(e) => {
            let msg = format!("下载失败: {e}");
            emit_progress(
                &app,
                SoftInstallProgress {
                    soft_id: soft_id.clone(),
                    version: version.clone(),
                    stage: "error".into(),
                    percent: 0,
                    done: true,
                    success: false,
                    message: msg.clone(),
                },
            );
            return Err(msg);
        }
    };

    // 按实际命中的下载源后缀决定缓存文件名（如 PostgreSQL 国内源为 .tar.gz，官方源为 .zip）
    let probed_url_path = probed
        .final_url
        .split('?')
        .next()
        .unwrap_or(&probed.final_url)
        .to_ascii_lowercase();
    let ext = if def.single_exe {
        if cfg!(windows) { "exe" } else { "bin" }
    } else if probed_url_path.ends_with(".7z") {
        "7z"
    } else if probed_url_path.ends_with(".tar.gz") || probed_url_path.ends_with(".tgz") {
        "tar.gz"
    } else if probed_url_path.ends_with(".tar.xz") {
        "tar.xz"
    } else {
        "zip"
    };
    let tmp_file = cache.join(format!("{}-{}-{soft_id}-{version}.{ext}.part", std::env::consts::OS, std::env::consts::ARCH));
    let final_file = cache.join(format!("{}-{}-{soft_id}-{version}.{ext}", std::env::consts::OS, std::env::consts::ARCH));

    // 若本地已有完整缓存包，直接跳过下载进入解压
    let cache_hit = probed.total > 0
        && fs::metadata(&final_file)
            .map(|m| m.len() == probed.total)
            .unwrap_or(false);

    if !cache_hit {
        let lower_final = probed.final_url.to_ascii_lowercase();
        let avoid_parallel = lower_final.contains("cdn.mysql.com")
            || lower_final.contains("downloads.mysql.com")
            || lower_final.contains("archive.apache.org");
        let mut need_single_stream = !probed.supports_range || probed.total < 4 * 1024 * 1024 || avoid_parallel;

        if !need_single_stream {
            match download_parallel_chunks(
                &app,
                &client,
                &soft_id,
                &version,
                &probed,
                &tmp_file,
                &cancel_token,
            )
            .await
            {
                Ok(true) => {}
                Ok(false) => {
                    emit_progress(
                        &app,
                        SoftInstallProgress {
                            soft_id: soft_id.clone(),
                            version: version.clone(),
                            stage: "cancelled".into(),
                            percent: 0,
                            done: true,
                            success: false,
                            message: "已取消下载".into(),
                        },
                    );
                    return Ok(());
                }
                Err(e) => {
                    if e.contains("429") || e.contains("403") || e.contains("503") {
                        let _ = fs::remove_file(&tmp_file);
                        need_single_stream = true;
                        emit_progress(
                            &app,
                            SoftInstallProgress {
                                soft_id: soft_id.clone(),
                                version: version.clone(),
                                stage: "downloading".into(),
                                percent: 4,
                                done: false,
                                success: false,
                                message: "源站限制并发分片，自动切换单连接下载...".into(),
                            },
                        );
                    } else {
                        let msg = format!("下载中断: {e}");
                        emit_progress(
                            &app,
                            SoftInstallProgress {
                                soft_id: soft_id.clone(),
                                version: version.clone(),
                                stage: "error".into(),
                                percent: 0,
                                done: true,
                                success: false,
                                message: msg.clone(),
                            },
                        );
                        return Err(msg);
                    }
                }
            }
        }
        if need_single_stream {
            // 单流下载兜底（小文件、不支持 Range 或限流并发分片的源）
            let resp = tokio::select! {
                _ = cancel_token.wait_cancelled() => {
                    emit_progress(
                        &app,
                        SoftInstallProgress {
                            soft_id: soft_id.clone(),
                            version: version.clone(),
                            stage: "cancelled".into(),
                            percent: 0,
                            done: true,
                            success: false,
                            message: "已取消下载".into(),
                        },
                    );
                    return Ok(());
                }
                res = client.get(&probed.final_url).send() => {
                    res.map_err(|e| {
                        let msg = format!("下载失败: {e}");
                        emit_progress(
                            &app,
                            SoftInstallProgress {
                                soft_id: soft_id.clone(),
                                version: version.clone(),
                                stage: "error".into(),
                                percent: 0,
                                done: true,
                                success: false,
                                message: msg.clone(),
                            },
                        );
                        msg
                    })?
                }
            };
            if !resp.status().is_success() {
                let msg = format!("下载服务器返回 HTTP {}", resp.status().as_u16());
                emit_progress(
                    &app,
                    SoftInstallProgress {
                        soft_id: soft_id.clone(),
                        version: version.clone(),
                        stage: "error".into(),
                        percent: 0,
                        done: true,
                        success: false,
                        message: msg.clone(),
                    },
                );
                return Err(msg);
            }
            let total = resp.content_length().unwrap_or(probed.total);
            let mut file =
                fs::File::create(&tmp_file).map_err(|e| format!("创建临时文件失败: {e}"))?;
            let mut stream = resp.bytes_stream();
            let mut downloaded: u64 = 0;
            let mut last_bytes: u64 = 0;
            let mut last_tick = std::time::Instant::now();
            let mut last_pct: u8 = 2;

            loop {
                let next_chunk = tokio::select! {
                    _ = cancel_token.wait_cancelled() => {
                        drop(file);
                        let _ = fs::remove_file(&tmp_file);
                        emit_progress(
                            &app,
                            SoftInstallProgress {
                                soft_id: soft_id.clone(),
                                version: version.clone(),
                                stage: "cancelled".into(),
                                percent: 0,
                                done: true,
                                success: false,
                                message: "已取消下载".into(),
                            },
                        );
                        return Ok(());
                    }
                    c = stream.next() => c,
                };
                let Some(chunk) = next_chunk else {
                    break;
                };
                let bytes = match chunk {
                    Ok(b) => b,
                    Err(e) => {
                        drop(file);
                        let _ = fs::remove_file(&tmp_file);
                        let msg = format!("下载中断: {e}");
                        emit_progress(
                            &app,
                            SoftInstallProgress {
                                soft_id: soft_id.clone(),
                                version: version.clone(),
                                stage: "error".into(),
                                percent: last_pct,
                                done: true,
                                success: false,
                                message: msg.clone(),
                            },
                        );
                        return Err(msg);
                    }
                };
                file.write_all(&bytes)
                    .map_err(|e| format!("写入文件失败: {e}"))?;
                downloaded += bytes.len() as u64;
                let now = std::time::Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f64();
                let pct = if total > 0 {
                    ((downloaded * 85) / total).min(85) as u8
                } else {
                    ((last_pct as u64 + 1).min(80)) as u8
                };
                if dt >= 0.35 || pct >= last_pct + 2 || (total > 0 && downloaded == total) {
                    let speed = (downloaded.saturating_sub(last_bytes)) as f64 / dt.max(0.1);
                    last_bytes = downloaded;
                    last_tick = now;
                    last_pct = pct;
                    let mb_done = downloaded as f64 / (1024.0 * 1024.0);
                    let speed_txt = format_speed(speed);
                    let msg = if total > 0 {
                        let mb_total = total as f64 / (1024.0 * 1024.0);
                        format!("正在下载 {mb_done:.1} / {mb_total:.1} MB · {speed_txt}")
                    } else {
                        format!("正在下载 {mb_done:.1} MB · {speed_txt}")
                    };
                    emit_progress(
                        &app,
                        SoftInstallProgress {
                            soft_id: soft_id.clone(),
                            version: version.clone(),
                            stage: "downloading".into(),
                            percent: pct,
                            done: false,
                            success: false,
                            message: msg,
                        },
                    );
                }
            }
            drop(file);
        }
        let _ = fs::remove_file(&final_file);
        fs::rename(&tmp_file, &final_file).map_err(|e| format!("保存下载文件失败: {e}"))?;
    }

    emit_progress(
        &app,
        SoftInstallProgress {
            soft_id: soft_id.clone(),
            version: version.clone(),
            stage: "extracting".into(),
            percent: 90,
            done: false,
            success: false,
            message: "正在解压安装...".into(),
        },
    );

    if install_dir.exists() && fs::read_dir(&install_dir)
        .map_err(|e| format!("读取安装目录失败: {e}"))?.next().is_some() {
        return Err("安装目录非空，请选择空目录以免覆盖已有文件".into());
    }
    fs::create_dir_all(&install_dir).map_err(|e| format!("创建安装目录失败: {e}"))?;

    let extract_res = if def.single_exe {
        fs::copy(&final_file, install_dir.join(effective_bin_name(def.bin_name)))
            .map(|_| ())
            .map_err(|e| format!("复制程序文件失败: {e}"))
    } else {
        let zip_clone = final_file.clone();
        let dir_clone = install_dir.clone();
        tokio::task::spawn_blocking(move || extract_zip(&zip_clone, &dir_clone))
            .await
            .map_err(|e| format!("解压任务异常: {e}"))?
    };

    if let Err(err) = extract_res {
        let _ = fs::remove_dir_all(&install_dir);
        emit_progress(
            &app,
            SoftInstallProgress {
                soft_id: soft_id.clone(),
                version: version.clone(),
                stage: "error".into(),
                percent: 0,
                done: true,
                success: false,
                message: err.clone(),
            },
        );
        return Err(err);
    }

    let bin = find_binary_in_dir(&install_dir, def.bin_name, 3);
    if bin.is_none() {
        let _ = fs::remove_dir_all(&install_dir);
        let msg = format!("解压完成但未找到可执行文件 {}", effective_bin_name(def.bin_name));
        emit_progress(
            &app,
            SoftInstallProgress {
                soft_id: soft_id.clone(),
                version: version.clone(),
                stage: "error".into(),
                percent: 0,
                done: true,
                success: false,
                message: msg.clone(),
            },
        );
        return Err(msg);
    }

    #[cfg(unix)]
    if let Some(ref bin_path) = bin {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(bin_path) {
            let mut perms = meta.permissions();
            perms.set_mode(perms.mode() | 0o755);
            let _ = fs::set_permissions(bin_path, perms);
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("xattr")
                .args(["-d", "com.apple.quarantine"])
                .arg(bin_path)
                .output();
        }
    }

    if let Some(ref d) = custom_dir {
        set_setting(&custom_install_dir_key(&soft_id, &version), d)?;
    }
    if def.is_service {
        let _ = ensure_runtime_files_for(&soft_id, Some(&version), bin.as_deref());
        let active_key = format!("soft_active_{soft_id}");
        if get_setting(&active_key).unwrap_or_default().trim().is_empty() {
            let _ = set_setting(&active_key, &version);
        }
    } else if let Some(ref bin_path) = bin {
        let active_key = format!("soft_active_{soft_id}");
        let cur_active = get_setting(&active_key).unwrap_or_default();
        let cur_valid = if cur_active.trim().is_empty() {
            false
        } else if cur_active.starts_with("system:") {
            true
        } else {
            find_binary_in_dir(&app_install_dir(&soft_id, &cur_active), def.bin_name, 3).is_some()
        };
        if !cur_valid {
            let _ = set_setting(&active_key, &version);
            if let Some(bin_dir) = bin_path.parent() {
                let _ = apply_windows_runtime_env(&soft_id, bin_dir, false);
            }
        }
    }

    emit_progress(
        &app,
        SoftInstallProgress {
            soft_id,
            version: version.clone(),
            stage: "done".into(),
            percent: 100,
            done: true,
            success: true,
            message: format!("{} {} 安装完成", def.name, version),
        },
    );
    Ok(())
}

#[tauri::command]
pub fn soft_cancel_install(soft_id: String, version: String) -> Result<(), String> {
    let map = INSTALL_CANCEL_MAP.lock();
    if !version.is_empty() {
        let key = format!("{soft_id}::{version}");
        if let Some(token) = map.get(&key) {
            token.cancel();
            return Ok(());
        }
    }
    let prefix = format!("{soft_id}::");
    for (k, token) in map.iter() {
        if k.starts_with(&prefix) {
            token.cancel();
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn soft_uninstall(soft_id: String, version: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || soft_uninstall_sync(soft_id, version))
        .await
        .map_err(|e| format!("卸载任务异常: {e}"))?
}

pub(super) fn soft_uninstall_sync(soft_id: String, version: String) -> Result<(), String> {
    let def = find_module(&soft_id)?;
    if version.starts_with("system:") || version.starts_with("local:") {
        return Err("该版本为本机原有环境，请通过系统自行卸载，Xboard 不会删除您的本地目录".into());
    }
    if let Some(spec) = ai_cli_spec(&soft_id) {
        let pkg = spec.uninstall_ps.strip_prefix("npm uninstall -g ")
            .ok_or("请使用原安装方式卸载")?;
        if soft_id == "kimi" {
            return Err("请通过 Kimi 原安装方式卸载".into());
        }
        let mut cmd = sys_cmd(if cfg!(windows) { "npm.cmd" } else { "npm" });
        #[cfg(not(windows))]
        cmd.env("PATH", service_path()?);
        cmd.args(["uninstall", "-g", pkg]);
        let key = custom_install_dir_key(&soft_id, &version);
        if let Some(dir) = get_setting(&key).filter(|d| !d.is_empty()) {
            cmd.arg("--prefix").arg(dir);
        }
        let out = cmd.output().map_err(|e| format!("卸载失败: {e}"))?;
        if !out.status.success() {
            return Err(format!("卸载失败: {}", String::from_utf8_lossy(&out.stderr)));
        }
        set_setting(&key, "")?;
        return Ok(());
    }
    let (ver_running, _) = read_version_running_state(&soft_id, &version);
    if ver_running {
        let _ = soft_stop_sync(soft_id.clone(), Some(version.clone()));
    }
    let dir = app_install_dir(&soft_id, &version);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("卸载删除目录失败: {e}"))?;
    }
    let _ = set_setting(&custom_install_dir_key(&soft_id, &version), "");
    let active_key = format!("soft_active_{soft_id}");
    if get_setting(&active_key).as_deref() == Some(version.as_str()) {
        let _ = set_setting(&active_key, "");
        if !def.is_service {
            let _ = apply_windows_runtime_env(&soft_id, Path::new(""), true);
        }
    }
    for ext in ["exe", "bin", "zip", "tar.gz", "tar.xz", "7z"] {
        let cached = cache_dir().join(format!("{}-{}-{soft_id}-{version}.{ext}", std::env::consts::OS, std::env::consts::ARCH));
        if cached.exists() {
            let _ = fs::remove_file(&cached);
        }
    }
    Ok(())
}


#[cfg(test)]
mod platform_install_tests {
    use super::*;

    #[test]
    fn catalog_and_download_candidates_agree() {
        for def in MODULES {
            for v in def.versions {
                let package = package_url(def, v.version, v.url_win);
                if ai_cli_spec(def.id).is_some() {
                    assert_eq!(package.is_some(), def.id != "kimi" || cfg!(windows));
                    continue;
                }
                if let Some(url) = package {
                    let sources = candidate_download_urls(def.id, v.version, &url);
                    assert!(sources.iter().any(|(_, u)| platform::current().accepts(u)), "{} {}", def.id, v.version);
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_scripts_and_bundled_services() {
        for (bin, name) in [("catalina.bat", "catalina.sh"), ("neo4j.bat", "neo4j"),
            ("rabbitmq-server.bat", "rabbitmq-server"), ("gradle.bat", "gradle"), ("flutter.bat", "flutter")] {
            assert_eq!(effective_bin_name(bin), name);
        }
        for id in ["mysql", "java", "postgresql", "node", "golang", "tomcat", "caddy"] {
            let def = find_module(id).unwrap();
            let v = &def.versions[0];
            let url = package_url(def, v.version, v.url_win).unwrap();
            assert_ne!(url, v.url_win);
            assert!(platform::current().accepts(&url));
        }
    }
}
