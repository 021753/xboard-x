use parking_lot::Mutex;
use reqwest::Client;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::error::Error;
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

static INFLIGHT: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UptimeMonitor {
    pub id: String,
    pub name: String,
    pub url: String,
    pub interval_sec: i64,
    pub timeout_sec: i64,
    pub keyword: String,
    pub retries: i64,
    pub enabled: bool,
    pub channels: Vec<String>,
    pub status: String,
    pub latency_ms: Option<i64>,
    pub status_code: Option<i64>,
    pub message: String,
    pub fail_streak: i64,
    pub checked_at: i64,
    pub up_since: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UptimeBeat {
    pub ok: bool,
    pub status_code: Option<i64>,
    pub latency_ms: i64,
    pub message: String,
    pub at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotifyChannel {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub url: String,
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInput {
    pub id: Option<String>,
    pub name: String,
    pub url: String,
    pub interval_sec: Option<i64>,
    pub timeout_sec: Option<i64>,
    pub keyword: Option<String>,
    pub retries: Option<i64>,
    pub enabled: Option<bool>,
    pub channels: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelInput {
    pub id: Option<String>,
    pub name: String,
    pub kind: String,
    pub url: String,
    pub enabled: Option<bool>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

static SCHEMA_INIT: std::sync::OnceLock<()> = std::sync::OnceLock::new();

fn ensure_schema() -> Result<(), String> {
    if SCHEMA_INIT.get().is_some() {
        return Ok(());
    }
    let conn = crate::settings::open_app_db()?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS uptime_monitors (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            url TEXT NOT NULL,
            interval_sec INTEGER NOT NULL DEFAULT 60,
            timeout_sec INTEGER NOT NULL DEFAULT 10,
            keyword TEXT NOT NULL DEFAULT '',
            retries INTEGER NOT NULL DEFAULT 2,
            enabled INTEGER NOT NULL DEFAULT 1,
            channels TEXT NOT NULL DEFAULT '[]',
            status TEXT NOT NULL DEFAULT 'pending',
            latency_ms INTEGER,
            status_code INTEGER,
            message TEXT NOT NULL DEFAULT '',
            fail_streak INTEGER NOT NULL DEFAULT 0,
            checked_at INTEGER NOT NULL DEFAULT 0,
            up_since INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS uptime_beats (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            monitor_id TEXT NOT NULL,
            ok INTEGER NOT NULL,
            status_code INTEGER,
            latency_ms INTEGER NOT NULL,
            message TEXT NOT NULL,
            at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_uptime_beats_monitor ON uptime_beats(monitor_id, id);
        CREATE TABLE IF NOT EXISTS uptime_channels (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL,
            url TEXT NOT NULL,
            enabled INTEGER NOT NULL DEFAULT 1
        );",
    )
    .map_err(|e| format!("初始化监控表失败: {e}"))?;
    let _ = SCHEMA_INIT.set(());
    Ok(())
}

fn parse_channels(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

fn row_monitor(row: &rusqlite::Row<'_>) -> rusqlite::Result<UptimeMonitor> {
    let channels: String = row.get(8)?;
    Ok(UptimeMonitor {
        id: row.get(0)?,
        name: row.get(1)?,
        url: row.get(2)?,
        interval_sec: row.get(3)?,
        timeout_sec: row.get(4)?,
        keyword: row.get(5)?,
        retries: row.get(6)?,
        enabled: row.get::<_, i64>(7)? != 0,
        channels: parse_channels(&channels),
        status: row.get(9)?,
        latency_ms: row.get(10)?,
        status_code: row.get(11)?,
        message: row.get(12)?,
        fail_streak: row.get(13)?,
        checked_at: row.get(14)?,
        up_since: row.get(15)?,
    })
}

fn load_monitors() -> Result<Vec<UptimeMonitor>, String> {
    ensure_schema()?;
    let conn = crate::settings::open_app_db()?;
    let mut stmt = conn
        .prepare(
            "SELECT id, name, url, interval_sec, timeout_sec, keyword, retries, enabled, channels,
                    status, latency_ms, status_code, message, fail_streak, checked_at, up_since
             FROM uptime_monitors ORDER BY name COLLATE NOCASE",
        )
        .map_err(|e| format!("读取监控失败: {e}"))?;
    let rows = stmt
        .query_map([], row_monitor)
        .map_err(|e| format!("读取监控失败: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取监控失败: {e}"))
}

fn load_monitor(id: &str) -> Result<Option<UptimeMonitor>, String> {
    ensure_schema()?;
    let conn = crate::settings::open_app_db()?;
    conn.query_row(
        "SELECT id, name, url, interval_sec, timeout_sec, keyword, retries, enabled, channels,
                status, latency_ms, status_code, message, fail_streak, checked_at, up_since
         FROM uptime_monitors WHERE id = ?1",
        params![id],
        row_monitor,
    )
    .optional()
    .map_err(|e| format!("读取监控失败: {e}"))
}

fn save_monitor_state(m: &UptimeMonitor, beat_ok: bool) -> Result<(), String> {
    let conn = crate::settings::open_app_db()?;
    conn.execute(
        "UPDATE uptime_monitors SET
            status=?2, latency_ms=?3, status_code=?4, message=?5, fail_streak=?6, checked_at=?7, up_since=?8
         WHERE id=?1",
        params![
            m.id,
            m.status,
            m.latency_ms,
            m.status_code,
            m.message,
            m.fail_streak,
            m.checked_at,
            m.up_since,
        ],
    )
    .map_err(|e| format!("更新监控失败: {e}"))?;
    conn.execute(
        "INSERT INTO uptime_beats (monitor_id, ok, status_code, latency_ms, message, at) VALUES (?1,?2,?3,?4,?5,?6)",
        params![
            m.id,
            if beat_ok { 1 } else { 0 },
            m.status_code,
            m.latency_ms.unwrap_or(0),
            m.message,
            m.checked_at,
        ],
    )
    .map_err(|e| format!("写入心跳失败: {e}"))?;
    conn.execute(
        "DELETE FROM uptime_beats WHERE monitor_id = ?1 AND id NOT IN (
            SELECT id FROM uptime_beats WHERE monitor_id = ?1 ORDER BY id DESC LIMIT 120
        )",
        params![m.id],
    )
    .ok();
    Ok(())
}

fn normalize_url(raw: &str) -> Result<String, String> {
    let url = raw.trim().to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("地址需要以 http:// 或 https:// 开头".into());
    }
    if url.len() > 2000 {
        return Err("地址过长".into());
    }
    Ok(url)
}

fn clamp_i(v: i64, min: i64, max: i64) -> i64 {
    v.clamp(min, max)
}

struct Probe {
    ok: bool,
    code: Option<i64>,
    latency_ms: i64,
    message: String,
}

fn error_text(err: &impl Error) -> String {
    let mut msg = err.to_string();
    let mut src = err.source();
    while let Some(next) = src {
        let part = next.to_string();
        if !part.is_empty() && !msg.contains(&part) {
            msg.push_str("：");
            msg.push_str(&part);
        }
        src = next.source();
    }
    msg
}

async fn probe(url: &str, timeout_sec: i64, keyword: &str) -> Probe {
    crate::testing::mitm::init_crypto();
    let timeout = Duration::from_secs(timeout_sec.clamp(3, 60) as u64);
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        reqwest::header::ACCEPT,
        reqwest::header::HeaderValue::from_static(
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        ),
    );
    let client = match Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        )
        .default_headers(headers)
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return Probe {
                ok: false,
                code: None,
                latency_ms: 0,
                message: error_text(&e),
            }
        }
    };
    let started = Instant::now();
    let resp = client.get(url).send().await;
    let latency_ms = started.elapsed().as_millis() as i64;
    match resp {
        Err(e) => Probe {
            ok: false,
            code: None,
            latency_ms,
            message: if e.is_timeout() {
                "连接超时".into()
            } else {
                error_text(&e)
            },
        },
        Ok(resp) => {
            let code = resp.status().as_u16() as i64;
            let ok_status = (200..400).contains(&code);
            if !ok_status {
                return Probe {
                    ok: false,
                    code: Some(code),
                    latency_ms,
                    message: format!("HTTP {code}"),
                };
            }
            if keyword.is_empty() {
                return Probe {
                    ok: true,
                    code: Some(code),
                    latency_ms,
                    message: format!("HTTP {code}"),
                };
            }
            match resp.text().await {
                Ok(body) => {
                    let hit = body.contains(keyword);
                    Probe {
                        ok: hit,
                        code: Some(code),
                        latency_ms,
                        message: if hit {
                            format!("HTTP {code}")
                        } else {
                            "页面里没有期望的关键字".into()
                        },
                    }
                }
                Err(e) => Probe {
                    ok: false,
                    code: Some(code),
                    latency_ms,
                    message: format!("读取响应失败: {e}"),
                },
            }
        }
    }
}

fn load_channels(ids: &[String]) -> Vec<NotifyChannel> {
    let Ok(conn) = crate::settings::open_app_db() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for id in ids {
        if let Ok(Some(ch)) = conn
            .query_row(
                "SELECT id, name, kind, url, enabled FROM uptime_channels WHERE id = ?1",
                params![id],
                |row| {
                    Ok(NotifyChannel {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        kind: row.get(2)?,
                        url: row.get(3)?,
                        enabled: row.get::<_, i64>(4)? != 0,
                    })
                },
            )
            .optional()
        {
            if ch.enabled {
                out.push(ch);
            }
        }
    }
    out
}

fn clip(s: &str, n: usize) -> String {
    let mut t = s.trim().replace('\n', " ");
    if t.chars().count() > n {
        t = t.chars().take(n).collect();
        t.push('…');
    }
    t
}

async fn post_json(url: &str, body: Value) -> Result<(), String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("通知请求失败: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("通知返回 HTTP {status}: {}", clip(&text, 180)));
    }
    if let Ok(v) = serde_json::from_str::<Value>(&text) {
        let code = v.get("code").and_then(|c| c.as_i64()).or_else(|| v.get("StatusCode").and_then(|c| c.as_i64()));
        if let Some(code) = code {
            if code != 0 {
                let msg = v
                    .get("msg")
                    .or_else(|| v.get("StatusMessage"))
                    .and_then(|m| m.as_str())
                    .unwrap_or("通知被拒绝");
                return Err(msg.to_string());
            }
        }
    }
    Ok(())
}

