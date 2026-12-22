use super::client::{request_json, url_encode};
use super::types::{CloudPayOrder, CloudPayOrderStatus, CloudPlan, CloudQuota, CloudUser};
use reqwest::Method;
use serde_json::json;

#[tauri::command]
pub async fn cloud_list_plans() -> Result<Vec<CloudPlan>, String> {
    request_json(Method::GET, "/api/cloud/plans", None, None).await
}

#[tauri::command]
pub async fn cloud_get_quota(token: Option<String>) -> Result<CloudQuota, String> {
    request_json(Method::GET, "/api/cloud/quota", token.as_deref(), None).await
}

#[tauri::command]
pub async fn cloud_redeem(token: String, code: String) -> Result<CloudUser, String> {
    request_json(
        Method::POST,
        "/api/cloud/redeem",
        Some(&token),
        Some(json!({ "code": code })),
    )
    .await
}

#[tauri::command]
pub async fn cloud_order_create(
    plan_id: i64,
    email: String,
    pay_type: String,
) -> Result<CloudPayOrder, String> {
    request_json(
        Method::POST,
        "/api/orders",
        None,
        Some(json!({
            "planId": plan_id,
            "email": email,
            "payType": pay_type,
        })),
    )
    .await
}

#[tauri::command]
pub async fn cloud_order_status(
    order_no: String,
    query_token: String,
) -> Result<CloudPayOrderStatus, String> {
    let path = format!(
        "/api/orders/{}?token={}",
        url_encode(order_no.trim()),
        url_encode(query_token.trim())
    );
    request_json(Method::GET, &path, None, None).await
}
