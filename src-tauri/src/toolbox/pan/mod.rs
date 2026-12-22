//! 网盘分享下载。协议按各网盘公开接口自行实现，不包含第三方下载器源码。
//! Cookie、refresh token、迅雷令牌只随请求发给对应网盘，不写入日志。

mod aliyun;
mod download;
mod quark;
mod xunlei;

use aliyun::*;
use download::*;
use quark::*;
use xunlei::*;

use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

pub(super) static CANCEL: LazyLock<Mutex<std::collections::HashMap<String, Arc<AtomicBool>>>> =
    LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));

pub(super) const QUARK_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) quark-cloud-drive/3.14.2 Chrome/112.0.5615.165 Electron/24.1.3.8 Safari/537.36 Channel/pckk_other_ch";
pub(super) const UC_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) uc-cloud-drive/2.5.20 Chrome/100.0.4896.160 Electron/18.3.5.4-b478491100 Safari/537.36 Channel/ucpan_other_ch";
pub(super) const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
pub(super) const XL_CLIENT_ID: &str = "Xqp0kJBXWhwaTpB6";
pub(super) const FILE_CAP: usize = 400;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanListReq {
    pub url: String,
    #[serde(default)]
    pub passcode: String,
    #[serde(default)]
    pub credential: String,
    #[serde(default)]
    pub parent_id: String,
    #[serde(default)]
    pub pass_token: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanFile {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    #[serde(default)]
    pub token: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanList {
    pub kind: String,
    pub share_id: String,
    pub pass_token: String,
    pub parent_id: String,
    pub files: Vec<PanFile>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanDownloadReq {
    pub url: String,
    #[serde(default)]
    pub passcode: String,
    #[serde(default)]
    pub credential: String,
    #[serde(default)]
    pub pass_token: String,
    pub save_dir: String,
    pub files: Vec<PanFile>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PanProgress {
    job_id: String,
    name: String,
    received: u64,
    total: u64,
    status: String,
    message: String,
    path: String,
    #[serde(default)]
    credential: String,
}

#[derive(Debug)]
pub(super) struct Share {
    kind: String,
    share_id: String,
    passcode: String,
}

pub(super) struct Drive {
    kind: &'static str,
    api: &'static str,
    ua: &'static str,
    referer: &'static str,
    origin: &'static str,
    pr: &'static str,
    ve: &'static str,
}

pub(super) fn drive(kind: &str) -> Result<Drive, String> {
    match kind {
        "quark" => Ok(Drive {
            kind: "quark",
            api: "https://drive-pc.quark.cn",
            ua: QUARK_UA,
            referer: "https://pan.quark.cn/",
            origin: "https://pan.quark.cn",
            pr: "ucpro",
            ve: "3.14.2",
        }),
        "uc" => Ok(Drive {
            kind: "uc",
            api: "https://pc-api.uc.cn",
            ua: UC_UA,
            referer: "https://drive.uc.cn/",
            origin: "https://drive.uc.cn",
            pr: "UCBrowser",
            ve: "1.8.8",
        }),
        "aliyun" => Ok(Drive {
            kind: "aliyun",
            api: "https://api.aliyundrive.com",
            ua: BROWSER_UA,
            referer: "https://www.alipan.com/",
            origin: "https://www.alipan.com",
            pr: "",
            ve: "",
        }),
        "xunlei" => Ok(Drive {
            kind: "xunlei",
            api: "https://api-pan.xunlei.com",
            ua: BROWSER_UA,
            referer: "https://pan.xunlei.com/",
            origin: "https://pan.xunlei.com",
            pr: "",
            ve: "",
        }),
        _ => Err("只支持夸克、UC、阿里云盘和迅雷的分享链接".into()),
    }
}

pub(super) fn api_client(ua: &str) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(40))
        .user_agent(ua)
        .redirect(reqwest::redirect::Policy::limited(8))
        .build()
        .map_err(|e| format!("初始化网络失败: {e}"))
}

pub(super) fn download_client(ua: &str) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(60 * 60 * 6))
        .user_agent(ua)
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|e| format!("初始化下载失败: {e}"))
}

pub(super) fn text_of(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

pub(super) fn num_of(v: &Value, key: &str) -> u64 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_u64().unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as u64),
        Some(Value::String(s)) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

pub(super) fn message_of(v: &Value) -> String {
    for key in ["message", "error_description", "msg", "error"] {
        if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
            if !s.is_empty() {
                return s.to_string();
            }
        }
    }
    String::new()
}

