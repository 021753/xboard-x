use bytes::Bytes;
use futures_util::StreamExt;
use reqwest::Client;
use serde::Serialize;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::net::TcpStream;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetCheckItem {
    pub kind: String,
    pub target: String,
    pub ok: bool,
    pub elapsed_ms: u64,
    pub rtt_ms: Option<f64>,
    pub detail: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NetNode {
    pub area: String,
    pub place: String,
    pub network: String,
    pub kind: String,
    pub ok: bool,
    pub latency_ms: Option<f64>,
    pub loss: Option<f64>,
    pub detail: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NetIdentity {
    pub ip: String,
    pub location: String,
    pub asn: String,
    pub owner: String,
    pub ip_type: String,
    pub native: String,
    pub risk: f64,
    pub risk_label: String,
    pub share: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetReport {
    pub target: String,
    pub local: Vec<NetCheckItem>,
    pub nodes: Vec<NetNode>,
    pub identity: Option<NetIdentity>,
    pub verdict: String,
    pub notice: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SpeedTick {
    source: String,
    mbps: f64,
    done: bool,
    error: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedResult {
    pub down_mbps: Option<f64>,
    pub up_mbps: Option<f64>,
    pub down_samples: Vec<f64>,
    pub up_samples: Vec<f64>,
    pub down_error: String,
    pub up_error: String,
}

fn http_client() -> Result<Client, String> {
    build_client(Duration::from_secs(20), Duration::from_secs(8))
}

fn speed_client() -> Result<Client, String> {
    build_client(Duration::from_secs(8), Duration::from_secs(3))
}

fn probe_client() -> Result<Client, String> {
    build_client(Duration::from_secs(4), Duration::from_secs(2))
}

fn build_client(timeout: Duration, connect_timeout: Duration) -> Result<Client, String> {
    Client::builder()
        .timeout(timeout)
        .connect_timeout(connect_timeout)
        .redirect(reqwest::redirect::Policy::limited(4))
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36")
        .build()
        .map_err(|error| format!("创建请求失败: {error}"))
}

fn clean_target(raw: &str) -> Result<(String, Option<u16>), String> {
    let mut text = raw.trim();
    if text.is_empty() {
        return Err("请输入域名或 IP".into());
    }
    text = text
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    text = text.split(['/', '?', '#']).next().unwrap_or(text).trim();
    if text.is_empty()
        || text
            .chars()
            .any(|ch| !(ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | ':' | '[' | ']')))
    {
        return Err("地址里只能包含域名、IPv4 或 IPv6".into());
    }
    if let Some(host) = text.strip_prefix('[') {
        let Some((host, port)) = host.split_once("]:") else {
            return Ok((text.trim_matches(['[', ']']).to_string(), None));
        };
        let port = port.parse::<u16>().map_err(|_| "端口无效".to_string())?;
        return Ok((host.to_string(), Some(port)));
    }
    if text.matches(':').count() == 1 {
        let (host, port) = text.split_once(':').unwrap();
        if port.chars().all(|ch| ch.is_ascii_digit()) {
            let port = port.parse::<u16>().map_err(|_| "端口无效".to_string())?;
            if host.is_empty() {
                return Err("请输入域名或 IP".into());
            }
            return Ok((host.to_string(), Some(port)));
        }
    }
    Ok((text.to_string(), None))
}

fn numbers_in(line: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in line.chars() {
        if ch.is_ascii_digit() || (ch == '.' && !current.is_empty()) {
            current.push(ch);
        } else if !current.is_empty() {
            if let Ok(value) = current.parse::<f64>() {
                out.push(value);
            }
            current.clear();
        }
    }
    if let Ok(value) = current.parse::<f64>() {
        out.push(value);
    }
    out
}

fn parse_rtt(text: &str) -> Option<f64> {
    for line in text.lines().rev() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("min/avg") {
            let nums = numbers_in(line);
            if nums.len() >= 2 {
                return Some(nums[1]);
            }
        }
        if lower.contains("avg") || line.contains("平均") || (cfg!(windows) && lower.contains("ms") && lower.contains('=')) {
            let nums = numbers_in(line);
            if cfg!(windows) && nums.len() >= 3 {
                return Some(nums[2]);
            }
            if let Some(value) = nums.last() {
                return Some(*value);
            }
        }
    }
    None
}

fn ping_host(host: &str) -> NetCheckItem {
    let started = Instant::now();
    let mut cmd = crate::win_process::sys_cmd("ping");
    #[cfg(windows)]
    cmd.args(["-n", "1", "-w", "1500", host]);
    #[cfg(target_os = "macos")]
    cmd.args(["-c", "1", "-W", "1500", host]);
    #[cfg(all(not(windows), not(target_os = "macos")))]
    cmd.args(["-c", "1", "-W", "2", host]);
    match cmd.output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let rtt = parse_rtt(&text);
            let loss = text.lines().rev().find(|line| {
                line.contains("packet") || line.contains("丢失") || line.contains('%')
            });
            let time = text.lines().rev().find(|line| {
                line.to_ascii_lowercase().contains("avg") || line.contains("平均")
            });
            let detail = [loss, time]
                .into_iter()
                .flatten()
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(" · ");
            NetCheckItem {
                kind: "Ping".into(),
                target: host.to_string(),
                ok: out.status.success(),
                elapsed_ms: started.elapsed().as_millis() as u64,
                rtt_ms: rtt,
                detail: if !detail.is_empty() && !detail.contains('\u{FFFD}') {
                    detail
                } else if let Some(ms) = rtt {
                    format!("平均延迟 {ms:.0} ms")
                } else if out.status.success() {
                    "通".into()
                } else {
                    "不通".into()
                },
            }
        }
        Err(error) => NetCheckItem {
            kind: "Ping".into(),
            target: host.to_string(),
            ok: false,
            elapsed_ms: started.elapsed().as_millis() as u64,
            rtt_ms: None,
            detail: format!("无法执行 ping: {error}"),
        },
    }
}

async fn tcp_port(host: &str, port: u16) -> NetCheckItem {
    let started = Instant::now();
    let target = format!("{host}:{port}");
    let connected = tokio::time::timeout(Duration::from_secs(2), TcpStream::connect((host, port))).await;
    let (ok, detail) = match connected {
        Ok(Ok(_)) => (true, "端口可连接".to_string()),
        Ok(Err(error)) => (false, format!("连不上: {error}")),
        Err(_) => (false, "连接超时".to_string()),
    };
    let elapsed = started.elapsed().as_millis() as u64;
    NetCheckItem {
        kind: "TCP".into(),
        target,
        ok,
        elapsed_ms: elapsed,
        rtt_ms: if ok { Some(elapsed as f64) } else { None },
        detail,
    }
}

async fn http_probe(url: &str) -> NetCheckItem {
    let started = Instant::now();
    let result = match probe_client() {
        Ok(client) => client.get(url).send().await,
        Err(error) => {
            return NetCheckItem {
                kind: "HTTP".into(),
                target: url.to_string(),
                ok: false,
                elapsed_ms: 0,
                rtt_ms: None,
                detail: error,
            };
        }
    };
    let elapsed = started.elapsed().as_millis() as u64;
    match result {
        Ok(resp) => {
            let status = resp.status();
            NetCheckItem {
                kind: "HTTP".into(),
                target: url.to_string(),
                ok: status.is_success() || status.is_redirection(),
                elapsed_ms: elapsed,
                rtt_ms: Some(elapsed as f64),
                detail: format!("HTTP {}", status.as_u16()),
            }
        }
        Err(error) => NetCheckItem {
            kind: "HTTP".into(),
            target: url.to_string(),
            ok: false,
            elapsed_ms: elapsed,
            rtt_ms: None,
            detail: error.to_string(),
        },
    }
}

fn area_of(country: &str) -> &'static str {
    match country {
        "CN" => "国内",
        "HK" | "MO" | "TW" => "港澳台",
        _ => "海外",
    }
}

