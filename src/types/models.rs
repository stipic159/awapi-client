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
    #[serde(rename = "labels:read")]
    LabelsRead,
    #[serde(rename = "labels:manage")]
    LabelsManage,
    #[serde(rename = "channels:read")]
    ChannelsRead,
    #[serde(rename = "channels:manage")]
    ChannelsManage,
    #[serde(rename = "status:send")]
    StatusSend,
    #[serde(rename = "profile:manage")]
    ProfileManage,
    #[serde(rename = "business:read")]
    BusinessRead,
    #[serde(rename = "business:manage")]
    BusinessManage,
    #[serde(rename = "community:read")]
    CommunityRead,
    #[serde(rename = "community:manage")]
    CommunityManage,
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

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionSettings {
    #[serde(default = "default_true")]
    pub allow_send_messages: bool,
    #[serde(default = "default_true")]
    pub allow_groups_manage: bool,
    #[serde(default = "default_true")]
    pub allow_contacts_manage: bool,
    #[serde(default = "default_true")]
    pub allow_business_manage: bool,
    #[serde(default = "default_true")]
    pub process_incoming_messages: bool,
    #[serde(default = "default_true")]
    pub process_stories: bool,
    #[serde(default = "default_true")]
    pub process_receipts: bool,
    #[serde(default = "default_true")]
    pub process_presence: bool,
    #[serde(default = "default_true")]
    pub process_calls: bool,
    #[serde(default)]
    pub sync_history: bool,
    #[serde(default)]
    pub emit_offline_history: bool,
    #[serde(default = "default_true")]
    pub ignore_from_me: bool,
    #[serde(default)]
    pub ignore_groups: bool,
    #[serde(default)]
    pub ignore_broadcasts: bool,
    #[serde(default = "default_true")]
    pub auto_connect: bool,
    #[serde(default = "default_true")]
    pub always_online: bool,
    #[serde(default)]
    pub auto_reject_calls: bool,
    #[serde(default)]
    pub store_message_history: bool,
}

