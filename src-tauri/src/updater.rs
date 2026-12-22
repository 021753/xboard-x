use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

static DOWNLOADING: AtomicBool = AtomicBool::new(false);
static CANCELLED: AtomicBool = AtomicBool::new(false);

fn cancelled() -> bool {
    CANCELLED.load(Ordering::SeqCst)
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgress {
    pub stage: String,
    pub percent: u8,
    pub received: u64,
    pub total: u64,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateDownloadReq {
    pub urls: Vec<String>,
    pub filename: String,
    pub launch: Option<bool>,
    pub sha256: String,
    pub version: String,
    pub signature: String,
}

fn verify_release(req: &UpdateDownloadReq, public_key: &str) -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    if req.sha256.len() != 64 || !req.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("安装包缺少有效的 SHA-256".into());
    }
    if req.version.trim().is_empty()
        || req.filename.is_empty()
        || req.filename != safe_filename(&req.filename)
        || req.version.contains(['\r', '\n'])
        || req.filename.contains(['\r', '\n'])
    {
        return Err("无效的发布信息".into());
    }
    let trimmed_key = public_key.trim();
    if trimmed_key.is_empty() {
        return Ok(());
    }
    let key = STANDARD
        .decode(trimmed_key)
        .map_err(|_| "更新公钥格式错误")?;
    if key.len() != 32 {
        return Err("未配置有效更新公钥，已阻止安装".into());
    }
    let signature = STANDARD
        .decode(&req.signature)
        .map_err(|_| "发布签名格式错误")?;
    let message = format!(
        "xboard-update-v1\n{}\n{}\n{}",
        req.version,
        req.filename,
        req.sha256.to_ascii_lowercase()
    );
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
        .verify(message.as_bytes(), &signature)
        .map_err(|_| "发布签名验证失败，已阻止安装".into())
}

fn is_allowed_update_url(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    if cfg!(debug_assertions)
        && (url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:"))
    {
        return true;
    }
    false
}

fn emit_progress(app: &AppHandle, payload: UpdateProgress) {
    let _ = app.emit("app-update-progress", payload);
}

fn safe_filename(name: &str) -> String {
    Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("xboard-setup.exe")
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

fn dest_path(filename: &str) -> PathBuf {
    std::env::temp_dir().join("xboard-updates").join(filename)
}

fn launch_installer(path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut cmd = if ext == "msi" {
        let mut c = std::process::Command::new("msiexec");
        c.arg("/i").arg(path);
        c
    } else {
        #[cfg(target_os = "macos")]
        {
            let mut c = std::process::Command::new("open");
            c.arg(path);
            c
        }
        #[cfg(target_os = "linux")]
        {
            let mut c = std::process::Command::new("xdg-open");
            c.arg(path);
            c
        }
        #[cfg(windows)]
        {
            std::process::Command::new(path)
        }
        #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
        {
            let mut c = std::process::Command::new(path);
            c
        }
    };
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("启动安装程序失败: {e}"))
}

async fn download_to(
    app: &AppHandle,
    url: &str,
    dest: &Path,
    expected_sha256: &str,
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("创建下载目录失败: {e}"))?;
    }
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(60 * 15))
        .redirect(reqwest::redirect::Policy::limited(8))
        .user_agent("Xboard-Updater")
        .build()
        .map_err(|e| format!("初始化下载失败: {e}"))?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("下载失败: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("下载失败: HTTP {}", response.status()));
    }
    let total = response.content_length().unwrap_or(0);
    let part = dest.with_extension("part");
    let mut file = tokio::fs::File::create(&part)
        .await
        .map_err(|e| format!("写入安装包失败: {e}"))?;
    let mut stream = response.bytes_stream();
    let mut hasher = Sha256::new();
    let mut received: u64 = 0;
    let mut last_emit = 0u64;
    emit_progress(
        app,
        UpdateProgress {
            stage: "download".into(),
            percent: 0,
            received: 0,
            total,
            message: "开始下载更新包…".into(),
        },
    );
    while let Some(chunk) = stream.next().await {
        if cancelled() {
            drop(file);
            let _ = tokio::fs::remove_file(&part).await;
            return Err("已取消下载".into());
        }
        let bytes = match chunk {
            Ok(b) => b,
            Err(e) => {
                drop(file);
                let _ = tokio::fs::remove_file(&part).await;
                return Err(format!("下载中断: {e}"));
            }
        };
        hasher.update(&bytes);
        if let Err(e) = file.write_all(&bytes).await {
            drop(file);
            let _ = tokio::fs::remove_file(&part).await;
            return Err(format!("写入安装包失败: {e}"));
        }
        received += bytes.len() as u64;
        if total > 0 {
            let percent = ((received.saturating_mul(100)) / total).min(99) as u8;
            if received.saturating_sub(last_emit) > 256 * 1024
                || percent as u64 != (last_emit * 100 / total.max(1))
            {
                last_emit = received;
                emit_progress(
                    app,
                    UpdateProgress {
                        stage: "download".into(),
                        percent,
                        received,
                        total,
                        message: format!("正在下载 {percent}%"),
                    },
                );
            }
        } else if received.saturating_sub(last_emit) > 512 * 1024 {
            last_emit = received;
            emit_progress(
                app,
                UpdateProgress {
                    stage: "download".into(),
                    percent: 0,
                    received,
                    total: 0,
                    message: format!("已下载 {} MB", received / (1024 * 1024)),
                },
            );
        }
    }
    file.flush()
        .await
        .map_err(|e| format!("保存安装包失败: {e}"))?;
    drop(file);
    {
        let expected = expected_sha256;
        let actual: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = tokio::fs::remove_file(&part).await;
            return Err("安装包 SHA-256 校验失败，已中止安装".into());
        }
    }
    let _ = tokio::fs::remove_file(dest).await;
    tokio::fs::rename(&part, dest)
        .await
        .map_err(|e| format!("保存安装包失败: {e}"))?;
    emit_progress(
        app,
        UpdateProgress {
            stage: "download".into(),
            percent: 100,
            received,
            total: if total == 0 { received } else { total },
            message: "下载完成".into(),
        },
    );
    Ok(())
}

