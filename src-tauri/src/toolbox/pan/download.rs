use super::*;

pub(super) async fn run_download(app: &AppHandle, job: &str, flag: &AtomicBool, req: PanDownloadReq) -> Result<(), String> {
    let mut share = parse_input(&req.url)?;
    if !req.passcode.trim().is_empty() {
        share.passcode = req.passcode.trim().to_string();
    }
    let save = PathBuf::from(req.save_dir.trim());
    tokio::fs::create_dir_all(&save).await.map_err(|e| format!("创建保存目录失败: {e}"))?;
    let mut flat = Vec::new();
    let mut note = String::new();
    for file in &req.files {
        if flag.load(Ordering::Relaxed) {
            break;
        }
        if file.is_dir {
            collect_dir(flag, &req, file, &save, &mut flat).await?;
        } else {
            flat.push((file.clone(), save.clone()));
        }
        if flat.len() >= FILE_CAP {
            note = format!("文件较多，这次只下载前 {FILE_CAP} 个");
            flat.truncate(FILE_CAP);
            break;
        }
    }
    if !note.is_empty() {
        emit(
            app,
            PanProgress {
                job_id: job.into(),
                name: String::new(),
                received: 0,
                total: 0,
                status: "running".into(),
                message: note,
                path: String::new(),
                credential: String::new(),
            },
        );
    }
    let mut rotated = String::new();
    let mut failed = 0usize;
    for (file, dir) in flat {
        if flag.load(Ordering::Relaxed) {
            emit(
                app,
                PanProgress {
                    job_id: job.into(),
                    name: file.name,
                    received: 0,
                    total: file.size,
                    status: "cancelled".into(),
                    message: "已取消".into(),
                    path: String::new(),
                    credential: String::new(),
                },
            );
            break;
        }
        match download_one(app, job, flag, &req, &share, &file, &dir, &mut rotated).await {
            Ok(()) => {}
            Err(err) if err == "已取消" => {
                emit(
                    app,
                    PanProgress {
                        job_id: job.into(),
                        name: file.name,
                        received: 0,
                        total: file.size,
                        status: "cancelled".into(),
                        message: "已取消".into(),
                        path: String::new(),
                        credential: String::new(),
                    },
                );
                break;
            }
            Err(err) => {
                failed += 1;
                emit(
                    app,
                    PanProgress {
                        job_id: job.into(),
                        name: file.name,
                        received: 0,
                        total: file.size,
                        status: "error".into(),
                        message: err,
                        path: String::new(),
                        credential: String::new(),
                    },
                );
            }
        }
    }
    if !flag.load(Ordering::Relaxed) {
        let message = if failed == 0 { "下载完成".into() } else { format!("{failed} 个文件失败") };
        emit(
            app,
            PanProgress {
                job_id: job.into(),
                name: String::new(),
                received: 0,
                total: 0,
                status: if failed == 0 { "done" } else { "error" }.into(),
                message,
                path: save.to_string_lossy().into_owned(),
                credential: rotated,
            },
        );
    }
    Ok(())
}

pub(super) async fn collect_dir(
    flag: &AtomicBool,
    req: &PanDownloadReq,
    dir_file: &PanFile,
    parent: &Path,
    out: &mut Vec<(PanFile, PathBuf)>,
) -> Result<(), String> {
    if flag.load(Ordering::Relaxed) || out.len() >= FILE_CAP {
        return Ok(());
    }
    let dest = parent.join(safe_name(&dir_file.name));
    tokio::fs::create_dir_all(&dest).await.map_err(|e| format!("创建目录失败: {e}"))?;
    let listed = list_share(&PanListReq {
        url: req.url.clone(),
        passcode: req.passcode.clone(),
        credential: req.credential.clone(),
        parent_id: dir_file.id.clone(),
        pass_token: req.pass_token.clone(),
    })
    .await?;
    for child in listed.files {
        if out.len() >= FILE_CAP {
            break;
        }
        if child.is_dir {
            Box::pin(collect_dir(flag, req, &child, &dest, out)).await?;
        } else {
            out.push((child, dest.clone()));
        }
    }
    Ok(())
}

pub(super) async fn download_one(
    app: &AppHandle,
    job: &str,
    flag: &AtomicBool,
    req: &PanDownloadReq,
    share: &Share,
    file: &PanFile,
    dir: &Path,
    rotated: &mut String,
) -> Result<(), String> {
    let drive = drive(&share.kind)?;
    let client = api_client(drive.ua)?;
    emit(
        app,
        PanProgress {
            job_id: job.into(),
            name: file.name.clone(),
            received: 0,
            total: file.size,
            status: "running".into(),
            message: "正在获取下载地址".into(),
            path: String::new(),
            credential: String::new(),
        },
    );
    let (url, cookie, cleanup) = match share.kind.as_str() {
        "quark" | "uc" => {
            let cookie = cookie_header(&req.credential);
            let stoken = if req.pass_token.trim().is_empty() {
                quark_stoken(&client, &drive, &cookie, &share.share_id, &share.passcode).await?
            } else {
                req.pass_token.trim().to_string()
            };
            let url = quark_link(&client, &drive, &cookie, share, &stoken, file).await?;
            (url, cookie, None)
        }
        "aliyun" => {
            let share_token = if req.pass_token.trim().is_empty() {
                aliyun_share_token(&client, &drive, &share.share_id, &share.passcode).await?
            } else {
                req.pass_token.trim().to_string()
            };
            let cred = if rotated.trim().is_empty() {
                req.credential.as_str()
            } else {
                rotated.as_str()
            };
            let (access, next) = aliyun_access(&client, &drive, cred).await?;
            if !next.is_empty() && next != cred.trim() {
                *rotated = next;
            }
            let url = aliyun_link(&client, &drive, share, &share_token, &access, file).await?;
            (url, String::new(), None)
        }
        "xunlei" => {
            let (token, captcha) = xl_cred(&req.credential);
            let device = xunlei_device();
            let pass = if req.pass_token.trim().is_empty() {
                xunlei_prime(&client, &drive, share, &token, &captcha, &device).await?
            } else {
                req.pass_token.trim().to_string()
            };
            let (url, stored) = xunlei_link(&client, &drive, share, &pass, &token, &captcha, &device, file).await?;
            (url, String::new(), Some((token, captcha, device, stored)))
        }
        _ => return Err("不支持的网盘".into()),
    };
    let path = dest_path(dir, &file.name, file.size).await?;
    let result = save_url(app, job, flag, &drive, &url, &cookie, file, &path).await;
    if let Some((token, captcha, device, stored)) = cleanup {
        if result.is_ok() {
            xunlei_delete(&client, &drive, &token, &captcha, &device, &stored).await;
        }
    }
    result
}