fn as_f64(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_i64().map(|n| n as f64))
        .or_else(|| value.as_u64().map(|n| n as f64))
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

fn parse_measurement(payload: &Value, kind: &str) -> Vec<NetNode> {
    let Some(rows) = payload.get("results").and_then(|item| item.as_array()) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|item| {
            let probe = item.get("probe")?;
            let result = item.get("result").unwrap_or(&Value::Null);
            let country = probe.get("country").and_then(|v| v.as_str()).unwrap_or("");
            let city = probe.get("city").and_then(|v| v.as_str()).unwrap_or("未知地点");
            let network = probe.get("network").and_then(|v| v.as_str()).unwrap_or("");
            let status = result.get("status").and_then(|v| v.as_str()).unwrap_or("failed");
            if kind == "ping" || kind == "tcp" {
                let avg = result.get("stats").and_then(|stats| as_f64(&stats["avg"]));
                let loss = result.get("stats").and_then(|stats| as_f64(&stats["loss"]));
                let ok = status == "finished" && avg.is_some() && loss.unwrap_or(100.0) < 100.0;
                let detail = if ok {
                    format!("丢包 {}%", loss.unwrap_or(0.0).round())
                } else {
                    result
                        .get("rawOutput")
                        .and_then(|v| v.as_str())
                        .unwrap_or("不通")
                        .lines()
                        .last()
                        .unwrap_or("不通")
                        .trim()
                        .to_string()
                };
                return Some(NetNode {
                    area: area_of(country).into(),
                    place: city.into(),
                    network: network.into(),
                    kind: (if kind == "tcp" { "tcp" } else { "ping" }).into(),
                    ok,
                    latency_ms: avg,
                    loss,
                    detail,
                });
            }
            let code = result.get("statusCode").and_then(as_f64);
            let total = result
                .get("timings")
                .and_then(|timings| as_f64(&timings["total"]));
            let ok = status == "finished" && code.is_some_and(|value| (200.0..400.0).contains(&value));
            let detail = match code {
                Some(value) => format!("HTTP {}", value as u16),
                None => result
                    .get("rawOutput")
                    .and_then(|v| v.as_str())
                    .or_else(|| result.get("error").and_then(|v| v.as_str()))
                    .unwrap_or("不通")
                    .to_string(),
            };
            Some(NetNode {
                area: area_of(country).into(),
                place: city.into(),
                network: network.into(),
                kind: kind.into(),
                ok,
                latency_ms: total,
                loss: None,
                detail,
            })
        })
        .collect()
}

