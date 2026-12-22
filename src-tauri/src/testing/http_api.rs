use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::redirect::Policy;
use reqwest::{Client, Method};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Debug, Deserialize)]
pub struct HttpKv {
    pub key: String,
    pub value: String,
    pub enabled: Option<bool>,
    pub kind: Option<String>,
    #[serde(default, alias = "fileName")]
    pub file_name: Option<String>,
    #[serde(default, alias = "fileMime")]
    pub file_mime: Option<String>,
    #[serde(default, alias = "fileB64")]
    pub file_b64: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct HttpRequestReq {
    pub method: String,
    pub url: String,
    pub query: Option<Vec<HttpKv>>,
    pub headers: Option<Vec<HttpKv>>,
    pub body_kind: Option<String>,
    pub body_text: Option<String>,
    pub form: Option<Vec<HttpKv>>,
    pub timeout_ms: Option<u64>,
    pub follow_redirects: Option<bool>,
    pub ssl_verify: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct HttpHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Serialize)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub time_ms: u64,
    pub size: u64,
    pub headers: Vec<HttpHeader>,
    pub cookies: Vec<String>,
    pub content_type: String,
    pub body: String,
    pub is_binary: bool,
    pub http_version: String,
}

fn decode_b64(input: &str) -> Result<Vec<u8>, String> {
    fn val(c: u8) -> Option<u8> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        })
    }
    let raw = input.split(',').last().unwrap_or(input);
    let bytes: Vec<u8> = raw.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=').collect();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    let mut i = 0;
    while i < bytes.len() {
        let a = val(bytes[i]).ok_or_else(|| "文件内容无效".to_string())?;
        let b = if i + 1 < bytes.len() {
            val(bytes[i + 1]).ok_or_else(|| "文件内容无效".to_string())?
        } else {
            0
        };
        let c = if i + 2 < bytes.len() {
            val(bytes[i + 2]).ok_or_else(|| "文件内容无效".to_string())?
        } else {
            0
        };
        let d = if i + 3 < bytes.len() {
            val(bytes[i + 3]).ok_or_else(|| "文件内容无效".to_string())?
        } else {
            0
        };
        out.push((a << 2) | (b >> 4));
        if i + 2 < bytes.len() {
            out.push((b << 4) | (c >> 2));
        }
        if i + 3 < bytes.len() {
            out.push((c << 6) | d);
        }
        i += 4;
    }
    Ok(out)
}

fn enabled_kvs(list: &Option<Vec<HttpKv>>) -> Vec<(&str, &str)> {
    list.as_ref()
        .map(|rows| {
            rows.iter()
                .filter(|row| row.enabled.unwrap_or(true) && !row.key.trim().is_empty())
                .map(|row| (row.key.trim(), row.value.as_str()))
                .collect()
        })
        .unwrap_or_default()
}

fn status_text(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "",
    }
}

fn looks_binary(bytes: &[u8], content_type: &str) -> bool {
    let ct = content_type.to_ascii_lowercase();
    if ct.starts_with("text/")
        || ct.contains("json")
        || ct.contains("xml")
        || ct.contains("javascript")
        || ct.contains("urlencoded")
        || ct.contains("svg")
    {
        return false;
    }
    if ct.starts_with("image/") || ct.starts_with("audio/") || ct.starts_with("video/") || ct.contains("octet-stream") {
        return true;
    }
    let sample = &bytes[..bytes.len().min(800)];
    sample.iter().filter(|b| **b == 0).count() > 2
}

