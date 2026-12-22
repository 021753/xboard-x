use serde::Deserialize;
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

fn validate_user_path(raw: &str) -> Result<PathBuf, String> {
    if raw.trim().is_empty() || raw.contains('\0') {
        return Err("文件路径无效".into());
    }
    let path = PathBuf::from(raw);
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("不允许使用包含 .. 的路径".into());
    }
    let lower = raw.replace('\\', "/").to_ascii_lowercase();
    const FORBIDDEN_SEGMENTS: &[&str] = &[
        "/.ssh/",
        "/.aws/",
        "/.gnupg/",
        "/windows/system32/",
        "/etc/shadow",
        "/etc/passwd",
        "/proc/",
    ];
    if FORBIDDEN_SEGMENTS.iter().any(|seg| lower.contains(seg)) {
        return Err("禁止访问系统或敏感凭据路径".into());
    }
    Ok(path)
}

#[derive(Debug, Deserialize)]
pub struct ExportFileRequest {
    pub default_name: String,
    pub extension: String,
    pub filter_name: Option<String>,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct OpenTextFileResult {
    pub path: String,
    pub content: String,
}

#[tauri::command]
pub async fn export_text_file(req: ExportFileRequest) -> Result<String, String> {
    let default_name = req.default_name;
    let extension = req.extension.trim_start_matches('.').to_string();
    let filter_name = req
        .filter_name
        .unwrap_or_else(|| extension.to_uppercase());
    let content = req.content;

    let path = tauri::async_runtime::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter(&filter_name, &[extension.as_str()])
            .save_file()
    })
    .await
    .map_err(|e| format!("打开保存对话框失败: {e}"))?;

    let path = path.ok_or_else(|| "已取消导出".to_string())?;
    fs::write(&path, content.as_bytes()).map_err(|e| format!("写入文件失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[derive(Debug, Deserialize)]
pub struct WriteTextFileRequest {
    pub path: String,
    pub content: String,
    #[serde(default)]
    pub append: bool,
}

#[tauri::command]
pub async fn write_text_file(req: WriteTextFileRequest) -> Result<(), String> {
    let path = validate_user_path(&req.path)?;
    let content = req.content;
    let append = req.append;
    tauri::async_runtime::spawn_blocking(move || {
        let mut opts = fs::OpenOptions::new();
        opts.create(true).write(true);
        if append {
            opts.append(true);
        } else {
            opts.truncate(true);
        }
        let mut file = opts
            .open(&path)
            .map_err(|e| format!("打开文件失败: {e}"))?;
        file
            .write_all(content.as_bytes())
            .map_err(|e| format!("写入文件失败: {e}"))
    })
    .await
    .map_err(|e| format!("写入文件失败: {e}"))?
}

#[derive(Debug, Deserialize)]
pub struct ExportBytesRequest {
    pub default_name: String,
    pub extension: String,
    pub filter_name: Option<String>,
    pub bytes: Vec<u8>,
}

#[tauri::command]
pub async fn export_bytes_file(req: ExportBytesRequest) -> Result<String, String> {
    let default_name = req.default_name;
    let extension = req.extension.trim_start_matches('.').to_string();
    let filter_name = req
        .filter_name
        .unwrap_or_else(|| extension.to_uppercase());
    let bytes = req.bytes;

    let path = tauri::async_runtime::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter(&filter_name, &[extension.as_str()])
            .save_file()
    })
    .await
    .map_err(|e| format!("打开保存对话框失败: {e}"))?;

    let path = path.ok_or_else(|| "已取消导出".to_string())?;
    fs::write(&path, bytes).map_err(|e| format!("写入文件失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[derive(Debug, Deserialize)]
pub struct PickFileRequest {
    pub title: Option<String>,
    pub filter_name: Option<String>,
    pub extensions: Option<Vec<String>>,
    #[serde(default)]
    pub save: Option<bool>,
    pub default_name: Option<String>,
}

#[tauri::command]
pub async fn pick_file(req: Option<PickFileRequest>) -> Result<Option<String>, String> {
    let req = req.unwrap_or(PickFileRequest {
        title: None,
        filter_name: None,
        extensions: None,
        save: None,
        default_name: None,
    });
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new();
        if let Some(title) = req.title.as_deref() {
            dialog = dialog.set_title(title);
        }
        if let Some(name) = req.filter_name.as_deref() {
            let exts = req.extensions.clone().unwrap_or_default();
            let refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
            if refs.is_empty() {
                dialog = dialog.add_filter(name, &["*"]);
            } else {
                dialog = dialog.add_filter(name, &refs);
            }
        }
        if req.save.unwrap_or(false) {
            if let Some(name) = req.default_name.as_deref() {
                dialog = dialog.set_file_name(name);
            }
            dialog.save_file()
        } else {
            dialog.pick_file()
        }
    })
    .await
    .map_err(|e| format!("打开文件对话框失败: {e}"))?;
    Ok(picked.map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn read_text_file(path: String) -> Result<String, String> {
    let validated = validate_user_path(&path)?;
    tauri::async_runtime::spawn_blocking(move || {
        fs::read_to_string(&validated).map_err(|e| format!("读取文件失败: {e}"))
    })
    .await
    .map_err(|e| format!("读取文件失败: {e}"))?
}

#[tauri::command]
pub async fn pick_folder(title: Option<String>) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new();
        if let Some(text) = title.as_deref() {
            dialog = dialog.set_title(text);
        }
        dialog.pick_folder()
    })
    .await
    .map_err(|e| format!("打开文件夹对话框失败: {e}"))?;
    Ok(picked.map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn open_text_file() -> Result<OpenTextFileResult, String> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .add_filter("SQL", &["sql", "txt"])
            .pick_file()
    })
    .await
    .map_err(|e| format!("打开文件对话框失败: {e}"))?;

    let path = picked.ok_or_else(|| "已取消选择".to_string())?;
    let content = fs::read_to_string(&path).map_err(|e| format!("读取文件失败: {e}"))?;
    Ok(OpenTextFileResult {
        path: path.to_string_lossy().into_owned(),
        content,
    })
}

