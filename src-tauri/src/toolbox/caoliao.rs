use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::Duration;

const OPEN_API: &str = "https://open.cli.im";
const OAUTH_API: &str = "https://oauth.cli.im";

fn client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))
}

fn sha256_hex(parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn file_ext(name: &str) -> String {
    std::path::Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

fn is_audio_ext(ext: &str) -> bool {
    matches!(
        ext,
        "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "oga" | "wma" | "amr" | "opus"
    )
}

fn ffmpeg_bin() -> Result<String, String> {
    for candidate in ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "ffmpeg"] {
        let found = if candidate == "ffmpeg" {
            crate::win_process::sys_cmd(candidate)
                .arg("-version")
                .output()
                .is_ok()
        } else {
            std::path::Path::new(candidate).is_file()
        };
        if found {
            return Ok(candidate.to_string());
        }
    }
    Err("草料不接收 mp3 等音频。本机没有 ffmpeg，无法转成 mp4。请安装 ffmpeg，或直接上传 mp4、mov、avi、flv、webm。".into())
}

/// 草料只接收 mp4/mov/avi/flv/webm，音频先封装成带音轨的 mp4。
fn audio_to_mp4(bytes: &[u8], ext: &str) -> Result<Vec<u8>, String> {
    let bin = ffmpeg_bin()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dir = std::env::temp_dir();
    let input = dir.join(format!("xb-audio-{stamp}.{ext}"));
    let output = dir.join(format!("xb-audio-{stamp}.mp4"));
    std::fs::write(&input, bytes).map_err(|e| format!("写入临时音频失败: {e}"))?;
    let result = (|| {
        let out = crate::win_process::sys_cmd(&bin)
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
            ])
            .arg(&input)
            .args([
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=640x360:r=25",
                "-map",
                "1:v:0",
                "-map",
                "0:a:0",
                "-shortest",
                "-c:v",
                "libx264",
                "-profile:v",
                "baseline",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-b:a",
                "160k",
                "-ar",
                "44100",
                "-ac",
                "2",
                "-movflags",
                "+faststart",
                "-f",
                "mp4",
            ])
            .arg(&output)
            .output()
            .map_err(|e| format!("调用 ffmpeg 失败: {e}"))?;
        if !out.status.success() {
            let detail = String::from_utf8_lossy(&out.stderr);
            let detail = detail.trim();
            let detail = if detail.is_empty() {
                "ffmpeg 转码失败".to_string()
            } else {
                detail.chars().take(240).collect()
            };
            return Err(format!("音频转 mp4 失败: {detail}"));
        }
        let data = std::fs::read(&output).map_err(|e| format!("读取转码结果失败: {e}"))?;
        let is_mp4 = data.len() > 12 && &data[4..8] == b"ftyp";
        if !is_mp4 {
            return Err("音频转出的文件不是有效 mp4".into());
        }
        Ok(data)
    })();
    let _ = std::fs::remove_file(&input);
    let _ = std::fs::remove_file(&output);
    result
}

fn upload_idempotency_key(fname: &str, bytes: &[u8]) -> String {
    let len = (bytes.len() as u64).to_le_bytes();
    format!(
        "xb-up-{}",
        sha256_hex(&[fname.as_bytes(), &len, bytes])
    )
}

/// 草料要求幂等键只含字母、数字和 `_ . : -`，file_key 可能含 `/`，先哈希再拼接。
fn qr_idempotency_key(file_key: &str) -> String {
    format!("xb-qr-{}", sha256_hex(&[file_key.as_bytes()]))
}

fn fresh_qr_idempotency_key(file_key: &str) -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{}-{millis}", qr_idempotency_key(file_key))
}

fn caoliao_error(body: &str, status: u16) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if let Some(msg) = v.get("message").and_then(|m| m.as_str()) {
            return msg.to_string();
        }
        if let Some(msg) = v.get("error_description").and_then(|m| m.as_str()) {
            return msg.to_string();
        }
        if let Some(msg) = v.get("error").and_then(|m| m.as_str()) {
            return msg.to_string();
        }
    }
    format!("草料接口失败 (HTTP {status})")
}

fn is_success_code(val: &Value) -> bool {
    match val.get("code") {
        Some(Value::Number(n)) => n.as_i64() == Some(0),
        Some(Value::String(s)) => s == "0",
        _ => false,
    }
}

