use bytes::Bytes;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::client::AwapiClient;
use crate::error::AwapiError;

use super::media::MediaMeta;
use super::models::{MessageSentResponse, OkResponse, SessionState};
use super::requests::{MarkReadRequest, RejectCallRequest, SendReactionRequest, SendTextRequest};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocationData {
    pub latitude: f64,
    pub longitude: f64,
    pub name: Option<String>,
    pub address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PollData {
    pub question: String,
    pub options: Vec<String>,
    pub selectable_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncomingMessage {
    pub id: String,
    pub session_id: String,
    pub chat_jid: String,
    pub sender_jid: String,
    pub sender_pn: Option<String>,
    pub push_name: Option<String>,
    pub from_me: bool,
    pub is_group: bool,
    pub timestamp: DateTime<Utc>,
    pub reply_to_id: Option<String>,
    pub mentioned_jids: Vec<String>,
    pub text: Option<String>,
    pub media: Option<MediaMeta>,
    pub location: Option<LocationData>,
    pub poll: Option<PollData>,
}

impl IncomingMessage {
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    pub async fn reply(
        &self,
        client: &AwapiClient,
        text: impl Into<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        client
            .send_text(SendTextRequest {
                to: self.chat_jid.clone(),
                text: text.into(),
                reply_to_id: Some(self.id.clone()),
                reply_to_participant: Some(self.sender_jid.clone()),
                reply_to_text: self.text.clone(),
                mentioned_jids: Vec::new(),
            })
            .await
    }

    pub async fn react(
        &self,
        client: &AwapiClient,
        emoji: impl Into<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        client
            .react(SendReactionRequest {
                to: self.chat_jid.clone(),
                message_id: self.id.clone(),
                emoji: emoji.into(),
                from_me: Some(self.from_me),
                participant_jid: self.is_group.then(|| self.sender_jid.clone()),
            })
            .await
    }

    pub async fn mark_read(&self, client: &AwapiClient) -> Result<(), AwapiError> {
        client
            .mark_read(MarkReadRequest {
                to: self.chat_jid.clone(),
                message_ids: vec![self.id.clone()],
                sender_jid: self.is_group.then(|| self.sender_jid.clone()),
            })
            .await?;
        Ok(())
    }

    pub async fn download_media(&self, client: &AwapiClient) -> Result<Bytes, AwapiError> {
        let media = self.media.as_ref().ok_or_else(|| {
            AwapiError::InvalidConfig("message has no media attachment".into())
        })?;
        client.download_media(&media.media_handle).await
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReactionEvent {
    pub session_id: String,
    pub chat_jid: String,
    pub sender_jid: String,
    pub sender_pn: Option<String>,
    pub target_message_id: String,
    pub emoji: String,
    pub from_me: bool,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageEditedEvent {
    pub session_id: String,
    pub chat_jid: String,
    pub sender_jid: String,
    pub message_id: String,
    pub new_text: Option<String>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageDeletedEvent {
    pub session_id: String,
    pub chat_jid: String,
    pub sender_jid: Option<String>,
    pub message_id: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptKind {
    Delivery,
    Read,
    Played,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptEvent {
    pub session_id: String,
    pub chat_jid: String,
    pub sender_jid: Option<String>,
    pub kind: ReceiptKind,
    pub message_ids: Vec<String>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatPresenceKind {
    Composing,
    Recording,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatPresenceEvent {
    pub session_id: String,
    pub chat_jid: String,
    pub sender_jid: String,
    pub state: ChatPresenceKind,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallEvent {
    pub session_id: String,
    pub call_id: String,
    pub from_jid: String,
    pub call_creator_jid: Option<String>,
    pub action: String,
    pub is_video: bool,
    pub timestamp: DateTime<Utc>,
}

impl CallEvent {
    pub async fn reject(&self, client: &AwapiClient) -> Result<OkResponse, AwapiError> {
        client
            .reject_call(RejectCallRequest {
                call_id: self.call_id.clone(),
                from_jid: self.from_jid.clone(),
                call_creator_jid: self.call_creator_jid.clone(),
            })
            .await
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum AwapiEvent {
    SessionStatus {
        session_id: String,
        state: SessionState,
        qr_code: Option<String>,
        pair_code: Option<String>,
        reason: Option<String>,
        timestamp: DateTime<Utc>,
    },
    Message(IncomingMessage),
    Reaction(ReactionEvent),
    MessageEdited(MessageEditedEvent),
    MessageDeleted(MessageDeletedEvent),
    Receipt(ReceiptEvent),
    ChatPresence(ChatPresenceEvent),
    Call(CallEvent),
    Lagged {
        skipped: u64,
    },
    #[serde(other)]
    Unknown,
}