async fn globalping(client: &Client, body: Value) -> Result<Value, String> {
    let created = client
        .post("https://api.globalping.io/v1/measurements")
        .json(&body)
        .send()
        .await
        .map_err(|error| format!("多地探测没有发出去: {error}"))?;
    let created: Value = created
        .json()
        .await
        .map_err(|error| format!("多地探测返回无法解析: {error}"))?;
    if let Some(message) = created.pointer("/error/message").and_then(|v| v.as_str()) {
        return Err(message.to_string());
    }
    let id = created
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "多地探测没有返回任务编号".to_string())?;
    let mut last = Value::Null;
    let started = Instant::now();
    let mut wait = Duration::from_millis(180);
    while started.elapsed() < Duration::from_secs(5) {
        tokio::time::sleep(wait).await;
        let response = client
            .get(format!("https://api.globalping.io/v1/measurements/{id}"))
            .send()
            .await
            .map_err(|error| format!("读取探测结果失败: {error}"))?;
        last = response
            .json()
            .await
            .map_err(|error| format!("探测结果无法解析: {error}"))?;
        if last.get("status").and_then(|v| v.as_str()) == Some("finished") {
            break;
        }
        wait = Duration::from_millis(320);
    }
    Ok(last)
}

fn locations(limits: &[(&str, u32)]) -> Value {
    limits
        .iter()
        .map(|(country, limit)| json!({"country": country, "limit": limit}))
        .collect()
}

fn slice_between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let index = text.find(start)? + start.len();
    let rest = text.get(index..)?;
    let end_at = rest.find(end)?;
    Some(rest.get(..end_at)?.trim())
}

fn risk_label(risk: f64) -> String {
    if risk <= 15.0 {
        "极度纯净"
    } else if risk <= 25.0 {
        "纯净"
    } else if risk <= 40.0 {
        "中性"
    } else if risk <= 50.0 {
        "轻微"
    } else if risk <= 70.0 {
        "稍高"
    } else {
        "极高"
    }
    .to_string()
}

