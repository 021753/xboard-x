use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const CF_API_BASE: &str = "https://api.cloudflare.com/client/v4";

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct CfResponse<T> {
    success: bool,
    errors: Option<Vec<CfError>>,
    result: Option<T>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct CfError {
    code: Option<i64>,
    message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudflareCredentials {
    pub api_token: String,
    pub zone_id: String,
    pub domain: String,
    #[serde(default)]
    pub account_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[allow(dead_code)]
pub struct CloudflareConfigStatus {
    pub zone_ok: bool,
    pub dns_ok: bool,
    pub tunnel_ok: bool,
    pub zone_name: Option<String>,
    pub account_id: Option<String>,
    pub message: String,
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let a = chunk[0] as u32;
        let b = chunk.get(1).copied().unwrap_or(0) as u32;
        let c = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (a << 16) | (b << 8) | c;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub struct CloudflareClient {
    client: Client,
    token: String,
    zone_id: String,
}

impl CloudflareClient {
    pub fn new(token: &str, zone_id: &str) -> Self {
        let client = Client::builder()
            .connect_timeout(std::time::Duration::from_secs(15))
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            token: token.to_string(),
            zone_id: zone_id.to_string(),
        }
    }

    pub fn zone_id(&self) -> &str {
        &self.zone_id
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        let url = format!("{CF_API_BASE}{path}");
        let resp = self
            .client
            .get(&url)
            .header(AUTHORIZATION, format!("Bearer {}", self.token))
            .header(CONTENT_TYPE, "application/json")
            .send()
            .await
            .map_err(|_| "云端服务请求失败，请稍后重试".to_string())?;
        self.parse(path, resp).await
    }

    pub async fn post<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, String> {
        let url = format!("{CF_API_BASE}{path}");
        let resp = self
            .client
            .post(&url)
            .header(AUTHORIZATION, format!("Bearer {}", self.token))
            .header(CONTENT_TYPE, "application/json")
            .json(body)
            .send()
            .await
            .map_err(|_| "云端服务请求失败，请稍后重试".to_string())?;
        self.parse(path, resp).await
    }

    pub async fn delete<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        let url = format!("{CF_API_BASE}{path}");
        let resp = self
            .client
            .delete(&url)
            .header(AUTHORIZATION, format!("Bearer {}", self.token))
            .header(CONTENT_TYPE, "application/json")
            .send()
            .await
            .map_err(|_| "云端服务请求失败，请稍后重试".to_string())?;
        self.parse(path, resp).await
    }

    async fn parse<T: DeserializeOwned>(
        &self,
        path: &str,
        resp: reqwest::Response,
    ) -> Result<T, String> {
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|_| "云端服务请求失败，请稍后重试".to_string())?;
        if !status.is_success() {
            return Err(summarize_cf_error(path, &text));
        }
        let cf: CfResponse<T> = serde_json::from_str(&text)
            .map_err(|_| "云端服务请求失败，请稍后重试".to_string())?;
        if !cf.success {
            return Err(summarize_cf_error(path, &text));
        }
        cf.result
            .ok_or_else(|| "云端服务请求失败，请稍后重试".to_string())
    }
}

fn summarize_cf_error(path: &str, body: &str) -> String {
    let detail = format!("{path} {body}").to_lowercase();
    if detail.contains("tunnel with this name")
        || detail.contains("already have a tunnel")
        || detail.contains("1013")
        || detail.contains("409")
    {
        return "隧道名称已存在，请更换名称".into();
    }
    if detail.contains("authentication")
        || detail.contains("10000")
        || detail.contains("unauthorized")
        || detail.contains("9109")
    {
        return "云端服务配置异常，请稍后重试".into();
    }
    if detail.contains("dns_records") || detail.contains("dns") {
        if detail.contains("already exists") || detail.contains("81057") {
            return "该域名记录已存在，请更换子域名".into();
        }
        return "域名配置失败，请稍后重试".into();
    }
    if detail.contains("cfd_tunnel") || detail.contains("tunnel") {
        return "云端隧道操作失败，请稍后重试".into();
    }
    "云端服务请求失败，请稍后重试".into()
}

pub fn user_facing(err: &str) -> String {
    let lower = err.to_lowercase();
    if lower.contains("cloudflare")
        || lower.contains("cloudflared")
        || lower.contains("cfd_tunnel")
        || lower.contains("cfargotunnel")
        || lower.contains("api token")
        || lower.contains("zone_id")
        || lower.contains("zone id")
    {
        return summarize_cf_error("", err);
    }
    if lower.contains("未找到") && (lower.contains("cloudflared") || lower.contains("隧道核心")) {
        return "正在准备隧道核心，请稍后重试".into();
    }
    err.to_string()
}

#[derive(Debug, Serialize)]
struct CreateTunnelBody {
    name: String,
    tunnel_secret: String,
}

#[derive(Debug, Deserialize)]
pub struct CfTunnelResult {
    pub id: String,
    pub name: String,
    pub credentials_file: Option<CfCredentials>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct CfCredentials {
    #[serde(rename = "AccountTag")]
    pub account_tag: String,
    #[serde(rename = "TunnelID")]
    pub tunnel_id: String,
    #[serde(rename = "TunnelName")]
    pub tunnel_name: String,
    #[serde(rename = "TunnelSecret")]
    pub tunnel_secret: String,
}

pub async fn create_named_tunnel(
    client: &CloudflareClient,
    name: &str,
    stored_account_id: Option<&str>,
) -> Result<CfTunnelResult, String> {
    match create_tunnel_once(client, name, stored_account_id).await {
        Ok(result) => Ok(result),
        Err(e) if is_name_conflict(&e) => {
            let _ = delete_named_tunnels(client, name, stored_account_id).await;
            create_tunnel_once(client, name, stored_account_id).await
        }
        Err(e) => Err(e),
    }
}

async fn create_tunnel_once(
    client: &CloudflareClient,
    name: &str,
    stored_account_id: Option<&str>,
) -> Result<CfTunnelResult, String> {
    let mut secret_bytes = [0u8; 32];
    secret_bytes[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    secret_bytes[16..].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    let secret = encode_base64(&secret_bytes);

    let account_id = get_account_id(client, stored_account_id).await?;
    let body = CreateTunnelBody {
        name: name.to_string(),
        tunnel_secret: secret.clone(),
    };
    let path = format!("/accounts/{account_id}/cfd_tunnel");
    let mut result: CfTunnelResult = client.post(&path, &body).await?;
    if result.credentials_file.is_none() {
        result.credentials_file = Some(CfCredentials {
            account_tag: account_id,
            tunnel_id: result.id.clone(),
            tunnel_name: result.name.clone(),
            tunnel_secret: secret,
        });
    }
    Ok(result)
}

fn is_name_conflict(err: &str) -> bool {
    let detail = err.to_lowercase();
    detail.contains("tunnel with this name")
        || detail.contains("already have a tunnel")
        || detail.contains("[1013]")
        || detail.contains("409 conflict")
}

pub async fn delete_named_tunnels(
    client: &CloudflareClient,
    name: &str,
    stored_account_id: Option<&str>,
) -> Result<(), String> {
    let account_id = get_account_id(client, stored_account_id).await?;
    #[derive(Debug, Deserialize)]
    struct CfTunnelSummary {
        id: String,
        #[serde(default)]
        name: String,
    }
    for is_deleted in ["false", "true"] {
        let path = format!(
            "/accounts/{account_id}/cfd_tunnel?name={name}&is_deleted={is_deleted}&per_page=50"
        );
        let listed: Vec<CfTunnelSummary> = match client.get(&path).await {
            Ok(rows) => rows,
            Err(_) => continue,
        };
        for item in listed.into_iter().filter(|t| t.name == name) {
            let del_path = format!(
                "/accounts/{account_id}/cfd_tunnel/{}?cascade=true",
                item.id
            );
            let _ = client.delete::<CfTunnelResult>(&del_path).await;
        }
    }
    Ok(())
}

pub async fn delete_cloud_tunnel(
    client: &CloudflareClient,
    tunnel_id: &str,
    stored_account_id: Option<&str>,
) -> Result<(), String> {
    let account_id = get_account_id(client, stored_account_id).await?;
    let path = format!("/accounts/{account_id}/cfd_tunnel/{tunnel_id}?cascade=true");
    let _ = client.delete::<CfTunnelResult>(&path).await;
    Ok(())
}

async fn get_account_id(
    client: &CloudflareClient,
    stored_account_id: Option<&str>,
) -> Result<String, String> {
    if let Some(id) = stored_account_id {
        let trimmed = id.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    if let Ok(id) = get_account_id_from_zone(client).await {
        return Ok(id);
    }
    get_account_id_from_accounts(client).await
}

async fn get_account_id_from_zone(client: &CloudflareClient) -> Result<String, String> {
    #[derive(Debug, Deserialize)]
    struct ZoneInfo {
        account: AccountRef,
    }
    #[derive(Debug, Deserialize)]
    struct AccountRef {
        id: String,
    }
    let zone: ZoneInfo = client.get(&format!("/zones/{}", client.zone_id())).await?;
    Ok(zone.account.id)
}

async fn get_account_id_from_accounts(client: &CloudflareClient) -> Result<String, String> {
    #[derive(Debug, Deserialize)]
    struct AccountInfo {
        id: String,
    }
    let accounts: Vec<AccountInfo> = client.get("/accounts").await?;
    accounts
        .first()
        .map(|a| a.id.clone())
        .ok_or_else(|| "云端服务配置异常，请稍后重试".into())
}

#[derive(Debug, Serialize)]
struct CreateDnsBody {
    #[serde(rename = "type")]
    record_type: String,
    name: String,
    content: String,
    proxied: bool,
    ttl: u32,
}

#[derive(Debug, Deserialize)]
pub struct DnsRecord {
    pub id: String,
}

pub async fn create_dns(
    client: &CloudflareClient,
    subdomain: &str,
    tunnel_id: &str,
) -> Result<DnsRecord, String> {
    let body = CreateDnsBody {
        record_type: "CNAME".to_string(),
        name: subdomain.to_string(),
        content: format!("{tunnel_id}.cfargotunnel.com"),
        proxied: true,
        ttl: 1,
    };
    client
        .post(&format!("/zones/{}/dns_records", client.zone_id()), &body)
        .await
}

pub async fn delete_dns(client: &CloudflareClient, record_id: &str) -> Result<(), String> {
    let path = format!("/zones/{}/dns_records/{record_id}", client.zone_id());
    let _ = client.delete::<DnsRecord>(&path).await;
    Ok(())
}

#[allow(dead_code)]
pub async fn verify_config(creds: &CloudflareCredentials) -> CloudflareConfigStatus {
    let client = CloudflareClient::new(&creds.api_token, &creds.zone_id);
    let mut zone_ok = false;
    let mut dns_ok = false;
    let mut tunnel_ok = false;
    let mut zone_name = None;
    let mut resolved_account_id = creds.account_id.clone().filter(|s| !s.trim().is_empty());
    let mut messages = Vec::new();

    #[derive(Deserialize)]
    struct ZoneInfo {
        name: String,
        account: AccountRef,
    }
    #[derive(Deserialize)]
    struct AccountRef {
        id: String,
    }

    match client
        .get::<ZoneInfo>(&format!("/zones/{}", creds.zone_id))
        .await
    {
        Ok(z) => {
            zone_ok = true;
            zone_name = Some(z.name.clone());
            messages.push(format!("Zone 可读: {}", z.name));
            if resolved_account_id.is_none() {
                resolved_account_id = Some(z.account.id);
            }
        }
        Err(e) => messages.push(format!("Zone 不可读: {e}")),
    }

    match client
        .get::<serde_json::Value>(&format!("/zones/{}/dns_records?per_page=1", creds.zone_id))
        .await
    {
        Ok(_) => {
            dns_ok = true;
            messages.push("DNS API 可用，创建时会自动绑定子域名".into());
        }
        Err(e) => messages.push(format!("DNS API 不可用: {e}，需手动添加 CNAME")),
    }

    if let Some(acc) = &resolved_account_id {
        match client
            .get::<Vec<serde_json::Value>>(&format!("/accounts/{acc}/cfd_tunnel"))
            .await
        {
            Ok(_) => {
                tunnel_ok = true;
                messages.push("Tunnel API 可用".into());
            }
            Err(e) => messages.push(format!("Tunnel API 不可用: {e}")),
        }
    }

    CloudflareConfigStatus {
        zone_ok,
        dns_ok,
        tunnel_ok,
        zone_name,
        account_id: resolved_account_id,
        message: messages.join("；"),
    }
}
