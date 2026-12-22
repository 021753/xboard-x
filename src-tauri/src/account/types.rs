use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudUser {
    pub id: i64,
    pub username: String,
    pub nickname: Option<String>,
    pub token: String,
    pub plan_slug: String,
    pub plan_name: String,
    pub plan_expires_at: Option<String>,
    #[serde(default)]
    pub dev_conn_limit: i64,
    #[serde(default)]
    pub ops_conn_limit: i64,
    #[serde(default)]
    pub device_limit: i64,
    #[serde(default)]
    pub storage_mb: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudQuota {
    pub logged_in: bool,
    pub tier: String,
    pub plan_name: String,
    pub plan_expires_at: Option<String>,
    #[serde(default)]
    pub dev_conn_limit: i64,
    #[serde(default)]
    pub ops_conn_limit: i64,
    #[serde(default)]
    pub device_limit: i64,
    #[serde(default)]
    pub storage_mb: i64,
    #[serde(default)]
    pub guest_dev_conn_limit: i64,
    #[serde(default)]
    pub guest_ops_conn_limit: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudDevice {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub last_seen: Option<String>,
    pub current: bool,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudLoginLog {
    pub id: i64,
    pub action: String,
    pub device_name: String,
    pub platform: String,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudPlan {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub subtitle: String,
    pub price: f64,
    pub period_label: String,
    pub duration_days: Option<i64>,
    pub device_limit: i64,
    #[serde(default)]
    pub storage_mb: i64,
    #[serde(default)]
    pub dev_conn_limit: i64,
    #[serde(default)]
    pub ops_conn_limit: i64,
    pub features: Vec<String>,
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudAd {
    pub id: i64,
    pub title: String,
    pub slot: String,
    pub content: String,
    pub link: String,
    pub image: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CloudRelease {
    pub id: i64,
    pub version: String,
    pub platform: String,
    pub channel: String,
    pub filename: String,
    pub notes: String,
    pub force_update: bool,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub signature: String,
    pub download_url: String,
    pub local_download_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudNote {
    pub id: String,
    pub title: String,
    pub content: String,
    pub pinned: bool,
    pub deleted: bool,
    pub updated_ms: i64,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub parent_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudPayOrder {
    #[serde(default)]
    pub order_no: String,
    #[serde(default)]
    pub query_token: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub pay_type: String,
    #[serde(default)]
    pub payurl: String,
    #[serde(default)]
    pub qrcode: String,
    #[serde(default)]
    pub urlscheme: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudPayOrderStatus {
    #[serde(default)]
    pub order_no: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub plan_name: String,
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub pay_type: String,
    #[serde(default)]
    pub payurl: String,
    #[serde(default)]
    pub qrcode: String,
    #[serde(default)]
    pub license_code: String,
}