fn event_body(m: &UptimeMonitor, prev: &str) -> Value {
    json!({
        "monitor": m.name,
        "url": m.url,
        "status": m.status,
        "prevStatus": prev,
        "statusCode": m.status_code,
        "latencyMs": m.latency_ms,
        "message": m.message,
        "time": m.checked_at,
    })
}

fn feishu_card(m: &UptimeMonitor, prev: &str) -> Value {
    let down = m.status != "up";
    let title = if down {
        format!("网站异常 · {}", m.name)
    } else {
        format!("网站已恢复 · {}", m.name)
    };
    let code = m.status_code.map(|c| c.to_string()).unwrap_or_else(|| "-".into());
    let latency = m.latency_ms.map(|n| format!("{n} ms")).unwrap_or_else(|| "-".into());
    let text = format!(
        "**地址**\n{}\n**状态**\n{} → {}\n**HTTP**\n{}\n**耗时**\n{}\n**说明**\n{}",
        m.url,
        if prev == "up" { "正常" } else if prev == "down" { "异常" } else { "未知" },
        if down { "异常" } else { "正常" },
        code,
        latency,
        clip(&m.message, 300),
    );
    json!({
        "msg_type": "interactive",
        "card": {
            "header": {
                "title": { "tag": "plain_text", "content": title },
                "template": if down { "red" } else { "green" }
            },
            "elements": [
                { "tag": "div", "text": { "tag": "lark_md", "content": text } }
            ]
        }
    })
}

