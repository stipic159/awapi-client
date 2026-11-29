use bytes::Bytes;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::client::AwapiClient;
use crate::error::AwapiError;
use crate::jid::{JidKind, classify_jid, is_lid_jid, is_pn_jid, jid_user, same_user};

use super::media::MediaMeta;
use super::models::{MessageSentResponse, OkResponse, SessionState};
use super::requests::{
    MarkReadRequest, PresenceRequest, RejectCallRequest, SendReactionRequest, SendTextRequest,
};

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
pub struct EventData {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_time: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_time: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join_link: Option<String>,
    #[serde(default)]
    pub is_scheduled_call: bool,
    #[serde(default)]
    pub is_canceled: bool,
    #[serde(default)]
    pub extra_guests_allowed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<LocationData>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<EventData>,
}

impl IncomingMessage {
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// Returns the classification of `chat_jid` (`Pn`, `Lid`, `Group`, etc.).
    pub fn chat_kind(&self) -> JidKind {
        classify_jid(&self.chat_jid)
    }

    /// Returns the classification of `sender_jid` (`Pn`, `Lid`, etc.).
    pub fn sender_kind(&self) -> JidKind {
        classify_jid(&self.sender_jid)
    }

    /// Returns `true` if `sender_jid` is a `@lid` JID.
    pub fn is_from_lid(&self) -> bool {
        is_lid_jid(&self.sender_jid)
    }

    /// Returns the sender's phone number if present in `sender_pn` or extractable from `sender_jid` (`@s.whatsapp.net`).
    pub fn sender_phone(&self) -> Option<&str> {
        if let Some(pn) = self.sender_pn.as_deref() {
            return Some(pn);
        }
        if is_pn_jid(&self.sender_jid) {
            return jid_user(&self.sender_jid);
        }
        None
    }

    /// Returns `true` if `my_jid_or_pn` is listed in `mentioned_jids` (comparing by user part).
    pub fn is_mentioned(&self, my_jid_or_pn: &str) -> bool {
        self.mentioned_jids
            .iter()
            .any(|jid| same_user(jid, my_jid_or_pn))
    }

    /// Returns `true` if this message is a reply to another message.
    pub fn is_reply(&self) -> bool {
        self.reply_to_id.is_some()
    }

    /// Returns `true` if this message has a media attachment.
    pub fn has_media(&self) -> bool {
        self.media.is_some()
    }

    /// Returns `true` if this message is a voice note.
    pub fn is_voice_note(&self) -> bool {
        self.media.as_ref().is_some_and(|m| m.is_voice_note)
    }

    /// Sends a "composing" (typing) chat presence indicator in `self.chat_jid`.
    pub async fn typing(&self, client: &AwapiClient) -> Result<OkResponse, AwapiError> {
        client
            .set_presence(PresenceRequest {
                to: self.chat_jid.clone(),
                state: ChatPresenceKind::Composing,
            })
            .await
    }

    /// Sends a "recording" chat presence indicator in `self.chat_jid`.
    pub async fn recording(&self, client: &AwapiClient) -> Result<OkResponse, AwapiError> {
        client
            .set_presence(PresenceRequest {
                to: self.chat_jid.clone(),
                state: ChatPresenceKind::Recording,
            })
            .await
    }

    /// Sends a "paused" chat presence indicator in `self.chat_jid`.
    pub async fn stop_typing(&self, client: &AwapiClient) -> Result<OkResponse, AwapiError> {
        client
            .set_presence(PresenceRequest {
                to: self.chat_jid.clone(),
                state: ChatPresenceKind::Paused,
            })
            .await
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
pub struct EncEventResponseEvent {
    pub session_id: String,
    pub chat_jid: String,
    pub sender_jid: String,
    pub sender_pn: Option<String>,
    pub event_message_id: String,
    pub event_creator_jid: Option<String>,
    pub enc_payload_b64: String,
    pub enc_iv_b64: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncPollVoteEvent {
    pub session_id: String,
    pub chat_jid: String,
    pub sender_jid: String,
    pub sender_pn: Option<String>,
    pub poll_message_id: String,
    pub poll_creator_jid: Option<String>,
    pub enc_payload_b64: String,
    pub enc_iv_b64: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupUpdateEvent {
    pub session_id: String,
    pub group_jid: String,
    pub participant: Option<String>,
    pub participant_pn: Option<String>,
    pub action: serde_json::Value,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresenceEvent {
    pub session_id: String,
    pub from_jid: String,
    pub status: String,
    pub last_seen: Option<DateTime<Utc>>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisappearingModeChangedEvent {
    pub session_id: String,
    pub from_jid: String,
    pub duration: u32,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsletterLiveUpdateEvent {
    pub session_id: String,
    pub newsletter_jid: String,
    pub messages: Vec<serde_json::Value>,
    pub timestamp: DateTime<Utc>,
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
    EventResponse(EncEventResponseEvent),
    PollVote(EncPollVoteEvent),
    GroupUpdate(GroupUpdateEvent),
    Presence(PresenceEvent),
    DisappearingModeChanged(DisappearingModeChangedEvent),
    NewsletterLiveUpdate(NewsletterLiveUpdateEvent),
    Lagged {
        skipped: u64,
    },
    #[serde(other)]
    Unknown,
}

impl AwapiEvent {
    /// Returns the `session_id` associated with this event, if applicable.
    pub fn session_id(&self) -> Option<&str> {
        match self {
            AwapiEvent::SessionStatus { session_id, .. } => Some(session_id),
            AwapiEvent::Message(ev) => Some(&ev.session_id),
            AwapiEvent::Reaction(ev) => Some(&ev.session_id),
            AwapiEvent::MessageEdited(ev) => Some(&ev.session_id),
            AwapiEvent::MessageDeleted(ev) => Some(&ev.session_id),
            AwapiEvent::Receipt(ev) => Some(&ev.session_id),
            AwapiEvent::ChatPresence(ev) => Some(&ev.session_id),
            AwapiEvent::Call(ev) => Some(&ev.session_id),
            AwapiEvent::EventResponse(ev) => Some(&ev.session_id),
            AwapiEvent::PollVote(ev) => Some(&ev.session_id),
            AwapiEvent::GroupUpdate(ev) => Some(&ev.session_id),
            AwapiEvent::Presence(ev) => Some(&ev.session_id),
            AwapiEvent::DisappearingModeChanged(ev) => Some(&ev.session_id),
            AwapiEvent::NewsletterLiveUpdate(ev) => Some(&ev.session_id),
            AwapiEvent::Lagged { .. } | AwapiEvent::Unknown => None,
        }
    }

    /// Returns a reference to the inner `IncomingMessage` if this is `AwapiEvent::Message`.
    pub fn as_message(&self) -> Option<&IncomingMessage> {
        match self {
            AwapiEvent::Message(msg) => Some(msg),
            _ => None,
        }
    }
}