pub(super) fn code_bad(v: &Value) -> bool {
    match v.get("code") {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => {
            let s = s.trim();
            !(s.is_empty() || s == "0" || s.eq_ignore_ascii_case("ok"))
        }
        _ => false,
    }
}

pub(super) fn ensure_ok(v: &Value, action: &str) -> Result<(), String> {
    if code_bad(v) {
        let msg = message_of(v);
        let msg = if msg.is_empty() { "请求失败".to_string() } else { msg };
        return Err(format!("{action}：{msg}"));
    }
    Ok(())
}

pub(super) async fn read_json(resp: reqwest::Response) -> Result<Value, String> {
    let status = resp.status();
    let text = resp.text().await.map_err(|e| format!("读取网盘响应失败: {e}"))?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(format!("网盘接口没有返回内容（HTTP {status}）"));
    }
    if trimmed.starts_with('<') {
        return Err(format!("网盘接口返回了网页（HTTP {status}），请检查链接、Cookie 或令牌"));
    }
    let v: Value = serde_json::from_str(trimmed).map_err(|_| {
        let snip: String = trimmed.chars().take(160).collect();
        format!("无法解析网盘响应（HTTP {status}）：{snip}")
    })?;
    if !status.is_success() {
        let msg = message_of(&v);
        let extra = if msg.is_empty() { String::new() } else { format!("：{msg}") };
        return Err(format!("网盘接口失败（HTTP {status}）{extra}"));
    }
    Ok(v)
}

pub(super) fn one_line(s: &str) -> String {
    s.chars().filter(|c| *c != '\r' && *c != '\n').collect()
}

pub(super) fn cookie_header(raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    if raw.contains('=') {
        one_line(raw)
    } else {
        format!("__puus={}", one_line(raw))
    }
}

pub(super) fn cookie_value(cookie: &str, name: &str) -> String {
    for part in cookie.split(';') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix(name) {
            if let Some(v) = rest.strip_prefix('=') {
                return v.trim().to_string();
            }
        }
    }
    String::new()
}

pub(super) fn parse_input(raw: &str) -> Result<Share, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err("请粘贴分享链接".into());
    }
    let lower = text.to_ascii_lowercase();
    let kind = if lower.contains("quark.cn") {
        "quark"
    } else if lower.contains("uc.cn") {
        "uc"
    } else if lower.contains("alipan.com") || lower.contains("aliyundrive.com") {
        "aliyun"
    } else if lower.contains("xunlei.com") {
        "xunlei"
    } else if text.contains("/~") && !text.contains("/s/") {
        return Err("夸克口令不能直接解析，请打开分享后粘贴 pan.quark.cn/s/ 开头的链接".into());
    } else {
        return Err("只支持夸克、UC、阿里云盘和迅雷的分享链接".into());
    };
    let share_id = share_id_from(text).ok_or_else(|| {
        if text.contains("/~") {
            "夸克口令不能直接解析，请粘贴 pan.quark.cn/s/ 开头的链接".to_string()
        } else {
            "没有找到分享 ID，链接里需要有 /s/".to_string()
        }
    })?;
    Ok(Share {
        kind: kind.to_string(),
        passcode: passcode_from(text, &share_id),
        share_id,
    })
}

pub(super) fn share_id_from(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i..].starts_with(b"/s/") {
            let start = i + 3;
            let mut end = start;
            while end < bytes.len() {
                let c = bytes[end] as char;
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    end += 1;
                } else {
                    break;
                }
            }
            if end > start {
                return Some(text[start..end].to_string());
            }
        }
        i += 1;
    }
    None
}

pub(super) fn passcode_from(text: &str, share_id: &str) -> String {
    if let Some(code) = query_value(text, "pwd").or_else(|| query_value(text, "password")) {
        if code != share_id {
            return code;
        }
    }
    let markers = ["提取码", "提取碼", "访问码", "訪問碼", "密码", "密碼", "口令"];
    for marker in markers {
        if let Some(idx) = text.find(marker) {
            if let Some(code) = code_after(&text[idx + marker.len()..]) {
                if code != share_id {
                    return code;
                }
            }
        }
    }
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(rel) = lower[from..].find("pwd") {
        let idx = from + rel;
        let prev_ok = text[..idx]
            .chars()
            .next_back()
            .map(|c| !c.is_ascii_alphanumeric() && c != '/')
            .unwrap_or(true);
        if prev_ok {
            if let Some(code) = code_after(&text[idx + 3..]) {
                if code != share_id {
                    return code;
                }
            }
        }
        from = idx + 3;
    }
    String::new()
}