async fn load_identity(client: &Client) -> Result<NetIdentity, String> {
    let fallback = client
        .get("https://ipv4.ping0.cc/geo/jsonp/ipv4cb")
        .send()
        .await
        .map_err(|error| format!("读取当前网络出口失败: {error}"))?
        .text()
        .await
        .map_err(|error| format!("读取当前网络出口失败: {error}"))?;
    let body = slice_between(&fallback, "ipv4cb(", ")").unwrap_or("");
    let parts = body
        .split(',')
        .map(|part| part.trim().trim_matches('"').to_string())
        .collect::<Vec<_>>();
    if parts.len() < 4 {
        return Err("没有解析到当前网络出口".into());
    }
    let ip = parts[0].clone();
    let profile = ip_profile(client, &ip).await;
    Ok(NetIdentity {
        ip,
        location: parts.get(1).cloned().unwrap_or_default(),
        asn: parts.get(2).cloned().unwrap_or_default(),
        owner: parts.get(3).cloned().unwrap_or_default(),
        ip_type: profile.0,
        native: profile.1,
        risk: profile.2,
        risk_label: profile.3,
        share: profile.4,
    })
}

async fn ip_profile(client: &Client, ip: &str) -> (String, String, f64, String, String) {
    let url = format!("https://proxycheck.io/v2/{ip}?vpn=1&asn=1&risk=1");
    let Ok(response) = client.get(url).send().await else {
        return (String::new(), String::new(), 0.0, String::new(), String::new());
    };
    let Ok(value) = response.json::<Value>().await else {
        return (String::new(), String::new(), 0.0, String::new(), String::new());
    };
    let Some(node) = value.get(ip) else {
        return (String::new(), String::new(), 0.0, String::new(), String::new());
    };
    let proxy = node.get("proxy").and_then(|item| item.as_str()).unwrap_or("no") != "no";
    let kind = node.get("type").and_then(|item| item.as_str()).unwrap_or("");
    let hosting = matches!(kind, "Hosting" | "Datacenter" | "VPN");
    let ip_type = if proxy {
        "代理 IP"
    } else if hosting {
        "IDC机房 IP"
    } else {
        "家庭宽带 IP"
    };
    let native = if proxy {
        String::new()
    } else if hosting {
        "广播 IP".to_string()
    } else {
        "原生 IP".to_string()
    };
    let Some(risk) = node.get("risk").and_then(as_f64) else {
        return (ip_type.to_string(), native, 0.0, String::new(), String::new());
    };
    let share = node
        .pointer("/devices/address")
        .and_then(as_f64)
        .filter(|count| *count > 0.0)
        .map(|count| count.round().to_string())
        .unwrap_or_default();
    (ip_type.to_string(), native, risk, risk_label(risk), share)
}

fn count_ok<'a>(nodes: impl IntoIterator<Item = &'a NetNode>, area: &str, kind: &str) -> (usize, usize) {
    let rows = nodes
        .into_iter()
        .filter(|node| node.area == area && node.kind == kind)
        .collect::<Vec<_>>();
    let ok = rows.iter().filter(|node| node.ok).count();
    (ok, rows.len())
}

