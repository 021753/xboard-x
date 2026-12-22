use super::client::{request_json, url_encode};
use super::types::{CloudAd, CloudNote, CloudRelease};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};

#[tauri::command]
pub async fn cloud_notes_pull(token: String) -> Result<Vec<CloudNote>, String> {
    request_json(Method::GET, "/api/cloud/notes/pull", Some(&token), None).await
}

#[tauri::command]
pub async fn cloud_notes_push(token: String, notes: Vec<CloudNote>) -> Result<usize, String> {
    #[derive(Deserialize)]
    struct Resp {
        count: usize,
    }
    let resp: Resp = request_json(
        Method::POST,
        "/api/cloud/notes/push",
        Some(&token),
        Some(json!({ "notes": notes })),
    )
    .await?;
    Ok(resp.count)
}

#[tauri::command]
pub async fn cloud_latest_release(
    platform: String,
    channel: String,
) -> Result<Option<CloudRelease>, String> {
    #[derive(Deserialize)]
    struct Resp {
        release: Option<CloudRelease>,
    }
    let path = format!(
        "/api/cloud/releases/latest?platform={}&channel={}",
        url_encode(&platform),
        url_encode(&channel)
    );
    let resp: Resp = request_json(Method::GET, &path, None, None).await?;
    Ok(resp.release)
}

#[tauri::command]
pub async fn cloud_list_ads() -> Result<Vec<CloudAd>, String> {
    request_json(Method::GET, "/api/cloud/ads", None, None).await
}

#[tauri::command]
pub async fn cloud_track_ad_click(ad_id: i64, source: Option<String>) -> Result<(), String> {
    let _: Value = request_json(
        Method::POST,
        "/api/cloud/ads/click",
        None,
        Some(json!({
            "ad_id": ad_id,
            "source": source.unwrap_or_else(|| "desktop".into()),
        })),
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn cloud_track_visit(
    path: String,
    page: Option<String>,
    referrer: Option<String>,
    visitor_id: Option<String>,
    username: Option<String>,
) -> Result<(), String> {
    let _: Value = request_json(
        Method::POST,
        "/api/cloud/visits/track",
        None,
        Some(json!({
            "path": path,
            "page": page.unwrap_or_default(),
            "referrer": referrer.unwrap_or_else(|| "直接访问".into()),
            "visitor_id": visitor_id.unwrap_or_default(),
            "username": username.unwrap_or_default(),
        })),
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn cloud_upload_image(
    filename: String,
    mime: String,
    data: String,
) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Resp {
        url: String,
    }
    let resp: Resp = request_json(
        Method::POST,
        "/api/cloud/upload",
        None,
        Some(json!({
            "filename": filename,
            "mime": mime,
            "data": data,
        })),
    )
    .await?;
    Ok(resp.url)
}