async fn notify(m: &UptimeMonitor, prev: &str) {
    let channels = load_channels(&m.channels);
    for ch in channels {
        let body = if ch.kind == "feishu" {
            feishu_card(m, prev)
        } else {
            event_body(m, prev)
        };
        if let Err(e) = post_json(&ch.url, body).await {
            eprintln!("监控通知失败 [{}]: {e}", ch.name);
        }
    }
}

async fn run_check(app: Option<&AppHandle>, id: &str) {
    if !INFLIGHT.lock().insert(id.to_string()) {
        return;
    }
    if let Some(app) = app {
        let _ = app.emit("uptime-checking", id);
    }
    let result = async {
        let Some(mut m) = load_monitor(id)? else {
            return Ok::<(), String>(());
        };
        let prev = m.status.clone();
        let probe = probe(&m.url, m.timeout_sec, m.keyword.trim()).await;
        m.checked_at = now_ms();
        m.latency_ms = Some(probe.latency_ms);
        m.status_code = probe.code;
        m.message = clip(&probe.message, 240);
        if probe.ok {
            if prev != "up" {
                m.up_since = m.checked_at;
            }
            m.fail_streak = 0;
            m.status = "up".into();
        } else {
            m.fail_streak += 1;
            let need = m.retries.max(1);
            if prev == "down" || m.fail_streak >= need {
                m.status = "down".into();
                if prev != "down" {
                    m.message = format!("{}（连续 {} 次）", m.message, m.fail_streak);
                }
            } else {
                m.status = if prev == "pending" { "pending".into() } else { prev.clone() };
                m.message = format!("{}（{}/{}，未达告警次数）", clip(&probe.message, 180), m.fail_streak, need);
            }
        }
        let notify_down = m.status == "down" && prev != "down";
        let notify_up = m.status == "up" && prev == "down";
        save_monitor_state(&m, probe.ok)?;
        if let Some(app) = app {
            let _ = app.emit("uptime-beat", &m);
        }
        if notify_down || notify_up {
            notify(&m, &prev).await;
        }
        Ok(())
    }
    .await;
    INFLIGHT.lock().remove(id);
    if let Err(e) = result {
        eprintln!("监控检查失败: {e}");
    }
}