impl Default for SessionSettings {
    fn default() -> Self {
        Self {
            allow_send_messages: true,
            allow_groups_manage: true,
            allow_contacts_manage: true,
            allow_business_manage: true,
            process_incoming_messages: true,
            process_stories: true,
            process_receipts: true,
            process_presence: true,
            process_calls: true,
            sync_history: false,
            emit_offline_history: false,
            ignore_from_me: true,
            ignore_groups: false,
            ignore_broadcasts: false,
            auto_connect: true,
            always_online: true,
            auto_reject_calls: false,
            store_message_history: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionSettingsPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_send_messages: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_groups_manage: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_contacts_manage: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_business_manage: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_incoming_messages: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_stories: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_receipts: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_presence: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_calls: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_history: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emit_offline_history: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore_from_me: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore_groups: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore_broadcasts: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_connect: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub always_online: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_reject_calls: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store_message_history: Option<bool>,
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
    #[serde(default)]
    pub settings: SessionSettings,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_secret: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPrivacyItemDto {
    pub category: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPrivacyResponse {
    pub settings: Vec<UserPrivacyItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessProfileResponse {
    pub jid: String,
    pub found: bool,
    pub description: Option<String>,
    pub email: Option<String>,
    pub websites: Vec<String>,
    pub categories: Vec<String>,
    pub address: Option<String>,
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactItemDto {
    pub jid: String,
    pub phone: Option<String>,
    pub lid: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MembershipRequestItem {
    pub jid: String,
    pub requested_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelItemResponse {
    pub label_id: String,
    pub name: String,
    pub color: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct S3TestResponse {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnProfileResponse {
    pub session_id: String,
    pub phone_jid: Option<String>,
    pub push_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetProfilePictureResponse {
    pub picture_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelMetadataDto {
    pub jid: String,
    pub name: String,
    pub description: Option<String>,
    pub subscriber_count: u64,
    pub verified: bool,
    pub state: String,
    pub picture_url: Option<String>,
    pub preview_url: Option<String>,
    pub invite_code: Option<String>,
    pub role: Option<String>,
    pub creation_time: Option<u64>,
    pub muted: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelMessageDto {
    pub message_id: Option<String>,
    pub server_id: u64,
    pub timestamp: u64,
    pub message_type: String,
    pub is_sender: bool,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMessageIdResponse {
    pub message_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedChatRecord {
    pub session_id: String,
    pub chat_jid: String,
    pub name: Option<String>,
    pub last_message_id: Option<String>,
    pub last_message_preview: Option<String>,
    pub last_message_ts: Option<i64>,
    pub unread_count: i64,
    pub archived: bool,
    pub pinned: bool,
    pub muted_until: Option<i64>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedMessageRecord {
    pub session_id: String,
    pub chat_jid: String,
    pub message_id: String,
    pub sender_jid: Option<String>,
    pub from_me: bool,
    pub timestamp: i64,
    pub kind: String,
    pub text: Option<String>,
    pub payload_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedLabelRecord {
    pub session_id: String,
    pub label_id: String,
    pub name: String,
    pub color: i32,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LidMappingDto {
    pub lid: String,
    pub phone_number: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresenceEntryDto {
    pub jid: String,
    pub unavailable: bool,
    pub last_seen: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountCappingResponse {
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountTimelockResponse {
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessPriceDto {
    pub amount_1000: i64,
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessProductImageDto {
    pub id: Option<String>,
    pub request_image_url: Option<String>,
    pub original_image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessProductDto {
    pub id: String,
    pub retailer_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub price: Option<BusinessPriceDto>,
    pub is_hidden: Option<bool>,
    pub availability: Option<String>,
    pub review_status: Option<String>,
    pub max_available: Option<i64>,
    pub images: Vec<BusinessProductImageDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessCatalogResponse {
    pub products: Vec<BusinessProductDto>,
    pub after_cursor: Option<String>,
    pub before_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessCollectionDto {
    pub id: Option<String>,
    pub name: Option<String>,
    pub review_status: Option<String>,
    pub products: Vec<BusinessProductDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessCollectionsResponse {
    pub collections: Vec<BusinessCollectionDto>,
    pub after_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessOrderItemDto {
    pub id: Option<String>,
    pub name: Option<String>,
    pub price: Option<BusinessPriceDto>,
    pub quantity: Option<i64>,
    pub images: Vec<BusinessProductImageDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessOrderResponse {
    pub order_id: String,
    pub creation_timestamp: Option<i64>,
    pub products: Vec<BusinessOrderItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunityOverviewDto {
    pub id: String,
    pub subject: Option<String>,
    pub participant_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunitySubgroupDto {
    pub id: String,
    pub subject: String,
    pub participant_count: Option<u32>,
    pub creation: Option<u64>,
    pub owner: Option<String>,
    pub is_default_sub_group: bool,
    pub is_general_chat: bool,
    pub is_hidden_group: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubgroupFailureDto {
    pub jid: String,
    pub code: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkSubgroupsResponse {
    pub linked_jids: Vec<String>,
    pub failed_groups: Vec<SubgroupFailureDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlinkSubgroupsResponse {
    pub unlinked_jids: Vec<String>,
    pub failed_groups: Vec<SubgroupFailureDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelFollowerDto {
    pub jid: String,
    pub phone_jid: Option<String>,
    pub role: String,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventResponseKind {
    Going,
    NotGoing,
    Maybe,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecryptedEventResponse {
    pub response: EventResponseKind,
    pub timestamp_ms: Option<i64>,
    pub extra_guest_count: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecryptedPollVoteResponse {
    pub selected_option_hashes_hex: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsernameLookupResponse {
    pub status: String,
    pub jid: Option<String>,
    pub pn_jid: Option<String>,
    pub username: Option<String>,
    pub is_business: bool,
    pub verified_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnUsernameResponse {
    pub username: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotDirectoryResponse {
    pub directory: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallLinkMediaKind {
    Audio,
    Video,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallLinkResponse {
    pub token: String,
    pub url: String,
    pub media: CallLinkMediaKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallLinkPreviewResponse {
    pub token: String,
    pub media: CallLinkMediaKind,
    pub creator_jid: String,
    pub creator_pn: Option<String>,
    pub waiting_room_enabled: bool,
    pub is_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelLiveUpdatesResponse {
    pub ok: bool,
    pub ttl_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerMemoryStatsDto {
    pub rss_bytes: u64,
    pub virtual_bytes: u64,
    pub total_sessions_ram_bytes: usize,
    pub total_sessions_disk_bytes: u64,
    pub uptime_secs: u64,
    pub storage_mode: String,
    pub ws_connections: usize,
    pub webhook_delivered_total: u64,
    pub webhook_retried_total: u64,
    pub webhook_failed_total: u64,
    pub webhook_dropped_total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMemoryDto {
    pub signal_bytes: usize,
    pub appsync_bytes: usize,
    pub protocol_bytes: usize,
    pub quote_cache_bytes: usize,
    pub presence_cache_bytes: usize,
    pub total_ram_bytes: usize,
    pub disk_bytes: u64,
    pub identities_count: usize,
    pub signal_sessions_count: usize,
    pub prekeys_count: usize,
    pub signed_prekeys_count: usize,
    pub sender_keys_count: usize,
    pub sync_keys_count: usize,
    pub mutation_macs_count: usize,
    pub lid_mappings_count: usize,
    pub device_lists_count: usize,
    pub group_metadata_count: usize,
    pub sent_messages_count: usize,
    pub msg_secrets_count: usize,
    pub pending_inbound_count: usize,
    pub quote_cache_count: usize,
    pub presence_cache_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminSessionOverviewDto {
    pub record: SessionRecord,
    pub state: SessionState,
    pub phone_jid: Option<String>,
    pub qr_code: Option<String>,
    pub pair_code: Option<String>,
    pub offline_sync_completed: bool,
    pub memory: SessionMemoryDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminOverviewResponse {
    pub server: ServerMemoryStatsDto,
    pub sessions: Vec<AdminSessionOverviewDto>,
}
