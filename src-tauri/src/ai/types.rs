use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct AiConfigOverride {
    pub provider: Option<String>,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AiChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiModelInfo {
    pub id: String,
}

pub(crate) struct ResolvedAi {
    pub(crate) api_key: String,
    pub(crate) base_url: String,
    pub(crate) model: String,
}
