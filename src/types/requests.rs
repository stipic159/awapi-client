use chrono::{DateTime, Utc};
use serde::Serialize;

use super::events::ChatPresenceKind;
use super::media::MediaKind;
use super::models::{Scope, SessionSettings, SessionSettingsPatch};

#[derive(Debug, Clone, Default, Serialize)]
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
    #[serde(default)]
    pub settings: SessionSettings,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_scopes: Option<Vec<Scope>>,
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
    pub settings: Option<SessionSettingsPatch>,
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

#[derive(Debug, Clone, Default, Serialize)]
pub struct SendTextRequest {
    pub to: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to_participant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to_text: Option<String>,
    #[serde(default)]
    pub mentioned_jids: Vec<String>,
}

impl SendTextRequest {
    pub fn new(to: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            to: to.into(),
            text: text.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SendReactionRequest {
    pub to: String,
    pub message_id: String,
    pub emoji: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_me: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub participant_jid: Option<String>,
}

impl SendReactionRequest {
    pub fn new(
        to: impl Into<String>,
        message_id: impl Into<String>,
        emoji: impl Into<String>,
    ) -> Self {
        Self {
            to: to.into(),
            message_id: message_id.into(),
            emoji: emoji.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct EditMessageRequest {
    pub to: String,
    pub message_id: String,
    pub text: String,
}

impl EditMessageRequest {
    pub fn new(
        to: impl Into<String>,
        message_id: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            to: to.into(),
            message_id: message_id.into(),
            text: text.into(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct DeleteMessageRequest {
    pub to: String,
    pub message_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_me: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub participant_jid: Option<String>,
}

impl DeleteMessageRequest {
    pub fn new(to: impl Into<String>, message_id: impl Into<String>) -> Self {
        Self {
            to: to.into(),
            message_id: message_id.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct MarkReadRequest {
    pub to: String,
    pub message_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender_jid: Option<String>,
}

impl MarkReadRequest {
    pub fn new(to: impl Into<String>, message_ids: Vec<String>) -> Self {
        Self {
            to: to.into(),
            message_ids,
            sender_jid: None,
        }
    }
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to_participant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to_text: Option<String>,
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

#[derive(Debug, Clone, Default, Serialize)]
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

#[derive(Debug, Clone, Serialize)]
pub struct SetUserPrivacyRequest {
    pub category: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserPresenceSubscribeRequest {
    pub jid: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BusinessProfileRequest {
    pub jid: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarkPlayedRequest {
    pub to: String,
    pub message_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender_jid: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PinMessageRequest {
    pub to: String,
    pub message_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_me: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub participant_jid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<u32>,
    pub pin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PinChatRequest {
    pub chat_jid: String,
    pub pin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StarMessageRequest {
    pub to: String,
    pub message_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_me: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub participant_jid: Option<String>,
    pub star: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MuteChatRequest {
    pub chat_jid: String,
    pub mute: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnreadChatRequest {
    pub chat_jid: String,
    pub unread: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendTemplateButtonDto {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub display_text: String,
    pub button_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendTemplateRequest {
    pub to: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    pub buttons: Vec<SendTemplateButtonDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CarouselCardDto {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    pub buttons: Vec<SendTemplateButtonDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendCarouselRequest {
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub cards: Vec<CarouselCardDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateGroupNameRequest {
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetGroupPhotoRequest {
    pub image_base64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetGroupLockedRequest {
    pub locked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetGroupMemberAddModeRequest {
    pub mode: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetGroupEphemeralRequest {
    pub duration_seconds: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateMembershipRequestsRequest {
    pub participants: Vec<String>,
    pub action: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetGroupJoinApprovalRequest {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LabelEditRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_id: Option<String>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<i32>,
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LabelChatRequest {
    pub label_id: String,
    pub chat_jid: String,
    pub add: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LabelMessageRequest {
    pub label_id: String,
    pub chat_jid: String,
    pub message_id: String,
    pub add: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetProfileNameRequest {
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SetProfileStatusRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in_seconds: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SetProfilePictureRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusPrivacyDto {
    #[default]
    Contacts,
    AllowList,
    DenyList,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendTextStatusRequest {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_argb: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<i32>,
    #[serde(default)]
    pub recipients: Vec<String>,
    #[serde(default)]
    pub privacy: StatusPrivacyDto,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendMediaStatusRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<u32>,
    #[serde(default)]
    pub recipients: Vec<String>,
    #[serde(default)]
    pub privacy: StatusPrivacyDto,
}

#[derive(Debug, Clone, Serialize)]
pub struct RevokeStatusRequest {
    pub message_id: String,
    #[serde(default)]
    pub recipients: Vec<String>,
    #[serde(default)]
    pub privacy: StatusPrivacyDto,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateChannelRequest {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MuteChannelRequest {
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelReactRequest {
    pub server_id: u64,
    pub reaction: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelSendPollRequest {
    pub name: String,
    pub options: Vec<String>,
    pub selectable_count: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelPollVoteRequest {
    pub server_id: u64,
    pub option_hashes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelEditMessageRequest {
    pub message_id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelDeleteMessageRequest {
    pub message_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelSendTextRequest {
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ForwardMessageRequest {
    pub from_chat_jid: String,
    pub message_id: String,
    pub to_chat_jid: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArchiveChatRequest {
    pub chat_jid: String,
    pub archive: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClearChatRequest {
    pub chat_jid: String,
    pub keep_starred: bool,
    pub delete_media: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListRowDto {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListSectionDto {
    pub title: String,
    pub rows: Vec<ListRowDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendListRequest {
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    pub button_text: String,
    pub sections: Vec<ListSectionDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendEventRequest {
    pub to: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub start_time: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_longitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join_link: Option<String>,
    #[serde(default)]
    pub is_scheduled_call: bool,
    #[serde(default)]
    pub extra_guests_allowed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct JoinGroupRequest {
    pub invite_code: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetGroupDescriptionRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetGroupMemberLabelRequest {
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetGroupShareHistoryModeRequest {
    pub mode: String,
}

// ---- Rich Messages ----

#[derive(Debug, Clone, Serialize)]
pub struct SendLiveLocationRequest {
    pub to: String,
    pub latitude: f64,
    pub longitude: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accuracy_in_meters: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_in_mps: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub degrees_clockwise: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequence_number: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jpeg_thumbnail_base64: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendQuizRequest {
    pub to: String,
    pub question: String,
    pub options: Vec<String>,
    pub correct_option: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendLinkPreviewRequest {
    pub to: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jpeg_thumbnail_base64: Option<String>,
}

// ---- Business ----

#[derive(Debug, Clone, Default)]
pub struct BusinessCatalogQuery {
    pub jid: Option<String>,
    pub limit: Option<u32>,
    pub after: Option<String>,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub allow_shop_source: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct BusinessCollectionsQuery {
    pub jid: Option<String>,
    pub collection_limit: Option<u32>,
    pub item_limit: Option<u32>,
    pub after: Option<String>,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BusinessHoursConfigDto {
    pub day_of_week: String,
    pub mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_time: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub close_time: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BusinessHoursUpdateDto {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default)]
    pub config: Vec<BusinessHoursConfigDto>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateBusinessProfileRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub websites: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub categories: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub business_hours: Option<BusinessHoursUpdateDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetBusinessCoverPhotoRequest {
    pub id: String,
    pub token: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetQuickReplyRequest {
    pub id: String,
    pub shortcut: String,
    pub message: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub count: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendProductMessageRequest {
    pub to: String,
    pub business_owner_jid: String,
    pub product_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_amount_1000: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retailer_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendCatalogMessageRequest {
    pub to: String,
    pub business_owner_jid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

// ---- Community ----

#[derive(Debug, Clone, Serialize)]
pub struct CreateCommunityRequest {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub closed: bool,
    pub allow_non_admin_sub_group_creation: bool,
    pub create_general_chat: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommunityJidRequest {
    pub community_jid: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateCommunitySubgroupRequest {
    pub community_jid: String,
    pub name: String,
    #[serde(default)]
    pub participants: Vec<String>,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinkSubgroupItemDto {
    pub jid: String,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinkCommunitySubgroupsRequest {
    pub community_jid: String,
    pub subgroups: Vec<LinkSubgroupItemDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnlinkCommunitySubgroupsRequest {
    pub community_jid: String,
    pub subgroup_jids: Vec<String>,
    #[serde(default)]
    pub remove_orphan_members: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct JoinCommunitySubgroupRequest {
    pub community_jid: String,
    pub subgroup_jid: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommunityRemoveParticipantsRequest {
    pub community_jid: String,
    pub participants: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendCommunityCommentRequest {
    pub chat: String,
    pub parent_message_id: String,
    pub parent_participant: String,
    pub text: String,
}

// ---- Extended Channels ----

#[derive(Debug, Clone, Serialize)]
pub struct UpdateChannelRequest {
    pub jid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetChannelPictureRequest {
    pub jid: String,
    pub jpeg_base64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelJidBodyRequest {
    pub jid: String,
}


// ---- v0.4.1 Requests ----

#[derive(Debug, Clone, Serialize)]
pub struct RespondEventRequest {
    pub to: String,
    pub event_message_id: String,
    pub event_creator_jid: String,
    pub message_secret: String,
    pub response: super::models::EventResponseKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_guest_count: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecryptEventResponseRequest {
    pub event_message_id: String,
    pub event_creator_jid: String,
    pub responder_jid: String,
    pub message_secret: String,
    pub enc_payload_b64: String,
    pub enc_iv_b64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecryptPollVoteRequest {
    pub poll_message_id: String,
    pub poll_creator_jid: String,
    pub voter_jid: String,
    pub message_secret: String,
    pub enc_payload_b64: String,
    pub enc_iv_b64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LockChatRequest {
    pub chat_jid: String,
    pub locked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeleteMessageForMeRequest {
    pub chat_jid: String,
    pub message_id: String,
    #[serde(default)]
    pub from_me: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub participant_jid: Option<String>,
    #[serde(default)]
    pub delete_media: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_timestamp: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinkPreviewsSettingRequest {
    pub disabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveContactRequest {
    pub jid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    pub save_on_primary_addressbook: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserStatusMuteRequest {
    pub jid: String,
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateCallLinkRequest {
    pub media: super::models::CallLinkMediaKind,
}