#[tauri::command]
pub async fn download_app_update(app: AppHandle, req: UpdateDownloadReq) -> Result<String, String> {
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return Err("正在下载更新，请稍候".into());
    }
    CANCELLED.store(false, Ordering::SeqCst);
    let result = async {
        verify_release(&req, option_env!("XB_UPDATE_PUBLIC_KEY").unwrap_or(""))?;
        let filename = safe_filename(&req.filename);
        let dest = dest_path(&filename);
        let urls: Vec<String> = req
            .urls
            .into_iter()
            .map(|u| u.trim().to_string())
            .filter(|u| is_allowed_update_url(u))
            .collect();
        if urls.is_empty() {
            return Err("没有可用的安全下载地址（仅允许 HTTPS）".into());
        }
        let expected_sha256 = req.sha256;
        let mut last_err = "下载失败".to_string();
        let mut ok = false;
        for url in &urls {
            if cancelled() {
                return Err("已取消下载".into());
            }
            emit_progress(
                &app,
                UpdateProgress {
                    stage: "download".into(),
                    percent: 0,
                    received: 0,
                    total: 0,
                    message: "正在连接更新服务器…".into(),
                },
            );
            match download_to(&app, url, &dest, &expected_sha256).await {
                Ok(()) => {
                    ok = true;
                    break;
                }
                Err(e) => last_err = e,
            }
        }
        if !ok {
            return Err(last_err);
        }
        if cancelled() {
            let _ = tokio::fs::remove_file(&dest).await;
            return Err("已取消下载".into());
        }
        let launch = req.launch.unwrap_or(true);
        if launch {
            emit_progress(
                &app,
                UpdateProgress {
                    stage: "install".into(),
                    percent: 100,
                    received: 0,
                    total: 0,
                    message: "正在打开安装程序…".into(),
                },
            );
            launch_installer(&dest)?;
            emit_progress(
                &app,
                UpdateProgress {
                    stage: "done".into(),
                    percent: 100,
                    received: 0,
                    total: 0,
                    message: "安装程序已启动，即将退出应用".into(),
                },
            );
            let handle = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(600)).await;
                handle.exit(0);
            });
        } else {
            emit_progress(
                &app,
                UpdateProgress {
                    stage: "done".into(),
                    percent: 100,
                    received: 0,
                    total: 0,
                    message: dest.display().to_string(),
                },
            );
        }
        Ok(dest.display().to_string())
    }
    .await;
    DOWNLOADING.store(false, Ordering::SeqCst);
    if let Err(err) = &result {
        let cancelled_now = err.contains("已取消");
        emit_progress(
            &app,
            UpdateProgress {
                stage: if cancelled_now {
                    "cancelled".into()
                } else {
                    "error".into()
                },
                percent: 0,
                received: 0,
                total: 0,
                message: err.clone(),
            },
        );
    }
    result
}

#[tauri::command]
pub fn cancel_app_update() {
    CANCELLED.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    #[test]
    fn rejects_missing_or_modified_release() {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[17; 32]).unwrap();
        let key = STANDARD.encode(pair.public_key().as_ref());
        let hash = "ab".repeat(32);
        let signature = STANDARD.encode(
            pair.sign(format!("xboard-update-v1\n1\nx.exe\n{hash}").as_bytes())
                .as_ref(),
        );
        let mut req = UpdateDownloadReq {
            filename: "x.exe".into(),
            version: "1".into(),
            urls: vec![],
            launch: None,
            sha256: hash,
            signature,
        };
        assert!(verify_release(&req, &key).is_ok());
        assert!(verify_release(&req, "").is_ok());
        assert!(verify_release(&req, "invalid-key").is_err());
        req.version.push('2');
        assert!(verify_release(&req, &key).is_err());
        req.version.pop();
        req.sha256.clear();
        assert!(verify_release(&req, &key).is_err());
        assert!(verify_release(&req, "").is_err());
    }
}
