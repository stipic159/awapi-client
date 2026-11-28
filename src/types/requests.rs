use chrono::{DateTime, Utc};
use serde::Serialize;

use super::events::ChatPresenceKind;
use super::media::MediaKind;
use super::models::Scope;

#[derive(Debug, Clone, Serialize)]
pub struct CreateSessionRequest {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_secret: Option<String>,
    #[serde(default)]
    pub webhook_events: Vec<String>,
    pub emit_offline_history: bool,
    pub ignore_from_me: bool,
    pub auto_connect: bool,
}

impl Default for CreateSessionRequest {
    fn default() -> Self {
        Self {
            name: String::new(),
            proxy_url: None,
            webhook_url: None,
            webhook_secret: None,
            webhook_events: Vec::new(),
            emit_offline_history: false,
            ignore_from_me: true,
            auto_connect: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateSessionRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_url: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_secret: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_events: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emit_offline_history: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore_from_me: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_connect: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AddProxyRequest {
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub enabled: bool,
    pub check_alive: bool,
}

impl Default for AddProxyRequest {
    fn default() -> Self {
        Self {
            url: String::new(),
            label: None,
            enabled: true,
            check_alive: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PairCodeRequest {
    pub phone_number: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateWebhookRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_secret: Option<String>,
    #[serde(default)]
    pub webhook_events: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateProxyRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateS3ConfigRequest {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_url_prefix: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateTokenRequest {
    pub name: String,
    pub scopes: Vec<Scope>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_jids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub denied_jids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_per_min: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendTextRequest {
    pub to: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to_id: Option<String>,
    #[serde(default)]
    pub mentioned_jids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendReactionRequest {
    pub to: String,
    pub message_id: String,
    pub emoji: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_me: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub participant_jid: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EditMessageRequest {
    pub to: String,
    pub message_id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeleteMessageRequest {
    pub to: String,
    pub message_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_me: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub participant_jid: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarkReadRequest {
    pub to: String,
    pub message_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender_jid: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresenceRequest {
    pub to: String,
    pub state: ChatPresenceKind,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendPollRequest {
    pub to: String,
    pub question: String,
    pub options: Vec<String>,
    pub selectable_count: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PollVoteRequest {
    pub to: String,
    pub poll_message_id: String,
    pub message_secret: String,
    pub selected_options: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poll_creator_jid: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendLocationRequest {
    pub to: String,
    pub latitude: f64,
    pub longitude: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendContactRequest {
    pub to: String,
    pub display_name: String,
    pub vcard: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendMediaMeta {
    pub to: String,
    pub kind: MediaKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mimetype: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    pub is_voice_note: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SendMediaJsonRequest {
    #[serde(flatten)]
    pub meta: SendMediaMeta,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateGroupRequest {
    pub subject: String,
    pub participants: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupParticipantAction {
    Add,
    Remove,
    Promote,
    Demote,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupParticipantsRequest {
    pub action: GroupParticipantAction,
    pub participants: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupSettingsRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub announce: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ephemeral_seconds: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckUsersRequest {
    pub phones: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserInfoRequest {
    pub jids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BlockUserRequest {
    pub jid: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RejectCallRequest {
    pub call_id: String,
    pub from_jid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call_creator_jid: Option<String>,
}