fn verdict(nodes: &[NetNode], local: &[NetCheckItem], public_port: Option<u16>) -> String {
    let (cn_ok, cn_all) = count_ok(nodes, "国内", "ping");
    let (os_ok, os_all) = count_ok(nodes, "海外", "ping");
    let failed = nodes
        .iter()
        .filter(|node| node.kind == "ping" && node.area != "本机" && !node.ok)
        .map(|node| format!("{} {}", node.area, node.place))
        .collect::<Vec<_>>();
    let (https_cn_ok, https_cn_all) = count_ok(nodes, "国内", "https");
    let (https_os_ok, https_os_all) = count_ok(nodes, "海外", "https");
    let http80_fail = nodes.iter().filter(|node| node.kind == "http" && !node.ok).count();
    let http80_all = nodes.iter().filter(|node| node.kind == "http").count();
    let https_fail = nodes.iter().filter(|node| node.kind == "https" && !node.ok).count();
    let https_all = nodes.iter().filter(|node| node.kind == "https").count();
    let mut lines = Vec::new();
    if cn_all + os_all == 0 {
        lines.push("没有拿到多地 Ping 结果，下面只看本机。".to_string());
    } else if cn_ok == 0 && os_ok == 0 {
        lines.push("各地 Ping 都不通，更像目标机器或地址本身有问题。".to_string());
    } else if cn_all > 0 && cn_ok == 0 && os_ok > 0 {
        lines.push("海外能 Ping 通、国内不通，不像整机故障，更像国内这段线路的问题。".to_string());
    } else if os_all > 0 && os_ok == 0 && cn_ok > 0 {
        lines.push("国内能 Ping 通、海外不通，不像整机故障，更像国际线路的问题。".to_string());
    } else if !failed.is_empty() {
        lines.push(format!(
            "有 {} 个地区 Ping 不通（{}），其余正常，更像局部线路。",
            failed.len(),
            failed.into_iter().take(4).collect::<Vec<_>>().join("、")
        ));
    } else {
        lines.push("各地 Ping 都通，机器本身多半还在。".to_string());
    }
    if https_cn_all > 0 && https_os_all > 0 && https_cn_ok == 0 && https_os_ok > 0 {
        lines.push("国内打不开 443，海外可以打开，网站进程还在，问题出在国内访问这段。".to_string());
    }
    if http80_all > 0 && https_all > 0 && http80_fail == http80_all && https_fail == 0 {
        lines.push("80 不通、443 通。网站不通时要两个端口一起看，当前只开了 HTTPS。".to_string());
    } else if http80_all > 0 && https_all > 0 && http80_fail == 0 && https_fail == https_all {
        lines.push("443 不通、80 通。网站不通时要两个端口一起看，当前 HTTPS 没有起来。".to_string());
    } else     if http80_all > 0 && https_all > 0 && http80_fail == http80_all && https_fail == https_all {
        let ping_ok = local.iter().any(|item| item.kind == "Ping" && item.ok)
            || nodes.iter().any(|node| node.kind == "ping" && node.ok);
        if ping_ok {
            lines.push("能 Ping 通，但 80 和 443 都不通。检查网站进程、防火墙，以及安全组有没有放行这两个端口。".to_string());
        }
    }
    let tcp_rows = nodes.iter().filter(|node| node.kind == "tcp").collect::<Vec<_>>();
    let tcp_fail = tcp_rows.iter().filter(|node| !node.ok).count();
    if !tcp_rows.is_empty() && tcp_fail == tcp_rows.len() {
        lines.push("多地都连不上这个公网端口。NAT 要测映射后的公网端口，不要只测内网端口。".to_string());
    } else if tcp_fail > 0 {
        lines.push("这个公网端口只有部分地区能连上，更像局部线路，不是整机宕机。".to_string());
    }
    if let Some(port) = public_port {
        let hit = local.iter().find(|item| item.kind == "TCP" && item.target.ends_with(&format!(":{port}")));
        match hit {
            Some(item) if item.ok => lines.push(format!("本机连到公网端口 {port} 是通的。")),
            Some(_) => lines.push(format!("本机连不上公网端口 {port}。NAT 要测映射后的公网端口，不要只测内网端口。")),
            None => {}
        }
    }
    lines.join(" ")
}

async fn local_checks(host: String, ports: Vec<u16>) -> Vec<NetCheckItem> {
    let ping_name = host.clone();
    let failed_name = host.clone();
    let ping_task = tokio::task::spawn_blocking(move || ping_host(&ping_name));
    let tcp_task = async {
        let mut jobs = Vec::new();
        for port in ports {
            let host = host.clone();
            jobs.push(async move { tcp_port(&host, port).await });
        }
        futures_util::future::join_all(jobs).await
    };
    let http_url = format!("http://{host}/");
    let https_url = format!("https://{host}/");
    let (ping, tcp, http, https) = tokio::join!(ping_task, tcp_task, http_probe(&http_url), http_probe(&https_url));
    let mut items = vec![ping.unwrap_or_else(move |error| NetCheckItem {
        kind: "Ping".into(),
        target: failed_name,
        ok: false,
        elapsed_ms: 0,
        rtt_ms: None,
        detail: format!("Ping 任务失败: {error}"),
    })];
    items.extend(tcp);
    items.push(http);
    items.push(https);
    items
}

#[tauri::command]
pub async fn net_identity() -> Result<NetIdentity, String> {
    let client = http_client()?;
    load_identity(&client).await
}