#[derive(Debug, Serialize)]
pub struct LocalImageFile {
    pub name: String,
    pub mime: String,
    pub size: u64,
    pub b64: String,
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i + 3 <= bytes.len() {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8) | (bytes[i + 2] as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
        i += 3;
    }
    let rest = bytes.len() - i;
    if rest == 1 {
        let n = (bytes[i] as u32) << 16;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rest == 2 {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

#[tauri::command]
pub async fn read_local_image(path: String) -> Result<LocalImageFile, String> {
    let file = validate_user_path(&path)?;
    tauri::async_runtime::spawn_blocking(move || {
        read_local_image_sync(&file)
    })
    .await
    .map_err(|e| format!("读取图片失败: {e}"))?
}

fn read_local_image_sync(file: &Path) -> Result<LocalImageFile, String> {
    let ext = file
        .extension()
        .and_then(|item| item.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "heic" => "image/heic",
        _ => return Err("请拖入图片文件".to_string()),
    };
    let meta = fs::metadata(file).map_err(|e| format!("读取图片失败: {e}"))?;
    if !meta.is_file() {
        return Err("请拖入图片文件".to_string());
    }
    if meta.len() > 12 * 1024 * 1024 {
        return Err("图片超过 12MB".to_string());
    }
    let bytes = fs::read(file).map_err(|e| format!("读取图片失败: {e}"))?;
    Ok(LocalImageFile {
        name: file
            .file_name()
            .and_then(|item| item.to_str())
            .unwrap_or("image")
            .to_string(),
        mime: mime.to_string(),
        size: bytes.len() as u64,
        b64: encode_base64(&bytes),
    })
}

#[derive(Debug, Serialize)]
pub struct LocalBytesFile {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub bytes: Vec<u8>,
}

#[tauri::command]
pub async fn read_local_bytes(path: String) -> Result<LocalBytesFile, String> {
    let file = validate_user_path(&path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let meta = fs::metadata(&file).map_err(|e| format!("读取文件失败: {e}"))?;
        if !meta.is_file() {
            return Err("请选择有效文件".into());
        }
        if meta.len() > 80 * 1024 * 1024 {
            return Err("文件超过 80MB 限制".into());
        }
        let bytes = fs::read(&file).map_err(|e| format!("读取文件失败: {e}"))?;
        Ok(LocalBytesFile {
            name: file
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("file")
                .to_string(),
            path: file.to_string_lossy().into_owned(),
            size: bytes.len() as u64,
            bytes,
        })
    })
    .await
    .map_err(|e| format!("读取文件失败: {e}"))?
}

#[derive(Debug, Deserialize)]
pub struct NamedBytes {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[tauri::command]
pub async fn export_batch_to_folder(files: Vec<NamedBytes>) -> Result<String, String> {
    if files.is_empty() {
        return Err("没有可导出的文件".into());
    }
    let dir = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择导出保存目录")
            .pick_folder()
    })
    .await
    .map_err(|e| format!("打开目录选择失败: {e}"))?;
    let dir = dir.ok_or_else(|| "已取消导出".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        for item in files {
            let safe_name = Path::new(&item.name)
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| format!("非法文件名: {}", item.name))?;
            fs::write(dir.join(safe_name), item.bytes)
                .map_err(|e| format!("写入 {safe_name} 失败: {e}"))?;
        }
        Ok(dir.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| format!("批量导出失败: {e}"))?
}

fn find_soffice_bin() -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = {
        #[cfg(target_os = "macos")]
        {
            vec![
                PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice"),
                PathBuf::from("/opt/homebrew/bin/soffice"),
                PathBuf::from("/usr/local/bin/soffice"),
            ]
        }
        #[cfg(target_os = "windows")]
        {
            vec![
                PathBuf::from(r"C:\Program Files\LibreOffice\program\soffice.exe"),
                PathBuf::from(r"C:\Program Files (x86)\LibreOffice\program\soffice.exe"),
            ]
        }
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        {
            vec![
                PathBuf::from("/usr/bin/soffice"),
                PathBuf::from("/usr/bin/libreoffice"),
                PathBuf::from("/usr/local/bin/soffice"),
            ]
        }
    };
    for p in candidates {
        if p.is_file() {
            return Some(p);
        }
    }
    for bin in ["soffice", "libreoffice"] {
        let ok = crate::win_process::sys_cmd(bin)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            return Some(PathBuf::from(bin));
        }
    }
    None
}