static WAKE_LOOP: std::sync::LazyLock<tokio::sync::Notify> =
    std::sync::LazyLock::new(tokio::sync::Notify::new);

pub fn init_on_startup(app: &AppHandle) {
    let _ = ensure_schema();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let mut next_sleep_ms: u64 = 15_000;
            if let Ok(Ok(list)) = tokio::task::spawn_blocking(load_monitors).await {
                let now = now_ms();
                for m in list {
                    if !m.enabled {
                        continue;
                    }
                    let interval_ms = m.interval_sec.max(5).saturating_mul(1000);
                    let elapsed = if m.checked_at == 0 {
                        interval_ms
                    } else {
                        now.saturating_sub(m.checked_at)
                    };
                    if elapsed >= interval_ms {
                        let id = m.id.clone();
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            run_check(Some(&app), &id).await;
                        });
                        next_sleep_ms = next_sleep_ms.min(interval_ms as u64);
                    } else {
                        let remain = (interval_ms - elapsed).max(1000) as u64;
                        next_sleep_ms = next_sleep_ms.min(remain);
                    }
                }
            }
            let dur = Duration::from_millis(next_sleep_ms.clamp(1000, 15_000));
            tokio::select! {
                _ = tokio::time::sleep(dur) => {}
                _ = WAKE_LOOP.notified() => {}
            }
        }
    });
}

#[tauri::command]
pub fn uptime_list() -> Result<Vec<UptimeMonitor>, String> {
    load_monitors()
}

#[tauri::command]
pub fn uptime_save(input: MonitorInput) -> Result<UptimeMonitor, String> {
    ensure_schema()?;
    let url = normalize_url(&input.url)?;
    let name = input.name.trim();
    if name.is_empty() {
        return Err("请填写名称".into());
    }
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let existing = load_monitor(&id)?;
    let channels = serde_json::to_string(&input.channels.clone().unwrap_or_else(|| existing.as_ref().map(|m| m.channels.clone()).unwrap_or_default()))
        .unwrap_or_else(|_| "[]".into());
    let interval = clamp_i(input.interval_sec.unwrap_or(60), 20, 86_400);
    let timeout = clamp_i(input.timeout_sec.unwrap_or(10), 3, 60);
    let retries = clamp_i(input.retries.unwrap_or(2), 1, 5);
    let enabled = input.enabled.unwrap_or(true);
    let keyword = input.keyword.unwrap_or_default().trim().to_string();
    let conn = crate::settings::open_app_db()?;
    if existing.is_some() {
        conn.execute(
            "UPDATE uptime_monitors SET name=?2, url=?3, interval_sec=?4, timeout_sec=?5, keyword=?6, retries=?7, enabled=?8, channels=?9 WHERE id=?1",
            params![id, name, url, interval, timeout, keyword, retries, enabled as i64, channels],
        )
        .map_err(|e| format!("保存监控失败: {e}"))?;
    } else {
        conn.execute(
            "INSERT INTO uptime_monitors (id, name, url, interval_sec, timeout_sec, keyword, retries, enabled, channels, status)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,'pending')",
            params![id, name, url, interval, timeout, keyword, retries, enabled as i64, channels],
        )
        .map_err(|e| format!("保存监控失败: {e}"))?;
    }
    WAKE_LOOP.notify_one();
    load_monitor(&id)?.ok_or_else(|| "保存后读取失败".into())
}

#[tauri::command]
pub fn uptime_delete(id: String) -> Result<(), String> {
    ensure_schema()?;
    let conn = crate::settings::open_app_db()?;
    conn.execute("DELETE FROM uptime_monitors WHERE id = ?1", params![id])
        .map_err(|e| format!("删除监控失败: {e}"))?;
    conn.execute("DELETE FROM uptime_beats WHERE monitor_id = ?1", params![id])
        .ok();
    Ok(())
}

