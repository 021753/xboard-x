use super::{MAX_BODY, MitmFlow, MitmHeader, app_detect};
use http_body_util::BodyExt;
use hudsucker::{
    Body, HttpContext, HttpHandler, RequestOrResponse,
    hyper::{Request, Response, Version, header, http::uri::Scheme},
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

pub(super) fn header_list(map: &header::HeaderMap) -> Vec<MitmHeader> {
    map.iter()
        .map(|(k, v)| MitmHeader {
            name: k.to_string(),
            value: v.to_str().unwrap_or("").to_string(),
        })
        .collect()
}

pub(super) fn parse_query(url: &str) -> Vec<MitmHeader> {
    let Some(q) = url.split_once('?').map(|(_, rest)| rest.split('#').next().unwrap_or(rest)) else {
        return Vec::new();
    };
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (name, value) = p.split_once('=').unwrap_or((p, ""));
            MitmHeader {
                name: urlencoding::decode_or_raw(name),
                value: urlencoding::decode_or_raw(value),
            }
        })
        .collect()
}

mod urlencoding {
    pub fn decode_or_raw(s: &str) -> String {
        let bytes: Vec<u8> = {
            let mut out = Vec::new();
            let b = s.as_bytes();
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'%' && i + 2 < b.len() {
                    if let (Ok(h), Ok(l)) = (
                        u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 2]).unwrap_or(""), 16),
                        u8::from_str_radix(std::str::from_utf8(&b[i + 2..i + 3]).unwrap_or(""), 16),
                    ) {
                        out.push((h << 4) | l);
                        i += 3;
                        continue;
                    }
                }
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
            out
        };
        String::from_utf8(bytes).unwrap_or_else(|_| s.to_string())
    }
}

pub(super) fn parse_cookies(headers: &[MitmHeader]) -> Vec<MitmHeader> {
    headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("cookie"))
        .flat_map(|h| h.value.split(';'))
        .filter_map(|part| {
            let part = part.trim();
            if part.is_empty() {
                return None;
            }
            let (name, value) = part.split_once('=').unwrap_or((part, ""));
            Some(MitmHeader {
                name: name.trim().to_string(),
                value: value.trim().to_string(),
            })
        })
        .collect()
}

pub(super) fn preview_body(bytes: &[u8], content_type: &str, encoding: &str) -> (String, bool) {
    if encoding.contains("gzip") || encoding.contains("br") || encoding.contains("zstd") || encoding.contains("deflate")
    {
        return (format!("[{encoding} 压缩，{} 字节]", bytes.len()), true);
    }
    if bytes.is_empty() {
        return (String::new(), false);
    }
    let looks_text = content_type.starts_with("text/")
        || content_type.contains("json")
        || content_type.contains("xml")
        || content_type.contains("javascript")
        || content_type.contains("urlencoded")
        || content_type.contains("html")
        || std::str::from_utf8(bytes).is_ok();
    if looks_text {
        if let Ok(text) = std::str::from_utf8(bytes) {
            let mut s = text.to_string();
            if s.len() > 400_000 {
                let mut end = 400_000;
                while end > 0 && !s.is_char_boundary(end) {
                    end -= 1;
                }
                s.truncate(end);
                s.push_str("\n… 已截断");
            }
            return (s, false);
        }
    }
    (format!("[二进制 {} 字节]", bytes.len()), true)
}

pub(super) fn request_url(req: &Request<Body>) -> (String, String, String) {
    let uri = req.uri();
    let host = uri
        .host()
        .map(|s| s.to_string())
        .or_else(|| {
            req.headers()
                .get(header::HOST)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.split(':').next().unwrap_or(s).to_string())
        })
        .unwrap_or_default();
    if uri.scheme().is_some() && uri.host().is_some() {
        let scheme = uri.scheme_str().unwrap_or("http").to_string();
        return (uri.to_string(), host, scheme);
    }
    let host_hdr = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(&host);
    let path = uri
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or("/");
    let scheme = if uri.scheme() == Some(&Scheme::HTTP) {
        "http"
    } else {
        "https"
    };
    (format!("{scheme}://{host_hdr}{path}"), host, scheme.into())
}

