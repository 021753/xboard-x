use super::client::request_json;
use super::types::{CloudDevice, CloudLoginLog};
use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

#[tauri::command]
pub async fn cloud_list_devices(token: String) -> Result<Vec<CloudDevice>, String> {
    request_json(Method::GET, "/api/cloud/devices", Some(&token), None).await
}

#[tauri::command]
pub async fn cloud_revoke_device(token: String, device_id: String) -> Result<bool, String> {
    #[derive(Deserialize)]
    struct Resp {
        current: bool,
    }
    let resp: Resp = request_json(
        Method::POST,
        "/api/cloud/devices/revoke",
        Some(&token),
        Some(json!({ "device_id": device_id })),
    )
    .await?;
    Ok(resp.current)
}

#[tauri::command]
pub async fn cloud_list_login_logs(
    token: String,
    limit: Option<u32>,
) -> Result<Vec<CloudLoginLog>, String> {
    let n = limit.unwrap_or(30).clamp(1, 100);
    let path = format!("/api/cloud/login-logs?limit={n}");
    request_json(Method::GET, &path, Some(&token), None).await
}