#[tauri::command]
pub fn uptime_beats(id: String, limit: Option<i64>) -> Result<Vec<UptimeBeat>, String> {
    ensure_schema()?;
    let limit = limit.unwrap_or(40).clamp(1, 120);
    let conn = crate::settings::open_app_db()?;
    let mut stmt = conn
        .prepare(
            "SELECT ok, status_code, latency_ms, message, at FROM uptime_beats
             WHERE monitor_id = ?1 ORDER BY id DESC LIMIT ?2",
        )
        .map_err(|e| format!("读取心跳失败: {e}"))?;
    let rows = stmt
        .query_map(params![id, limit], |row| {
            Ok(UptimeBeat {
                ok: row.get::<_, i64>(0)? != 0,
                status_code: row.get(1)?,
                latency_ms: row.get(2)?,
                message: row.get(3)?,
                at: row.get(4)?,
            })
        })
        .map_err(|e| format!("读取心跳失败: {e}"))?;
    let mut list = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取心跳失败: {e}"))?;
    list.reverse();
    Ok(list)
}

#[tauri::command]
pub async fn uptime_check(app: AppHandle, id: String) -> Result<UptimeMonitor, String> {
    run_check(Some(&app), &id).await;
    load_monitor(&id)?.ok_or_else(|| "监控不存在".into())
}

#[tauri::command]
pub fn uptime_channels() -> Result<Vec<NotifyChannel>, String> {
    ensure_schema()?;
    let conn = crate::settings::open_app_db()?;
    let mut stmt = conn
        .prepare("SELECT id, name, kind, url, enabled FROM uptime_channels ORDER BY name COLLATE NOCASE")
        .map_err(|e| format!("读取通知失败: {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            Ok(NotifyChannel {
                id: row.get(0)?,
                name: row.get(1)?,
                kind: row.get(2)?,
                url: row.get(3)?,
                enabled: row.get::<_, i64>(4)? != 0,
            })
        })
        .map_err(|e| format!("读取通知失败: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取通知失败: {e}"))
}

#[tauri::command]
pub fn uptime_save_channel(input: ChannelInput) -> Result<NotifyChannel, String> {
    ensure_schema()?;
    let kind = match input.kind.as_str() {
        "feishu" => "feishu",
        "webhook" => "webhook",
        _ => return Err("通知类型只支持 webhook 或 feishu".into()),
    };
    let url = normalize_url(&input.url)?;
    let name = input.name.trim();
    if name.is_empty() {
        return Err("请填写通知名称".into());
    }
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let enabled = input.enabled.unwrap_or(true);
    let conn = crate::settings::open_app_db()?;
    conn.execute(
        "INSERT INTO uptime_channels (id, name, kind, url, enabled) VALUES (?1,?2,?3,?4,?5)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name, kind=excluded.kind, url=excluded.url, enabled=excluded.enabled",
        params![id, name, kind, url, enabled as i64],
    )
    .map_err(|e| format!("保存通知失败: {e}"))?;
    Ok(NotifyChannel {
        id,
        name: name.to_string(),
        kind: kind.into(),
        url,
        enabled,
    })
}

#[tauri::command]
pub fn uptime_delete_channel(id: String) -> Result<(), String> {
    ensure_schema()?;
    let conn = crate::settings::open_app_db()?;
    conn.execute("DELETE FROM uptime_channels WHERE id = ?1", params![id])
        .map_err(|e| format!("删除通知失败: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn uptime_test_channel(id: String) -> Result<String, String> {
    ensure_schema()?;
    let conn = crate::settings::open_app_db()?;
    let ch = conn
        .query_row(
            "SELECT id, name, kind, url, enabled FROM uptime_channels WHERE id = ?1",
            params![id],
            |row| {
                Ok(NotifyChannel {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    kind: row.get(2)?,
                    url: row.get(3)?,
                    enabled: row.get::<_, i64>(4)? != 0,
                })
            },
        )
        .optional()
        .map_err(|e| format!("读取通知失败: {e}"))?
        .ok_or_else(|| "通知不存在".to_string())?;
    let sample = UptimeMonitor {
        id: "test".into(),
        name: "测试通知".into(),
        url: "https://example.com".into(),
        interval_sec: 60,
        timeout_sec: 10,
        keyword: String::new(),
        retries: 1,
        enabled: true,
        channels: vec![ch.id.clone()],
        status: "up".into(),
        latency_ms: Some(32),
        status_code: Some(200),
        message: "这是一条测试通知，通道可用。".into(),
        fail_streak: 0,
        checked_at: now_ms(),
        up_since: now_ms(),
    };
    let body = if ch.kind == "feishu" {
        feishu_card(&sample, "pending")
    } else {
        event_body(&sample, "pending")
    };
    post_json(&ch.url, body).await?;
    Ok("已发送".into())
}