pub(super) async fn dest_path(dir: &Path, name: &str, size: u64) -> Result<PathBuf, String> {
    let base = dir.join(safe_name(name));
    if let Ok(meta) = tokio::fs::metadata(&base).await {
        if meta.is_file() && size > 0 && meta.len() < size {
            return Ok(base);
        }
        if meta.is_file() && size > 0 && meta.len() == size {
            return Ok(base);
        }
    } else {
        return Ok(base);
    }
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("download");
    let ext = base.extension().and_then(|s| s.to_str()).unwrap_or("");
    for n in 1..1000 {
        let next = if ext.is_empty() {
            dir.join(format!("{stem} ({n})"))
        } else {
            dir.join(format!("{stem} ({n}).{ext}"))
        };
        if !next.exists() {
            return Ok(next);
        }
    }
    Err("同名文件太多".into())
}

pub(super) async fn save_url(
    app: &AppHandle,
    job: &str,
    flag: &AtomicBool,
    drive: &Drive,
    url: &str,
    cookie: &str,
    file: &PanFile,
    path: &Path,
) -> Result<(), String> {
    let existing = tokio::fs::metadata(path).await.map(|m| m.len()).unwrap_or(0);
    if file.size > 0 && existing == file.size {
        emit(
            app,
            PanProgress {
                job_id: job.into(),
                name: file.name.clone(),
                received: existing,
                total: file.size,
                status: "done".into(),
                message: "已存在".into(),
                path: path.to_string_lossy().into_owned(),
                credential: String::new(),
            },
        );
        return Ok(());
    }
    let client = download_client(drive.ua)?;
    let mut req = client
        .get(url)
        .header("Referer", drive.referer)
        .header("User-Agent", drive.ua)
        .header("Accept", "*/*");
    if !cookie.is_empty() && (drive.kind == "quark" || drive.kind == "uc") {
        req = req.header("Cookie", cookie);
    }
    if existing > 0 && (file.size == 0 || existing < file.size) {
        req = req.header("Range", format!("bytes={existing}-"));
    }
    let resp = req.send().await.map_err(|e| format!("下载失败: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("下载失败（HTTP {status}）"));
    }
    let partial = status == reqwest::StatusCode::PARTIAL_CONTENT;
    let body_len = resp.content_length().unwrap_or(0);
    let total = if file.size > 0 {
        file.size
    } else if partial {
        existing + body_len
    } else {
        body_len
    };
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|e| format!("创建目录失败: {e}"))?;
    }
    let mut out = if partial {
        tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .await
            .map_err(|e| format!("打开文件失败: {e}"))?
    } else {
        tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .await
            .map_err(|e| format!("创建文件失败: {e}"))?
    };
    let mut received = if partial { existing } else { 0 };
    let mut stream = resp.bytes_stream();
    let mut last = 0u64;
    while let Some(chunk) = stream.next().await {
        if flag.load(Ordering::Relaxed) {
            return Err("已取消".into());
        }
        let bytes = chunk.map_err(|e| format!("下载中断: {e}"))?;
        out.write_all(&bytes).await.map_err(|e| format!("写入失败: {e}"))?;
        received += bytes.len() as u64;
        if received.saturating_sub(last) >= 256 * 1024 {
            last = received;
            emit(
                app,
                PanProgress {
                    job_id: job.into(),
                    name: file.name.clone(),
                    received,
                    total,
                    status: "running".into(),
                    message: String::new(),
                    path: path.to_string_lossy().into_owned(),
                    credential: String::new(),
                },
            );
        }
    }
    out.flush().await.map_err(|e| format!("写入失败: {e}"))?;
    emit(
        app,
        PanProgress {
            job_id: job.into(),
            name: file.name.clone(),
            received,
            total: if total == 0 { received } else { total },
            status: "done".into(),
            message: "完成".into(),
            path: path.to_string_lossy().into_owned(),
            credential: String::new(),
        },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_id_is_not_passcode() {
        let share = parse_input("https://pan.quark.cn/s/pwd1234").unwrap();
        assert_eq!(share.share_id, "pwd1234");
        assert!(share.passcode.is_empty());
        assert_eq!(share.kind, "quark");
    }

    #[test]
    fn extracts_chinese_passcode() {
        let share = parse_input("链接：https://pan.quark.cn/s/abcDEF 提取码：wxyz").unwrap();
        assert_eq!(share.share_id, "abcDEF");
        assert_eq!(share.passcode, "wxyz");
    }

    #[test]
    fn kouling_needs_real_link() {
        let err = parse_input("/~469d3M9zTu~:/").unwrap_err();
        assert!(err.contains("口令"));
    }
}