#[tauri::command]
pub async fn http_request(req: HttpRequestReq) -> Result<HttpResponse, String> {
    let method_raw = req.method.trim().to_ascii_uppercase();
    if method_raw.is_empty() {
        return Err("请选择请求方法".into());
    }
    let method = Method::from_bytes(method_raw.as_bytes()).map_err(|_| "不支持的请求方法".to_string())?;
    let mut url = req.url.trim().to_string();
    if url.is_empty() {
        return Err("请输入请求 URL".into());
    }
    if !url.contains("://") {
        url = format!("http://{url}");
    }

    let query = enabled_kvs(&req.query);
    if !query.is_empty() {
        let mut parsed = reqwest::Url::parse(&url).map_err(|e| format!("URL 无效: {e}"))?;
        {
            let mut pairs = parsed.query_pairs_mut();
            for (k, v) in query {
                pairs.append_pair(k, v);
            }
        }
        url = parsed.to_string();
    }

    let timeout = Duration::from_millis(req.timeout_ms.unwrap_or(30_000).clamp(1_000, 120_000));
    let follow = req.follow_redirects.unwrap_or(true);
    let ssl_verify = req.ssl_verify.unwrap_or(true);
    let client = Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(15))
        .danger_accept_invalid_certs(!ssl_verify)
        .redirect(if follow {
            Policy::limited(10)
        } else {
            Policy::none()
        })
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

    let mut builder = client.request(method.clone(), &url);
    let mut headers = HeaderMap::new();
    let mut has_content_type = false;
    for (k, v) in enabled_kvs(&req.headers) {
        if k.eq_ignore_ascii_case("content-type") {
            has_content_type = true;
        }
        let name = HeaderName::from_bytes(k.as_bytes()).map_err(|_| format!("无效请求头: {k}"))?;
        let value = HeaderValue::from_str(v).map_err(|_| format!("无效请求头值: {k}"))?;
        headers.append(name, value);
    }
    if !headers.is_empty() {
        builder = builder.headers(headers);
    }

    let kind = req.body_kind.as_deref().unwrap_or("none").to_ascii_lowercase();
    if !matches!(method, Method::GET | Method::HEAD) {
        match kind.as_str() {
            "json" | "text" | "raw" | "xml" | "file" => {
                let body = req.body_text.unwrap_or_default();
                if kind == "json" && !has_content_type {
                    builder = builder.header("Content-Type", "application/json");
                }
                if kind == "xml" && !has_content_type {
                    builder = builder.header("Content-Type", "application/xml");
                }
                if (kind == "text" || kind == "raw") && !has_content_type {
                    builder = builder.header("Content-Type", "text/plain; charset=utf-8");
                }
                if kind == "file" && !has_content_type {
                    builder = builder.header("Content-Type", "application/octet-stream");
                }
                builder = builder.body(body);
            }
            "urlencoded" | "form-urlencoded" => {
                let form = enabled_kvs(&req.form);
                builder = builder.form(&form);
            }
            "form" | "multipart" => {
                let mut form = reqwest::multipart::Form::new();
                for row in req.form.as_ref().into_iter().flatten() {
                    if !row.enabled.unwrap_or(true) || row.key.trim().is_empty() {
                        continue;
                    }
                    let kind = row.kind.as_deref().unwrap_or("text").to_ascii_lowercase();
                    if kind == "file" {
                        let b64 = row.file_b64.as_deref().unwrap_or("");
                        let bytes = decode_b64(b64)?;
                        let filename = row
                            .file_name
                            .clone()
                            .filter(|s| !s.trim().is_empty())
                            .or_else(|| {
                                let v = row.value.trim();
                                if v.is_empty() { None } else { Some(v.to_string()) }
                            })
                            .unwrap_or_else(|| "file".to_string());
                        let mut part = reqwest::multipart::Part::bytes(bytes).file_name(filename);
                        if let Some(mime) = row.file_mime.as_deref().filter(|s| !s.trim().is_empty()) {
                            part = part
                                .mime_str(mime)
                                .map_err(|e| format!("无效文件类型: {e}"))?;
                        }
                        form = form.part(row.key.trim().to_string(), part);
                    } else {
                        form = form.text(row.key.trim().to_string(), row.value.clone());
                    }
                }
                builder = builder.multipart(form);
            }
            _ => {}
        }
    }

    let started = Instant::now();
    let response = builder
        .send()
        .await
        .map_err(|e| format!("请求失败: {e}"))?;
    let time_ms = started.elapsed().as_millis() as u64;
    let http_version = match response.version() {
        reqwest::Version::HTTP_11 => "HTTP/1.1".to_string(),
        reqwest::Version::HTTP_2 => "h2".to_string(),
        reqwest::Version::HTTP_3 => "h3".to_string(),
        reqwest::Version::HTTP_10 => "HTTP/1.0".to_string(),
        _ => "HTTP".to_string(),
    };
    let status = response.status();
    let status_code = status.as_u16();
    let mut header_list = Vec::new();
    let mut cookies = Vec::new();
    let mut content_type = String::new();
    for (name, value) in response.headers().iter() {
        let key = name.as_str().to_string();
        let val = value.to_str().unwrap_or("").to_string();
        if key.eq_ignore_ascii_case("set-cookie") {
            cookies.push(val.clone());
        }
        if key.eq_ignore_ascii_case("content-type") {
            content_type = val.clone();
        }
        header_list.push(HttpHeader { name: key, value: val });
    }
    use futures_util::StreamExt;
    const MAX_RESP_BYTES: usize = 20 * 1024 * 1024;
    let mut bytes = Vec::new();
    let mut stream = response.bytes_stream();
    let mut exceeded = false;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("读取响应失败: {e}"))?;
        if bytes.len() + chunk.len() > MAX_RESP_BYTES {
            let remain = MAX_RESP_BYTES.saturating_sub(bytes.len());
            bytes.extend_from_slice(&chunk[..remain]);
            exceeded = true;
            break;
        }
        bytes.extend_from_slice(&chunk);
    }
    let size = bytes.len() as u64;
    let is_binary = looks_binary(&bytes, &content_type);
    let body = if is_binary {
        if exceeded {
            format!("[二进制内容，超过 {} 字节已截断]", size)
        } else {
            format!("[二进制内容，{} 字节]", size)
        }
    } else {
        let mut text = String::from_utf8_lossy(&bytes).into_owned();
        if text.len() > 800_000 {
            let mut end = 800_000;
            while end > 0 && !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            text.push_str("\n… 内容已截断");
        } else if exceeded {
            text.push_str("\n… 响应超过 20MB 已截断");
        }
        text
    };

    Ok(HttpResponse {
        status: status_code,
        status_text: status_text(status_code).to_string(),
        time_ms,
        size,
        headers: header_list,
        cookies,
        content_type,
        body,
        is_binary,
        http_version,
    })
}
