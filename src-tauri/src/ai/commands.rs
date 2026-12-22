use super::client::{chat_completions, fetch_models, resolve_ai};
use super::types::{AiChatMessage, AiConfigOverride, AiModelInfo};

#[tauri::command]
pub async fn ai_chat(
    messages: Vec<AiChatMessage>,
    cfg: Option<AiConfigOverride>,
    effort: Option<String>,
) -> Result<String, String> {
    if messages.is_empty() {
        return Err("消息不能为空".into());
    }
    let resolved = resolve_ai(cfg.as_ref())?;
    chat_completions(&resolved, &messages, effort.as_deref()).await
}

#[tauri::command]
pub async fn ai_test_connection(cfg: Option<AiConfigOverride>) -> Result<String, String> {
    let resolved = resolve_ai(cfg.as_ref())?;
    let ping = vec![AiChatMessage {
        role: "user".into(),
        content: "只回复 ok".into(),
    }];
    let _ = chat_completions(&resolved, &ping, None).await?;
    Ok(format!("连接成功，模型 {}", resolved.model))
}

#[tauri::command]
pub async fn ai_list_models(cfg: Option<AiConfigOverride>) -> Result<Vec<AiModelInfo>, String> {
    let resolved = resolve_ai(cfg.as_ref())?;
    fetch_models(&resolved).await
}