#[derive(Debug, Serialize)]
pub struct NativePdfResult {
    pub engine: String,
    pub saved_path: String,
}

#[tauri::command]
pub async fn office_convert_to_pdf(input_path: String) -> Result<NativePdfResult, String> {
    let src = validate_user_path(&input_path)?;
    if !src.is_file() {
        return Err("源文件不存在".into());
    }
    let Some(soffice) = find_soffice_bin() else {
        return Err("NO_NATIVE_ENGINE".into());
    };
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document")
        .to_string();
    let default_name = format!("{stem}.pdf");
    let dest = tauri::async_runtime::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("PDF 文件", &["pdf"])
            .save_file()
    })
    .await
    .map_err(|e| format!("打开保存对话框失败: {e}"))?;
    let dest = dest.ok_or_else(|| "已取消导出".to_string())?;

    tauri::async_runtime::spawn_blocking(move || {
        let tmp_dir = std::env::temp_dir().join(format!("xboard-pdf-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp_dir).map_err(|e| format!("创建临时目录失败: {e}"))?;
        let mut cmd = std::process::Command::new(&soffice);
        cmd.arg("--headless")
            .arg("--convert-to")
            .arg("pdf")
            .arg("--outdir")
            .arg(&tmp_dir)
            .arg(&src);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let output = cmd.output().map_err(|e| format!("调用 LibreOffice 失败: {e}"))?;
        if !output.status.success() {
            let _ = fs::remove_dir_all(&tmp_dir);
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("LibreOffice 转换失败: {}", stderr.trim()));
        }
        let produced = tmp_dir.join(format!("{stem}.pdf"));
        let pdf_file = if produced.is_file() {
            produced
        } else {
            fs::read_dir(&tmp_dir)
                .ok()
                .and_then(|mut it| {
                    it.find_map(|entry| {
                        let p = entry.ok()?.path();
                        if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false) {
                            Some(p)
                        } else {
                            None
                        }
                    })
                })
                .ok_or_else(|| {
                    let _ = fs::remove_dir_all(&tmp_dir);
                    "LibreOffice 未生成 PDF 文件".to_string()
                })?
        };
        let bytes = fs::read(&pdf_file).map_err(|e| format!("读取生成 PDF 失败: {e}"))?;
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::write(&dest, bytes).map_err(|e| format!("保存 PDF 失败: {e}"))?;
        Ok(NativePdfResult {
            engine: "LibreOffice 高保真".into(),
            saved_path: dest.to_string_lossy().into_owned(),
        })
    })
    .await
    .map_err(|e| format!("转换失败: {e}"))?
}