pub(super) fn query_value(text: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let lower = text.to_ascii_lowercase();
    let key_l = needle.to_ascii_lowercase();
    let idx = lower.find(&key_l)?;
    if idx > 0 {
        let prev = text[..idx].chars().next_back()?;
        if prev != '?' && prev != '&' && prev != ' ' && prev != '\n' {
            return None;
        }
    }
    code_after(&text[idx + needle.len()..])
}

pub(super) fn code_after(rest: &str) -> Option<String> {
    let rest = rest.trim_start_matches(|c: char| c == ':' || c == '：' || c == '=' || c.is_whitespace());
    let code: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).take(12).collect();
    if code.is_empty() { None } else { Some(code) }
}

pub(super) fn root_parent(kind: &str, parent: &str) -> String {
    if !parent.is_empty() && parent != "0" && parent != "root" {
        return parent.to_string();
    }
    match kind {
        "aliyun" => "root".into(),
        "xunlei" => String::new(),
        _ => "0".into(),
    }
}

pub(super) fn safe_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let s = s.trim().trim_matches('.').trim().to_string();
    if s.is_empty() { "download".into() } else { s }
}

pub(super) fn emit(app: &AppHandle, ev: PanProgress) {
    let _ = app.emit("pan-progress", ev);
}

pub(super) fn xunlei_device() -> String {
    if let Some(v) = crate::settings::get_setting("pan_xunlei_device") {
        let v = v.trim().to_string();
        if v.len() >= 16 {
            return v;
        }
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let _ = crate::settings::set_setting("pan_xunlei_device", &id);
    id
}

pub(super) fn xl_cred(raw: &str) -> (String, String) {
    let raw = raw.trim();
    let (token, captcha) = if let Some((a, b)) = raw.split_once('|') {
        (a.trim(), b.trim())
    } else {
        let lines: Vec<&str> = raw.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
        if lines.len() >= 2 {
            (lines[0], lines[1])
        } else {
            (raw, "")
        }
    };
    let token = token
        .strip_prefix("Bearer ")
        .or_else(|| token.strip_prefix("bearer "))
        .unwrap_or(token)
        .trim()
        .to_string();
    (token, captcha.to_string())
}

#[tauri::command]
pub async fn pan_list(req: PanListReq) -> Result<PanList, String> {
    list_share(&req).await
}

#[tauri::command]
pub async fn pan_download(app: AppHandle, req: PanDownloadReq) -> Result<String, String> {
    if req.save_dir.trim().is_empty() {
        return Err("请选择保存目录".into());
    }
    if req.files.is_empty() {
        return Err("请选择要下载的文件".into());
    }
    let id = uuid::Uuid::new_v4().to_string();
    let flag = Arc::new(AtomicBool::new(false));
    CANCEL.lock().insert(id.clone(), flag.clone());
    let job = id.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(err) = run_download(&app, &job, &flag, req).await {
            emit(
                &app,
                PanProgress {
                    job_id: job.clone(),
                    name: String::new(),
                    received: 0,
                    total: 0,
                    status: "error".into(),
                    message: err,
                    path: String::new(),
                    credential: String::new(),
                },
            );
        }
        CANCEL.lock().remove(&job);
    });
    Ok(id)
}

#[tauri::command]
pub fn pan_cancel(id: String) -> Result<(), String> {
    if let Some(flag) = CANCEL.lock().get(&id) {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

pub(super) async fn list_share(req: &PanListReq) -> Result<PanList, String> {
    let mut share = parse_input(&req.url)?;
    if !req.passcode.trim().is_empty() {
        share.passcode = req.passcode.trim().to_string();
    }
    let parent = root_parent(&share.kind, req.parent_id.trim());
    match share.kind.as_str() {
        "quark" | "uc" => quark_list(&share, &parent, &req.credential, &req.pass_token).await,
        "aliyun" => aliyun_list(&share, &parent, &req.pass_token).await,
        "xunlei" => xunlei_list(&share, &parent, &req.credential, &req.pass_token).await,
        _ => Err("不支持的网盘".into()),
    }
}