fn business_error_text(val: &Value) -> String {
    let code = val
        .get("code")
        .and_then(|c| c.as_str())
        .or_else(|| val.pointer("/data/error/code").and_then(|c| c.as_str()));
    let message = val
        .get("message")
        .and_then(|m| m.as_str())
        .filter(|m| !m.is_empty())
        .unwrap_or("草料接口返回错误");
    match code {
        Some(code) if !message.contains(code) => format!("{code}: {message}"),
        _ => message.to_string(),
    }
}

async fn open_rpc(token: &str, method: &str, body: Value) -> Result<Value, String> {
    let url = format!("{OPEN_API}/api/v2/rpc/{method}");
    let resp = client()?
        .post(url)
        .bearer_auth(token.trim())
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("请求草料开放平台失败: {e}"))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("读取草料响应失败: {e}"))?;
    let val: Value = serde_json::from_str(&text).unwrap_or(json!({}));
    if !status.is_success() {
        if let Ok(parsed) = serde_json::from_str::<Value>(&text) {
            if parsed.get("code").is_some() || parsed.get("message").is_some() {
                return Err(business_error_text(&parsed));
            }
        }
        return Err(caoliao_error(&text, status.as_u16()));
    }
    if !is_success_code(&val) {
        return Err(business_error_text(&val));
    }
    Ok(val)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaoliaoDeviceBegin {
    pub client_id: String,
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaoliaoOauthPoll {
    pub status: String,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub expires_in: Option<u64>,
    pub token_type: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RegisterClientResp {
    client_id: String,
}

#[derive(Debug, Deserialize)]
struct DeviceAuthResp {
    device_code: String,
    user_code: String,
    verification_uri: String,
    verification_uri_complete: String,
    expires_in: u64,
    interval: u64,
}

#[tauri::command]
pub async fn caoliao_oauth_register_client() -> Result<String, String> {
    let resp = client()?
        .post(format!("{OAUTH_API}/api/v1/oauth/dynamic_client_register"))
        .json(&json!({
            "client_name": "Xboard Desktop",
            "grant_types": [
                "urn:ietf:params:oauth:grant-type:device_code",
                "refresh_token"
            ],
            "response_types": ["code"],
            "token_endpoint_auth_method": "none",
            "redirect_uris": ["http://127.0.0.1"]
        }))
        .send()
        .await
        .map_err(|e| format!("注册 OAuth 客户端失败: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| format!("读取 OAuth 响应失败: {e}"))?;
  if !status.is_success() {
        return Err(caoliao_error(&text, status.as_u16()));
    }
    let parsed: RegisterClientResp =
        serde_json::from_str(&text).map_err(|e| format!("解析 OAuth 客户端响应失败: {e}"))?;
    Ok(parsed.client_id)
}

#[tauri::command]
pub async fn caoliao_oauth_device_begin(client_id: String) -> Result<CaoliaoDeviceBegin, String> {
    let cid = client_id.trim();
    if cid.is_empty() {
        return Err("缺少 OAuth client_id".into());
    }
    let resp = client()?
        .post(format!("{OAUTH_API}/oauth/device_authorization"))
        .form(&[
            ("client_id", cid),
            ("scope", "assets.write qrcodes.write qrcodes.read"),
        ])
        .send()
        .await
        .map_err(|e| format!("发起设备码授权失败: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| format!("读取设备码响应失败: {e}"))?;
    if !status.is_success() {
        return Err(caoliao_error(&text, status.as_u16()));
    }
    let parsed: DeviceAuthResp =
        serde_json::from_str(&text).map_err(|e| format!("解析设备码响应失败: {e}"))?;
    Ok(CaoliaoDeviceBegin {
        client_id: cid.to_string(),
        device_code: parsed.device_code,
        user_code: parsed.user_code,
        verification_uri: parsed.verification_uri,
        verification_uri_complete: parsed.verification_uri_complete,
        expires_in: parsed.expires_in,
        interval: parsed.interval.max(3),
    })
}

#[tauri::command]
pub async fn caoliao_oauth_device_poll(
    client_id: String,
    device_code: String,
) -> Result<CaoliaoOauthPoll, String> {
    let resp = client()?
        .post(format!("{OAUTH_API}/oauth/token"))
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", client_id.trim()),
            ("device_code", device_code.trim()),
        ])
        .send()
        .await
        .map_err(|e| format!("轮询授权状态失败: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| format!("读取令牌响应失败: {e}"))?;
    let val: Value = serde_json::from_str(&text).unwrap_or(json!({}));
    if status.is_success() {
        return Ok(CaoliaoOauthPoll {
            status: "authorized".into(),
            access_token: val
                .get("access_token")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            refresh_token: val
                .get("refresh_token")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            expires_in: val.get("expires_in").and_then(|v| v.as_u64()),
            token_type: val
                .get("token_type")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            message: None,
        });
    }
    let err = val.get("error").and_then(|v| v.as_str()).unwrap_or("");
    if err == "authorization_pending" || err == "slow_down" {
        return Ok(CaoliaoOauthPoll {
            status: err.to_string(),
            access_token: None,
            refresh_token: None,
            expires_in: None,
            token_type: None,
            message: val
                .get("error_description")
                .and_then(|v| v.as_str())
                .map(str::to_string),
        });
    }
    Err(caoliao_error(&text, status.as_u16()))
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaoliaoContext {
    pub org_name: Option<String>,
    pub access_level: Option<String>,
}

#[tauri::command]
pub async fn caoliao_auth_context(token: String) -> Result<CaoliaoContext, String> {
    let res = open_rpc(&token, "auth/getContext", json!({})).await?;
    let data = res.get("data").cloned().unwrap_or(json!({}));
    let org = data
        .get("organization")
        .and_then(|o| o.get("name"))
        .and_then(|n| n.as_str())
        .map(str::to_string);
    let access = data
        .get("credential")
        .and_then(|c| c.get("access_level"))
        .and_then(|a| a.as_str())
        .map(str::to_string);
    Ok(CaoliaoContext {
        org_name: org,
        access_level: access,
    })
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaoliaoUploadQrResult {
    pub web_url: String,
    pub coding: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UploadMeta {
    method: String,
    url: String,
    headers: serde_json::Map<String, Value>,
}

async fn wait_asset_ready(token: &str, file_key: &str) -> Result<(), String> {
    for _ in 0..40 {
        let res = open_rpc(
            token,
            "assets/getUpload",
            json!({ "file_key": file_key }),
        )
        .await?;
        let state = res
            .get("data")
            .and_then(|d| d.get("state"))
            .and_then(|s| s.as_str())
            .unwrap_or("");
        if state == "temporary_available" {
            return Ok(());
        }
        if state == "failed" || state == "expired" {
            return Err("草料文件上传失败或已过期".into());
        }
        tokio::time::sleep(Duration::from_millis(800)).await;
    }
    Err("草料文件上传处理超时".into())
}

#[tauri::command]
pub async fn caoliao_upload_for_qr(
    token: String,
    filename: String,
    mime: String,
    data: String,
    kind: String,
) -> Result<CaoliaoUploadQrResult, String> {
    let raw = data.trim();
    let b64 = raw.split(',').last().unwrap_or(raw);
    let mut bytes =
        base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64).map_err(|e| format!("文件内容无效: {e}"))?;
    if bytes.is_empty() {
        return Err("文件内容为空".into());
    }
    if bytes.len() > 20 * 1024 * 1024 {
        return Err("草料单文件不能超过 20MB".into());
    }
    let mut fname = filename.trim().to_string();
    if fname.is_empty() {
        return Err("文件名无效".into());
    }
    let ext = file_ext(&fname);
    let audio = is_audio_ext(&ext) || mime.trim().to_ascii_lowercase().starts_with("audio/");
    if audio {
        let source_ext = if is_audio_ext(&ext) { ext } else { "mp3".to_string() };
        bytes = tokio::task::spawn_blocking({
            let bytes = bytes;
            move || audio_to_mp4(&bytes, &source_ext)
        })
        .await
        .map_err(|e| format!("音频转码任务失败: {e}"))??;
        if bytes.len() > 20 * 1024 * 1024 {
            return Err("转成 mp4 后超过草料 20MB 限制".into());
        }
    }
    let display_name = filename.trim().chars().take(80).collect::<String>();
    let upload_ext = if audio { "mp4".to_string() } else { file_ext(&fname) };
    fname = format!(
        "upload.{}",
        if upload_ext.chars().all(|ch| ch.is_ascii_alphanumeric()) && !upload_ext.is_empty() {
            upload_ext
        } else {
            "bin".to_string()
        }
    );
    let mime_type = if audio {
        "video/mp4".to_string()
    } else if mime.trim().is_empty() || mime.trim() == "application/octet-stream" {
        match file_ext(&fname).as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "pdf" => "application/pdf",
            "txt" => "text/plain",
            "csv" => "text/csv",
            "mp4" => "video/mp4",
            "mov" => "video/quicktime",
            "avi" => "video/x-msvideo",
            "flv" => "video/x-flv",
            "webm" => "video/webm",
            _ => "application/octet-stream",
        }
        .to_string()
    } else {
        mime.trim().to_string()
    };
    let idem_base = upload_idempotency_key(&fname, &bytes);
    let init = open_rpc(
        &token,
        "assets/requestUpload",
        json!({
            "file_name": fname,
            "mime_type": mime_type,
            "size": bytes.len(),
            "idempotency_key": idem_base
        }),
    )
    .await?;
    let data_v = init.get("data").ok_or("草料上传响应缺少 data")?;
    let file_key = data_v
        .get("file_key")
        .and_then(|v| v.as_str())
        .ok_or("草料上传响应缺少 file_key")?
        .to_string();
    let state = data_v.get("state").and_then(|v| v.as_str()).unwrap_or("");
    if state == "temporary_available" {
        // already uploaded (idempotent retry)
    } else {
        let upload = data_v
            .get("upload")
            .ok_or("草料上传响应缺少 upload")?;
        let meta: UploadMeta = serde_json::from_value(upload.clone())
            .map_err(|e| format!("解析上传地址失败: {e}"))?;
        if meta.method.to_ascii_uppercase() != "PUT" {
            return Err("不支持的上传方式".into());
        }
        let mut req = client()?.put(meta.url);
        for (k, v) in meta.headers {
            let key = k.to_ascii_lowercase();
            if key == "host" || key == "content-length" || key == "connection" || key == "transfer-encoding" {
                continue;
            }
            let val = match v {
                Value::String(s) => s,
                Value::Number(n) => n.to_string(),
                _ => continue,
            };
            req = req.header(k, val);
        }
        let resp = req
            .body(bytes.clone())
            .send()
            .await
            .map_err(|e| format!("上传到草料存储失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("上传到草料存储失败 (HTTP {})", resp.status().as_u16()));
        }
        wait_asset_ready(&token, &file_key).await?;
    }
    let comp_type = match kind.as_str() {
        "image" => "image",
        "media" => "file",
        _ => "file",
    };
    let create_body = |idem: String, asset_key: &str| {
        json!({
            "idempotency_key": idem,
            "name": display_name,
            "components": [{ "type": comp_type, "file_key": asset_key }]
        })
    };
    let create = match open_rpc(&token, "qrcodes/create", create_body(qr_idempotency_key(&file_key), &file_key)).await {
        Err(err) if err.contains("QRCODE_NOT_FOUND") => {
            open_rpc(&token, "qrcodes/create", create_body(fresh_qr_idempotency_key(&file_key), &file_key)).await?
        }
        Err(err) if err.contains("INVALID_FILE_ASSET") => {
            let millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let retry_key = format!("{idem_base}-{millis}");
            let retry = open_rpc(
                &token,
                "assets/requestUpload",
                json!({
                    "file_name": fname,
                    "mime_type": mime_type,
                    "size": bytes.len(),
                    "idempotency_key": retry_key
                }),
            )
            .await?;
            let retry_data = retry.get("data").ok_or("草料上传响应缺少 data")?;
            let retry_file_key = retry_data
                .get("file_key")
                .and_then(|v| v.as_str())
                .ok_or("草料上传响应缺少 file_key")?
                .to_string();
            if retry_data.get("state").and_then(|v| v.as_str()) != Some("temporary_available") {
                let upload = retry_data.get("upload").ok_or("草料上传响应缺少 upload")?;
                let meta: UploadMeta = serde_json::from_value(upload.clone())
                    .map_err(|e| format!("解析上传地址失败: {e}"))?;
                let mut req = client()?.put(meta.url);
                for (k, v) in meta.headers {
                    let key = k.to_ascii_lowercase();
                    if key == "host" || key == "content-length" || key == "connection" || key == "transfer-encoding" {
                        continue;
                    }
                    let val = match v {
                        Value::String(s) => s,
                        Value::Number(n) => n.to_string(),
                        _ => continue,
                    };
                    req = req.header(k, val);
                }
                let resp = req
                    .body(bytes.clone())
                    .send()
                    .await
                    .map_err(|e| format!("上传到草料存储失败: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("上传到草料存储失败 (HTTP {})", resp.status().as_u16()));
                }
                wait_asset_ready(&token, &retry_file_key).await?;
            }
            open_rpc(
                &token,
                "qrcodes/create",
                create_body(fresh_qr_idempotency_key(&retry_file_key), &retry_file_key),
            )
            .await?
        }
        other => other?,
    };
    let created = create.get("data").ok_or("建码响应缺少 data")?;
    let web_url = created
        .get("web_url")
        .and_then(|v| v.as_str())
        .ok_or("建码成功但未返回扫码网址")?
        .to_string();
    let coding = created
        .get("coding")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    Ok(CaoliaoUploadQrResult { web_url, coding })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaoliaoFormFieldInput {
    pub field_id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
}

fn safe_field_id(raw: &str, index: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' { ch } else { '_' })
        .collect();
    let cleaned = cleaned.trim_matches('_');
    if cleaned.is_empty() {
        format!("f{}", index + 1)
    } else {
        cleaned.chars().take(64).collect()
    }
}

#[tauri::command]
pub async fn caoliao_create_form_qr(
    token: String,
    name: String,
    fields: Vec<CaoliaoFormFieldInput>,
) -> Result<CaoliaoUploadQrResult, String> {
    let title = name.trim();
    if title.is_empty() {
        return Err("请填写表单名称".into());
    }
    if fields.is_empty() {
        return Err("请至少添加一个字段".into());
    }
    if fields.len() > 100 {
        return Err("表单字段不能超过 100 个".into());
    }
    let allowed = [
        "text", "textarea", "number", "date", "radio", "checkbox", "image", "file",
    ];
    let mut body_fields = Vec::new();
    for (index, field) in fields.iter().enumerate() {
        let label = field.name.trim();
        if label.is_empty() {
            return Err(format!("第 {} 个字段缺少名称", index + 1));
        }
        let kind = field.kind.trim();
        if !allowed.contains(&kind) {
            return Err(format!("「{label}」的字段类型不受支持"));
        }
        let mut item = json!({
            "field_id": safe_field_id(&field.field_id, index),
            "name": label,
            "type": kind,
            "required": field.required,
        });
        if kind == "radio" || kind == "checkbox" {
            let options: Vec<String> = field
                .options
                .iter()
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect();
            if options.is_empty() {
                return Err(format!("「{label}」需要至少一个选项"));
            }
            item["options"] = json!(options);
        }
        body_fields.push(item);
    }
    let fingerprint = serde_json::to_string(&body_fields).unwrap_or_default();
    let digest = sha256_hex(&[title.as_bytes(), fingerprint.as_bytes()]);
    let form_key = format!("xb-fm-{}", &digest[..32]);
    let created_form = open_rpc(
        &token,
        "forms/create",
        json!({
            "idempotency_key": form_key,
            "name": title.chars().take(100).collect::<String>(),
            "fields": body_fields,
        }),
    )
    .await?;
    let form_id = created_form
        .pointer("/data/form_id")
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .ok_or("草料已响应，但没有返回表单 ID")?
        .to_string();
    let qr_body = |idem: String| {
        json!({
            "idempotency_key": idem,
            "name": title.chars().take(80).collect::<String>(),
            "components": [{
                "type": "rich_text",
                "blocks": [{ "type": "paragraph", "text": "请填写下方表单。" }]
            }],
            "forms": [{ "form_id": form_id, "title": "填写表单" }]
        })
    };
    let qr_key = format!("xb-fq-{}", &digest[..32]);
    let create = match open_rpc(&token, "qrcodes/create", qr_body(qr_key)).await {
        Err(err) if err.contains("QRCODE_NOT_FOUND") => {
            let millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            open_rpc(&token, "qrcodes/create", qr_body(format!("xb-fq-{}-{millis}", &digest[..24]))).await?
        }
        other => other?,
    };
    let data = create.get("data").ok_or("建码响应缺少 data")?;
    let web_url = data
        .get("web_url")
        .and_then(|v| v.as_str())
        .ok_or("表单已创建，但没有返回扫码网址")?
        .to_string();
    let coding = data.get("coding").and_then(|v| v.as_str()).map(str::to_string);
    Ok(CaoliaoUploadQrResult { web_url, coding })
}