#[tauri::command]
pub async fn net_scan(target: String, port: Option<u16>) -> Result<NetReport, String> {
    let (host, extra) = clean_target(&target)?;
    let public_port = port.or(extra).filter(|value| *value > 0);
    let mut ports = vec![80, 443];
    if let Some(value) = public_port {
        if !ports.contains(&value) {
            ports.push(value);
        }
    }
    let client = http_client()?;
    let ping_body = json!({
        "type": "ping",
        "target": host,
        "locations": locations(&[("CN", 3), ("HK", 1), ("JP", 1), ("US", 1)]),
        "measurementOptions": { "packets": 1 }
    });
    let http_body = json!({
        "type": "http",
        "target": host,
        "locations": locations(&[("CN", 2), ("HK", 1), ("US", 1)]),
        "measurementOptions": {
            "protocol": "HTTP",
            "port": 80,
            "request": { "method": "GET", "path": "/" }
        }
    });
    let https_body = json!({
        "type": "http",
        "target": host,
        "locations": locations(&[("CN", 2), ("HK", 1), ("US", 1)]),
        "measurementOptions": {
            "protocol": "HTTPS",
            "port": 443,
            "request": { "method": "GET", "path": "/" }
        }
    });
    let tcp_port_value = public_port.filter(|value| *value != 80 && *value != 443);
    let tcp_body = tcp_port_value.map(|value| json!({
        "type": "ping",
        "target": host,
        "locations": locations(&[("CN", 2), ("HK", 1), ("US", 1)]),
        "measurementOptions": { "packets": 1, "protocol": "TCP", "port": value }
    }));
    let local_task = local_checks(host.clone(), ports);
    let ping_task = globalping(&client, ping_body);
    let http_task = globalping(&client, http_body);
    let https_task = globalping(&client, https_body);
    let tcp_task = async {
        match tcp_body {
            Some(body) => globalping(&client, body).await,
            None => Ok(Value::Null),
        }
    };
    let identity_task = load_identity(&client);
    let (local, ping, http, https, tcp, identity) =
        tokio::join!(local_task, ping_task, http_task, https_task, tcp_task, identity_task);
    let mut notice = Vec::new();
    let mut nodes = Vec::new();
    match ping {
        Ok(payload) => nodes.extend(parse_measurement(&payload, "ping")),
        Err(error) => notice.push(format!("多地 Ping：{error}")),
    }
    match http {
        Ok(payload) => nodes.extend(parse_measurement(&payload, "http")),
        Err(error) => notice.push(format!("多地 80：{error}")),
    }
    match https {
        Ok(payload) => nodes.extend(parse_measurement(&payload, "https")),
        Err(error) => notice.push(format!("多地 443：{error}")),
    }
    match tcp {
        Ok(payload) => nodes.extend(parse_measurement(&payload, "tcp")),
        Err(error) => notice.push(format!("多地公网端口：{error}")),
    }
    if let Some(item) = local.iter().find(|item| item.kind == "Ping") {
        nodes.insert(
            0,
            NetNode {
                area: "本机".into(),
                place: "这台电脑".into(),
                network: "本地".into(),
                kind: "ping".into(),
                ok: item.ok,
                latency_ms: item.rtt_ms,
                loss: None,
                detail: item.detail.clone(),
            },
        );
    }
    let verdict_text = verdict(&nodes, &local, public_port);
    Ok(NetReport {
        target: host,
        local,
        nodes,
        identity: identity.ok(),
        verdict: verdict_text,
        notice: notice.join(" "),
    })
}

fn brief_speed(action: &str, error: &reqwest::Error) -> String {
    if error.is_timeout() {
        format!("{action}超时")
    } else if error.is_connect() {
        format!("{action}连不上")
    } else {
        format!("{action}没有完成")
    }
}

fn emit_speed(app: &AppHandle, source: &str, mbps: f64, done: bool) {
    let _ = app.emit(
        "net-speed",
        SpeedTick {
            source: source.into(),
            mbps,
            done,
            error: String::new(),
        },
    );
}

