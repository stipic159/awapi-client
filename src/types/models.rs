use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scope {
    #[serde(rename = "*")]
    All,
    #[serde(rename = "session:read")]
    SessionRead,
    #[serde(rename = "session:manage")]
    SessionManage,
    #[serde(rename = "messages:read")]
    MessagesRead,
    #[serde(rename = "messages:send")]
    MessagesSend,
    #[serde(rename = "messages:modify")]
    MessagesModify,
    #[serde(rename = "media:read")]
    MediaRead,
    #[serde(rename = "media:upload")]
    MediaUpload,
    #[serde(rename = "groups:read")]
    GroupsRead,
    #[serde(rename = "groups:manage")]
    GroupsManage,
    #[serde(rename = "contacts:read")]
    ContactsRead,
    #[serde(rename = "contacts:manage")]
    ContactsManage,
    #[serde(rename = "calls:manage")]
    CallsManage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct S3Config {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key: String,
    #[serde(default)]
    pub public_url_prefix: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Disconnected,
    Connecting,
    QrPending,
    PairCodePending,
    Connected,
    LoggedOut,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub name: String,
    pub phone_jid: Option<String>,
    pub proxy_url: Option<String>,
    pub webhook_url: Option<String>,
    pub webhook_secret: Option<String>,
    pub webhook_events: Vec<String>,
    pub emit_offline_history: bool,
    pub ignore_from_me: bool,
    pub auto_connect: bool,
    #[serde(default)]
    pub s3_config: Option<S3Config>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyRecord {
    pub id: String,
    pub url: String,
    pub label: Option<String>,
    pub enabled: bool,
    pub healthy: Option<bool>,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTokenRecord {
    pub id: String,
    pub session_id: String,
    pub name: String,
    pub token_prefix: String,
    pub scopes: Vec<Scope>,
    pub allowed_jids: Option<Vec<String>>,
    pub denied_jids: Option<Vec<String>>,
    pub rate_limit_per_min: Option<u32>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSessionResponse {
    pub session: SessionRecord,
    pub initial_token: String,
    pub token_record: SessionTokenRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTokenResponse {
    pub token: String,
    pub record: SessionTokenRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRuntimeStatus {
    pub session_id: String,
    pub name: String,
    pub state: SessionState,
    pub phone_jid: Option<String>,
    pub qr_code: Option<String>,
    pub pair_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrResponse {
    pub session_id: String,
    pub state: SessionState,
    pub qr_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageSentResponse {
    pub message_id: String,
    pub chat_jid: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupParticipantDto {
    pub jid: String,
    pub phone_number: Option<String>,
    pub is_admin: bool,
    pub is_super_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupOverviewDto {
    pub jid: String,
    pub subject: String,
    pub participant_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupInfoResponse {
    pub jid: String,
    pub subject: String,
    pub description: Option<String>,
    pub owner_jid: Option<String>,
    pub is_locked: bool,
    pub is_announce: bool,
    pub ephemeral_seconds: Option<u32>,
    pub participants: Vec<GroupParticipantDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupInviteLinkResponse {
    pub jid: String,
    pub invite_link: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OkResponse {
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairCodeResponse {
    pub session_id: String,
    pub pair_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookConfigResponse {
    pub webhook_url: Option<String>,
    pub webhook_secret_set: bool,
    pub webhook_events: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct S3ConfigResponse {
    pub configured: bool,
    pub endpoint: Option<String>,
    pub bucket: Option<String>,
    pub region: Option<String>,
    pub access_key: Option<String>,
    pub secret_key_set: bool,
    pub public_url_prefix: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckUserResult {
    pub jid: String,
    pub lid: Option<String>,
    pub pn_jid: Option<String>,
    pub is_registered: bool,
    pub is_business: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfoItem {
    pub jid: String,
    pub pn_jid: Option<String>,
    pub lid: Option<String>,
    pub status: Option<String>,
    pub picture_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarResponse {
    pub jid: String,
    pub found: bool,
    pub id: Option<String>,
    pub url: Option<String>,
    pub direct_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlocklistResponse {
    pub jids: Vec<String>,
}