pub(super) fn version_label(v: Version) -> String {
    match v {
        Version::HTTP_09 => "HTTP/0.9".into(),
        Version::HTTP_10 => "HTTP/1.0".into(),
        Version::HTTP_11 => "HTTP/1.1".into(),
        Version::HTTP_2 => "HTTP/2".into(),
        Version::HTTP_3 => "HTTP/3".into(),
        _ => format!("{v:?}"),
    }
}

pub(super) fn too_large(headers: &header::HeaderMap) -> bool {
    if let Some(ct) = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()) {
        let lower = ct.to_ascii_lowercase();
        if lower.contains("text/event-stream")
            || lower.contains("application/octet-stream")
            || lower.starts_with("video/")
            || lower.starts_with("audio/")
        {
            return true;
        }
    }
    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
    {
        return len > MAX_BODY;
    }
    // 无 Content-Length 且含 Transfer-Encoding: chunked 的大流/未知长度响应，若非文本/JSON/XML 则透传避免 OOM
    if headers
        .get(header::TRANSFER_ENCODING)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_ascii_lowercase().contains("chunked"))
        .unwrap_or(false)
    {
        let is_textual = headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|ct| {
                let l = ct.to_ascii_lowercase();
                l.starts_with("text/")
                    || l.contains("json")
                    || l.contains("xml")
                    || l.contains("javascript")
                    || l.contains("urlencoded")
            })
            .unwrap_or(false);
        if !is_textual {
            return true;
        }
    }
    false
}

#[derive(Clone)]
pub(super) struct CaptureHandler {
    pub(super) app: AppHandle,
    pub(super) paused: Arc<AtomicBool>,
    pub(super) capturing: Arc<AtomicBool>,
    pub(super) pending: std::collections::VecDeque<Pending>,
}

#[derive(Clone)]
pub(super) struct Pending {
    flow: MitmFlow,
    started: Instant,
}

