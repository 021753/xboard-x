use super::types::{AiChatMessage, AiConfigOverride, AiModelInfo, ResolvedAi};
use crate::settings;

fn default_base_url(provider: &str) -> &'static str {
    match provider {
        "openai" => "https://api.openai.com/v1",
        "qwen" => "https://dashscope.aliyuncs.com/compatible-mode/v1",
        _ => "https://api.deepseek.com",
    }
}

fn default_model(provider: &str) -> &'static str {
    match provider {
        "openai" => "gpt-4o-mini",
        "qwen" => "qwen-plus",
        _ => "deepseek-chat",
    }
}

pub(crate) fn resolve_ai(override_cfg: Option<&AiConfigOverride>) -> Result<ResolvedAi, String> {
    let stored = settings::get_settings().unwrap_or_default();
    let provider = override_cfg
        .and_then(|c| c.provider.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| stored.ai_provider.clone());
    let api_key = override_cfg
        .and_then(|c| c.api_key.clone())
        .unwrap_or_else(|| stored.ai_api_key.clone());
    let base_url = override_cfg
        .and_then(|c| c.base_url.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if stored.ai_base_url.trim().is_empty() {
                default_base_url(&provider).into()
            } else {
                stored.ai_base_url
            }
        });
    let model = override_cfg
        .and_then(|c| c.model.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if stored.ai_model.trim().is_empty() {
                default_model(&provider).into()
            } else {
                stored.ai_model
            }
        });

    let api_key = api_key.trim().to_string();
    let base_url = base_url.trim().trim_end_matches('/').to_string();
    let model = model.trim().to_string();
    if base_url.is_empty() {
        return Err("请先在设置中配置 AI Base URL".into());
    }
    if model.is_empty() {
        return Err("请先在设置中配置 AI 模型名称".into());
    }
    Ok(ResolvedAi {
        api_key,
        base_url,
        model,
    })
}

fn completions_url(base: &str) -> String {
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    }
}

fn models_url(base: &str) -> String {
    let trimmed = base.trim_end_matches('/');
    if trimmed.ends_with("/models") {
        return trimmed.to_string();
    }
    if let Some(prefix) = trimmed.strip_suffix("/chat/completions") {
        return format!("{prefix}/models");
    }
    format!("{trimmed}/models")
}

fn extract_error_message(status: reqwest::StatusCode, body: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(msg) = value
            .pointer("/error/message")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            return format!("AI 请求失败 ({status}): {msg}");
        }
        if let Some(msg) = value.get("message").and_then(|v| v.as_str()) {
            return format!("AI 请求失败 ({status}): {msg}");
        }
    }
    let snippet = body.trim();
    if snippet.is_empty() {
        format!("AI 请求失败 ({status})")
    } else {
        format!(
            "AI 请求失败 ({status}): {}",
            snippet.chars().take(240).collect::<String>()
        )
    }
}

fn extract_content(body: &str) -> Result<String, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("解析 AI 响应失败: {e}"))?;
    if let Some(content) = value.pointer("/choices/0/message/content") {
        if let Some(text) = content.as_str() {
            return Ok(text.to_string());
        }
        if let Some(arr) = content.as_array() {
            let text = arr
                .iter()
                .filter_map(|part| {
                    part.get("text")
                        .and_then(|v| v.as_str())
                        .or_else(|| part.as_str())
                })
                .collect::<Vec<_>>()
                .join("");
            if !text.is_empty() {
                return Ok(text);
            }
        }
    }
    Err("AI 没有返回可用内容".into())
}

static AI_HTTP_CLIENT: std::sync::LazyLock<reqwest::Client> = std::sync::LazyLock::new(|| {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .expect("初始化 AI HTTP 客户端失败")
});

pub(crate) async fn chat_completions(
    cfg: &ResolvedAi,
    messages: &[AiChatMessage],
    effort: Option<&str>,
) -> Result<String, String> {
    let mut payload = serde_json::json!({
        "model": cfg.model,
        "messages": messages,
        "stream": false,
    });
    if let Some(level) = effort
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "default")
    {
        payload["reasoning_effort"] = serde_json::json!(level);
    } else {
        payload["temperature"] = serde_json::json!(0.2);
    }

    let mut req = AI_HTTP_CLIENT
        .post(completions_url(&cfg.base_url))
        .header("Content-Type", "application/json")
        .json(&payload);
    if !cfg.api_key.is_empty() {
        req = req.bearer_auth(&cfg.api_key);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("调用 AI 接口失败: {e}"))?;

    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("读取 AI 响应失败: {e}"))?;
    if !status.is_success() {
        return Err(extract_error_message(status, &body));
    }
    extract_content(&body)
}

pub(crate) async fn fetch_models(cfg: &ResolvedAi) -> Result<Vec<AiModelInfo>, String> {
    let mut req = AI_HTTP_CLIENT
        .get(models_url(&cfg.base_url))
        .timeout(std::time::Duration::from_secs(20))
        .header("Content-Type", "application/json");
    if !cfg.api_key.is_empty() {
        req = req.bearer_auth(&cfg.api_key);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("拉取模型列表失败: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("读取模型列表失败: {e}"))?;
    if !status.is_success() {
        return Err(extract_error_message(status, &body));
    }
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("解析模型列表失败: {e}"))?;
    let mut models: Vec<AiModelInfo> = value
        .get("data")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    item.get("id")
                        .and_then(|v| v.as_str())
                        .map(|id| AiModelInfo { id: id.to_string() })
                })
                .collect()
        })
        .unwrap_or_default();
    models.sort_by(|a, b| a.id.to_lowercase().cmp(&b.id.to_lowercase()));
    models.dedup_by(|a, b| a.id == b.id);
    Ok(models)
}
