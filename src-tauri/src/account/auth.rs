use super::client::{current_device_name, current_platform, request_json};
use super::types::CloudUser;
use reqwest::Method;
use serde_json::{json, Value};

#[tauri::command]
pub async fn cloud_send_code(email: String, purpose: String) -> Result<(), String> {
    let _: Value = request_json(
        Method::POST,
        "/api/cloud/auth/send-code",
        None,
        Some(json!({
            "email": email,
            "purpose": purpose,
        })),
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn cloud_register(
    username: String,
    password: String,
    confirm_password: Option<String>,
    code: Option<String>,
) -> Result<CloudUser, String> {
    request_json(
        Method::POST,
        "/api/cloud/auth/register",
        None,
        Some(json!({
            "username": username,
            "password": password,
            "confirmPassword": confirm_password,
            "code": code,
            "deviceName": current_device_name(),
            "platform": current_platform(),
        })),
    )
    .await
}

#[tauri::command]
pub async fn cloud_reset_password(
    email: String,
    password: String,
    code: String,
) -> Result<(), String> {
    let _: Value = request_json(
        Method::POST,
        "/api/cloud/auth/reset-password",
        None,
        Some(json!({
            "email": email,
            "password": password,
            "code": code,
        })),
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn cloud_change_password(token: String, password: String) -> Result<(), String> {
    let _: Value = request_json(
        Method::POST,
        "/api/cloud/auth/change-password",
        Some(&token),
        Some(json!({ "password": password })),
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn cloud_delete_account(token: String) -> Result<(), String> {
    let _: Value = request_json(Method::DELETE, "/api/cloud/auth/account", Some(&token), None).await?;
    Ok(())
}

#[tauri::command]
pub async fn cloud_login(username: String, password: String) -> Result<CloudUser, String> {
    request_json(
        Method::POST,
        "/api/cloud/auth/login",
        None,
        Some(json!({
            "username": username,
            "password": password,
            "deviceName": current_device_name(),
            "platform": current_platform(),
        })),
    )
    .await
}

#[tauri::command]
pub async fn cloud_logout(token: String) -> Result<(), String> {
    let _: Value = request_json(Method::POST, "/api/cloud/auth/logout", Some(&token), None).await?;
    Ok(())
}

#[tauri::command]
pub async fn cloud_me(token: String) -> Result<CloudUser, String> {
    request_json(Method::GET, "/api/cloud/auth/me", Some(&token), None).await
}