impl HttpHandler for CaptureHandler {
    async fn handle_request(&mut self, ctx: &HttpContext, req: Request<Body>) -> RequestOrResponse {
        if !self.capturing.load(Ordering::Relaxed) {
            return req.into();
        }
        if req.method() == hudsucker::hyper::Method::CONNECT {
            return req.into();
        }
        let (url, host, scheme) = request_url(&req);
        let method = req.method().as_str().to_string();
        let http_version = version_label(req.version());
        let client = req
            .headers()
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .chars()
            .take(80)
            .collect::<String>();
        let headers = header_list(req.headers());
        let query = parse_query(&url);
        let cookies = parse_cookies(&headers);
        let content_type = req
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let encoding = req
            .headers()
            .get(header::CONTENT_ENCODING)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let skip_body = too_large(req.headers());
        let (rebuilt_req, req_body, req_is_binary, req_size) = if skip_body {
            let len = req
                .headers()
                .get(header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            (req, "[请求体过大，已跳过预览]".to_string(), true, len)
        } else {
            let (parts, body) = req.into_parts();
            let bytes = BodyExt::collect(body)
                .await
                .map(|c| c.to_bytes())
                .unwrap_or_default();
            let (preview, is_bin) = preview_body(&bytes, &content_type, &encoding);
            let len = bytes.len() as u64;
            (Request::from_parts(parts, Body::from(bytes.to_vec())), preview, is_bin, len)
        };
        let client_addr = ctx.client_addr;
        let app = tokio::task::spawn_blocking(move || app_detect::lookup(client_addr))
            .await
            .unwrap_or_default();
        let flow = MitmFlow {
            id: Uuid::new_v4().to_string(),
            at: chrono::Local::now().timestamp_millis(),
            phase: "request".into(),
            method,
            url,
            host,
            scheme,
            http_version,
            status: None,
            time_ms: None,
            size: Some(req_size),
            content_type,
            client,
            app_name: app.name,
            app_icon: app.icon,
            req_headers: headers,
            req_body,
            req_is_binary,
            query,
            cookies,
            res_headers: Vec::new(),
            res_body: String::new(),
            res_is_binary: false,
            res_cookies: Vec::new(),
            error: None,
        };
        if self.capturing.load(Ordering::Relaxed) && !self.paused.load(Ordering::Relaxed) {
            let _ = self.app.emit("mitm-flow", &flow);
        }
        if self.pending.len() >= 128 {
            self.pending.pop_front();
        }
        self.pending.push_back(Pending {
            flow,
            started: Instant::now(),
        });
        rebuilt_req.into()
    }

    async fn handle_response(&mut self, _ctx: &HttpContext, res: Response<Body>) -> Response<Body> {
        let Some(mut pending) = self.pending.pop_front() else {
            return res;
        };
        let status = res.status().as_u16();
        let http_version = version_label(res.version());
        let headers = header_list(res.headers());
        let content_type = res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let encoding = res
            .headers()
            .get(header::CONTENT_ENCODING)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let res_cookies = res
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok().map(|s| s.to_string()))
            .collect::<Vec<_>>();
        if too_large(res.headers()) {
            pending.flow.phase = "response".into();
            pending.flow.status = Some(status);
            pending.flow.http_version = http_version;
            pending.flow.time_ms = Some(pending.started.elapsed().as_millis() as u64);
            pending.flow.content_type = content_type;
            pending.flow.res_headers = headers;
            pending.flow.res_cookies = res_cookies;
            pending.flow.res_body = "[响应体过大，已跳过预览]".into();
            pending.flow.res_is_binary = true;
            if self.capturing.load(Ordering::Relaxed) && !self.paused.load(Ordering::Relaxed) {
                let _ = self.app.emit("mitm-flow", &pending.flow);
            }
            return res;
        }
        let (parts, body) = res.into_parts();
        let bytes = BodyExt::collect(body)
            .await
            .map(|c| c.to_bytes())
            .unwrap_or_default();
        let (res_body, res_is_binary) = preview_body(&bytes, &content_type, &encoding);
        pending.flow.phase = "response".into();
        pending.flow.status = Some(status);
        pending.flow.http_version = http_version;
        pending.flow.time_ms = Some(pending.started.elapsed().as_millis() as u64);
        pending.flow.size = Some(bytes.len() as u64);
        pending.flow.content_type = content_type;
        pending.flow.res_headers = headers;
        pending.flow.res_body = res_body;
        pending.flow.res_is_binary = res_is_binary;
        pending.flow.res_cookies = res_cookies;
        if self.capturing.load(Ordering::Relaxed) && !self.paused.load(Ordering::Relaxed) {
            let _ = self.app.emit("mitm-flow", &pending.flow);
        }
        Response::from_parts(parts, Body::from(bytes.to_vec()))
    }

    async fn handle_error(
        &mut self,
        _ctx: &HttpContext,
        err: hudsucker::hyper_util::client::legacy::Error,
    ) -> Response<Body> {
        if let Some(mut pending) = self.pending.pop_front() {
            pending.flow.phase = "error".into();
            pending.flow.error = Some(err.to_string());
            pending.flow.time_ms = Some(pending.started.elapsed().as_millis() as u64);
            if self.capturing.load(Ordering::Relaxed) && !self.paused.load(Ordering::Relaxed) {
                let _ = self.app.emit("mitm-flow", &pending.flow);
            }
        }
        Response::builder()
            .status(502)
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Body::from(format!("Xboard 代理错误: {err}")))
            .unwrap_or_else(|_| Response::new(Body::from("Bad Gateway")))
    }
}