async fn sample_download(app: &AppHandle, request: reqwest::RequestBuilder) -> Result<(f64, Vec<f64>), String> {
    let response = request.send().await.map_err(|error| brief_speed("下行", &error))?;
    if !response.status().is_success() {
        return Err(format!("下行返回 HTTP {}", response.status().as_u16()));
    }
    let mut stream = response.bytes_stream();
    let started = Instant::now();
    let mut total = 0u64;
    let mut window = 0u64;
    let mut window_at = Instant::now();
    let mut samples = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| "下行中断".to_string())?;
        let size = chunk.len() as u64;
        total += size;
        window += size;
        if window_at.elapsed() >= Duration::from_millis(280) {
            let mbps = window as f64 * 8.0 / window_at.elapsed().as_secs_f64().max(0.05) / 1_000_000.0;
            samples.push(mbps);
            emit_speed(app, "down", mbps, false);
            window = 0;
            window_at = Instant::now();
        }
        if started.elapsed() >= Duration::from_secs(3) {
            break;
        }
    }
    let mbps = total as f64 * 8.0 / started.elapsed().as_secs_f64().max(0.05) / 1_000_000.0;
    emit_speed(app, "down", mbps, true);
    Ok((mbps, samples))
}

async fn sample_upload(app: &AppHandle) -> Result<(f64, Vec<f64>), String> {
    let client = speed_client()?;
    let chunk = Bytes::from(vec![0u8; 1024 * 1024]);
    let started = Instant::now();
    let mut total = 0u64;
    let mut window = 0u64;
    let mut window_at = Instant::now();
    let mut samples = Vec::new();
    let limit = Duration::from_secs(3);
    while started.elapsed() < limit {
        let response = match client
            .post("https://speed.cloudflare.com/__up")
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(chunk.clone())
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                if total == 0 {
                    return Err(brief_speed("上行", &error));
                }
                break;
            }
        };
        if !response.status().is_success() {
            if total == 0 {
                return Err(format!("上行返回 HTTP {}", response.status().as_u16()));
            }
            break;
        }
        let _ = response.bytes().await;
        let size = chunk.len() as u64;
        total += size;
        window += size;
        let mbps = window as f64 * 8.0 / window_at.elapsed().as_secs_f64().max(0.05) / 1_000_000.0;
        samples.push(mbps);
        emit_speed(app, "up", mbps, false);
        window = 0;
        window_at = Instant::now();
    }
    if total == 0 {
        return Err("上行没有传出数据".into());
    }
    let mbps = total as f64 * 8.0 / started.elapsed().as_secs_f64().max(0.05) / 1_000_000.0;
    emit_speed(app, "up", mbps, true);
    Ok((mbps, samples))
}

async fn measure_down(app: &AppHandle, client: &Client) -> Result<(f64, Vec<f64>), String> {
    sample_download(app, client.get("https://speed.cloudflare.com/__down?bytes=25000000")).await
}

fn fail_speed(app: &AppHandle, source: &str, error: String) -> (Option<f64>, Vec<f64>, String) {
    let _ = app.emit(
        "net-speed",
        SpeedTick {
            source: source.into(),
            mbps: 0.0,
            done: true,
            error: error.clone(),
        },
    );
    (None, Vec::new(), error)
}

#[tauri::command]
pub async fn net_speed(app: AppHandle) -> Result<SpeedResult, String> {
    let client = speed_client()?;
    let down = measure_down(&app, &client).await;
    let up = sample_upload(&app).await;
    let (down_mbps, down_samples, down_error) = match down {
        Ok((mbps, samples)) => (Some(mbps), samples, String::new()),
        Err(error) => fail_speed(&app, "down", error),
    };
    let (up_mbps, up_samples, up_error) = match up {
        Ok((mbps, samples)) => (Some(mbps), samples, String::new()),
        Err(error) => fail_speed(&app, "up", error),
    };
    Ok(SpeedResult {
        down_mbps,
        up_mbps,
        down_samples,
        up_samples,
        down_error,
        up_error,
    })
}

#[tauri::command]
pub async fn net_probe(target: String, ports: Vec<u16>) -> Result<Vec<NetCheckItem>, String> {
    let (host, extra) = clean_target(&target)?;
    let mut ports = ports.into_iter().filter(|port| *port > 0).collect::<Vec<_>>();
    if let Some(port) = extra {
        ports.push(port);
    }
    for port in [80, 443] {
        if !ports.contains(&port) {
            ports.push(port);
        }
    }
    ports.sort_unstable();
    ports.dedup();
    if ports.len() > 8 {
        return Err("一次最多检查 8 个端口".into());
    }
    Ok(local_checks(host, ports).await)
}
