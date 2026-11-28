use bytes::Bytes;
use reqwest::StatusCode;
use reqwest::multipart::{Form, Part};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::config::ClientConfig;
use crate::error::AwapiError;
use crate::types::requests::SendMediaJsonRequest;
use crate::types::{
    AccountCappingResponse, AccountTimelockResponse, ArchiveChatRequest, AvatarResponse,
    BlockUserRequest, BlocklistResponse, BusinessProfileRequest, BusinessProfileResponse,
    CachedChatRecord, CachedLabelRecord, CachedMessageRecord, ChannelDeleteMessageRequest,
    ChannelEditMessageRequest, ChannelMessageDto, ChannelMetadataDto, ChannelPollVoteRequest,
    ChannelReactRequest, ChannelSendPollRequest, ChannelSendTextRequest, CheckUserResult,
    CheckUsersRequest, ClearChatRequest, ContactItemDto, CreateChannelRequest, CreateGroupRequest,
    DeleteMessageRequest, DownloadedMedia, EditMessageRequest, ForwardMessageRequest,
    GroupInfoResponse, GroupInviteLinkResponse, GroupOverviewDto, GroupParticipantsRequest,
    GroupSettingsRequest, HealthResponse, JoinGroupRequest, LabelChatRequest, LabelEditRequest,
    LabelItemResponse, LabelMessageRequest, LidMappingDto, MarkPlayedRequest, MarkReadRequest,
    MediaUpload, MembershipRequestItem, MessageSentResponse, MuteChannelRequest, MuteChatRequest,
    NewMessageIdResponse, OkResponse, OwnProfileResponse, PairCodeRequest, PairCodeResponse,
    PinChatRequest, PinMessageRequest, PollVoteRequest, PresenceEntryDto, PresenceRequest,
    QrResponse, RejectCallRequest, RevokeStatusRequest, S3ConfigResponse, S3TestResponse,
    SendCarouselRequest, SendContactRequest, SendEventRequest, SendListRequest,
    SendLocationRequest, SendMediaMeta, SendMediaStatusRequest, SendPollRequest,
    SendReactionRequest, SendTemplateRequest, SendTextRequest, SendTextStatusRequest,
    SessionRuntimeStatus, SessionSettings, SessionSettingsPatch, SessionTokenRecord,
    SetGroupDescriptionRequest, SetGroupEphemeralRequest, SetGroupJoinApprovalRequest,
    SetGroupLockedRequest, SetGroupMemberAddModeRequest, SetGroupMemberLabelRequest,
    SetGroupPhotoRequest, SetGroupShareHistoryModeRequest, SetProfileNameRequest,
    SetProfilePictureRequest, SetProfilePictureResponse, SetProfileStatusRequest,
    SetUserPrivacyRequest, StarMessageRequest, UnreadChatRequest, UpdateGroupNameRequest,
    UpdateMembershipRequestsRequest, UpdateProxyRequest, UpdateS3ConfigRequest,
    UpdateWebhookRequest, UserInfoItem, UserInfoRequest, UserPresenceSubscribeRequest,
    UserPrivacyResponse, WebhookConfigResponse,
};
use crate::ws::EventStream;

#[derive(Debug, Deserialize)]
struct ErrorBody {
    error: String,
    code: String,
}

#[derive(Clone)]
pub struct AwapiClient {
    base_url: String,
    token: String,
    config: ClientConfig,
    http: reqwest::Client,
    media_http: reqwest::Client,
}

impl AwapiClient {
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Result<Self, AwapiError> {
        Self::with_config(base_url, token, ClientConfig::default())
    }

    pub fn with_config(
        base_url: impl Into<String>,
        token: impl Into<String>,
        config: ClientConfig,
    ) -> Result<Self, AwapiError> {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        if base_url.is_empty() {
            return Err(AwapiError::InvalidConfig("base_url cannot be empty".into()));
        }
        let token = token.into();
        if token.trim().is_empty() {
            return Err(AwapiError::InvalidConfig("token cannot be empty".into()));
        }

        let http = reqwest::Client::builder()
            .timeout(config.request_timeout)
            .build()?;
        let media_http = reqwest::Client::builder()
            .timeout(config.media_timeout)
            .build()?;

        Ok(Self {
            base_url,
            token,
            config,
            http,
            media_http,
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn subscribe(&self) -> EventStream {
        EventStream::connect(self.base_url.clone(), self.token.clone(), self.config.clone())
    }

    // ---- Health & Observability ----

    pub async fn health(&self) -> Result<HealthResponse, AwapiError> {
        let url = format!("{}/health", self.base_url);
        let resp = self.http.get(&url).send().await?;
        parse_response(resp).await
    }

    pub async fn readyz(&self) -> Result<HealthResponse, AwapiError> {
        let url = format!("{}/readyz", self.base_url);
        let resp = self.http.get(&url).send().await?;
        parse_response(resp).await
    }

    pub async fn metrics(&self) -> Result<String, AwapiError> {
        let url = format!("{}/metrics", self.base_url);
        let resp = self.http.get(&url).send().await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp.text().await?);
        }
        Err(map_error_status(status, resp).await)
    }

    // ---- Session ----

    pub async fn status(&self) -> Result<SessionRuntimeStatus, AwapiError> {
        self.get_json("/session/status").await
    }

    pub async fn connect(&self) -> Result<SessionRuntimeStatus, AwapiError> {
        self.post_empty("/session/connect").await
    }

    pub async fn disconnect(&self) -> Result<(), AwapiError> {
        let url = format!("{}/session/disconnect", self.base_url);
        let resp = self.http.post(&url).bearer_auth(&self.token).send().await?;
        parse_empty_response(resp).await
    }

    pub async fn logout(&self) -> Result<OkResponse, AwapiError> {
        self.post_empty("/session/logout").await
    }

    pub async fn qr(&self) -> Result<QrResponse, AwapiError> {
        self.get_json("/session/qr").await
    }

    pub async fn pair(&self, req: PairCodeRequest) -> Result<PairCodeResponse, AwapiError> {
        self.post_json("/session/pair", &req).await
    }

    pub async fn who_am_i(&self) -> Result<SessionTokenRecord, AwapiError> {
        self.get_json("/session/tokens/me").await
    }

    pub async fn get_webhook(&self) -> Result<WebhookConfigResponse, AwapiError> {
        self.get_json("/session/webhook").await
    }

    pub async fn update_webhook(
        &self,
        req: UpdateWebhookRequest,
    ) -> Result<WebhookConfigResponse, AwapiError> {
        self.put_json("/session/webhook", &req).await
    }

    pub async fn update_proxy(&self, req: UpdateProxyRequest) -> Result<OkResponse, AwapiError> {
        self.put_json("/session/proxy", &req).await
    }

    pub async fn get_s3_config(&self) -> Result<S3ConfigResponse, AwapiError> {
        self.get_json("/session/s3/config").await
    }

    pub async fn update_s3_config(
        &self,
        req: UpdateS3ConfigRequest,
    ) -> Result<S3ConfigResponse, AwapiError> {
        self.put_json("/session/s3/config", &req).await
    }

    pub async fn delete_s3_config(&self) -> Result<OkResponse, AwapiError> {
        self.delete_json("/session/s3/config").await
    }

    pub async fn test_s3_config(&self) -> Result<S3TestResponse, AwapiError> {
        self.post_empty("/session/s3/test").await
    }

    pub async fn get_settings(&self) -> Result<SessionSettings, AwapiError> {
        self.get_json("/session/settings").await
    }

    pub async fn update_settings(
        &self,
        patch: SessionSettingsPatch,
    ) -> Result<SessionSettings, AwapiError> {
        self.patch_json("/session/settings", &patch).await
    }

    // ---- Chat ----

    pub async fn send_text(
        &self,
        req: SendTextRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/send/text", &req).await
    }

    pub async fn react(
        &self,
        req: SendReactionRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/react", &req).await
    }

    pub async fn edit_message(
        &self,
        req: EditMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/edit", &req).await
    }

    pub async fn delete_message(
        &self,
        req: DeleteMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/delete", &req).await
    }

    pub async fn mark_read(&self, req: MarkReadRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/chat/markread", &req).await
    }

    pub async fn set_presence(&self, req: PresenceRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/chat/presence", &req).await
    }

    pub async fn send_poll(
        &self,
        req: SendPollRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/send/poll", &req).await
    }

    pub async fn poll_vote(
        &self,
        req: PollVoteRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/poll/vote", &req).await
    }

    pub async fn send_location(
        &self,
        req: SendLocationRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/send/location", &req).await
    }

    pub async fn send_contact(
        &self,
        req: SendContactRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/send/contact", &req).await
    }

    pub async fn mark_played(&self, req: MarkPlayedRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/chat/markplayed", &req).await
    }

    pub async fn pin_message(
        &self,
        req: PinMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/pin", &req).await
    }

    pub async fn pin_chat(&self, req: PinChatRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/chat/pinchat", &req).await
    }

    pub async fn star_message(&self, req: StarMessageRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/chat/star", &req).await
    }

    pub async fn mute_chat(&self, req: MuteChatRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/chat/mute", &req).await
    }

    pub async fn unread_chat(&self, req: UnreadChatRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/chat/unread", &req).await
    }

    pub async fn send_template(
        &self,
        req: SendTemplateRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/send/template", &req).await
    }

    pub async fn send_carousel(
        &self,
        req: SendCarouselRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/send/carousel", &req).await
    }

    // ---- Media ----

    pub async fn send_media(
        &self,
        mut meta: SendMediaMeta,
        upload: MediaUpload,
    ) -> Result<MessageSentResponse, AwapiError> {
        let url = format!("{}/media/send", self.base_url);
        let resp = match upload {
            MediaUpload::Bytes {
                data,
                filename,
                mimetype,
            } => {
                if meta.mimetype.is_none() {
                    meta.mimetype = Some(mimetype.clone());
                }
                if meta.filename.is_none() {
                    meta.filename = Some(filename.clone());
                }
                let meta_json = serde_json::to_string(&meta)?;
                let file_part = Part::bytes(data.to_vec())
                    .file_name(filename)
                    .mime_str(&mimetype)?;
                let form = Form::new()
                    .text("meta", meta_json)
                    .part("file", file_part);

                self.media_http
                    .post(&url)
                    .bearer_auth(&self.token)
                    .multipart(form)
                    .send()
                    .await?
            }
            MediaUpload::Base64 {
                data,
                filename,
                mimetype,
            } => {
                if meta.filename.is_none() {
                    meta.filename = filename;
                }
                if meta.mimetype.is_none() {
                    meta.mimetype = mimetype;
                }
                let payload = SendMediaJsonRequest {
                    meta,
                    base64: Some(data),
                    url: None,
                };
                self.media_http
                    .post(&url)
                    .bearer_auth(&self.token)
                    .json(&payload)
                    .send()
                    .await?
            }
            MediaUpload::Url {
                url: media_url,
                filename,
            } => {
                if meta.filename.is_none() {
                    meta.filename = filename;
                }
                let payload = SendMediaJsonRequest {
                    meta,
                    base64: None,
                    url: Some(media_url),
                };
                self.media_http
                    .post(&url)
                    .bearer_auth(&self.token)
                    .json(&payload)
                    .send()
                    .await?
            }
        };

        parse_response(resp).await
    }

    pub async fn download_media(&self, media_handle: &str) -> Result<Bytes, AwapiError> {
        Ok(self.download_media_with_meta(media_handle).await?.bytes)
    }

    pub async fn download_media_with_meta(
        &self,
        media_handle: &str,
    ) -> Result<DownloadedMedia, AwapiError> {
        let url = format!("{}/media/download", self.base_url);
        let resp = self
            .media_http
            .post(&url)
            .bearer_auth(&self.token)
            .json(&serde_json::json!({ "media_handle": media_handle }))
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            return Err(map_error_status(status, resp).await);
        }

        let mimetype = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_string();
        let s3_url = resp
            .headers()
            .get("x-awapi-s3-url")
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);
        let bytes = resp.bytes().await?;

        Ok(DownloadedMedia {
            bytes,
            mimetype,
            s3_url,
        })
    }

    // ---- Groups ----

    pub async fn create_group(
        &self,
        req: CreateGroupRequest,
    ) -> Result<GroupInfoResponse, AwapiError> {
        self.post_json("/group/create", &req).await
    }

    pub async fn list_groups(&self) -> Result<Vec<GroupOverviewDto>, AwapiError> {
        self.get_json("/group/list").await
    }

    pub async fn get_group(&self, jid: &str) -> Result<GroupInfoResponse, AwapiError> {
        self.get_json(&format!("/group/{jid}")).await
    }

    pub async fn invite_link(
        &self,
        jid: &str,
        reset: bool,
    ) -> Result<GroupInviteLinkResponse, AwapiError> {
        self.get_json(&format!("/group/{jid}/invitelink?reset={reset}"))
            .await
    }

    pub async fn update_group_participants(
        &self,
        jid: &str,
        req: GroupParticipantsRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/group/{jid}/participants"), &req)
            .await
    }

    pub async fn update_group_settings(
        &self,
        jid: &str,
        req: GroupSettingsRequest,
    ) -> Result<OkResponse, AwapiError> {
        let url = format!("{}/group/{jid}/settings", self.base_url);
        let resp = self
            .http
            .patch(&url)
            .bearer_auth(&self.token)
            .json(&req)
            .send()
            .await?;
        parse_response(resp).await
    }

    pub async fn set_group_name(
        &self,
        jid: &str,
        req: UpdateGroupNameRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/group/{jid}/name"), &req).await
    }

    pub async fn set_group_photo(
        &self,
        jid: &str,
        req: SetGroupPhotoRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/group/{jid}/photo"), &req).await
    }

    pub async fn remove_group_photo(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        self.post_empty(&format!("/group/{jid}/photo/remove"))
            .await
    }

    pub async fn set_group_locked(
        &self,
        jid: &str,
        req: SetGroupLockedRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/group/{jid}/locked"), &req).await
    }

    pub async fn set_group_member_add_mode(
        &self,
        jid: &str,
        req: SetGroupMemberAddModeRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/group/{jid}/memberaddmode"), &req)
            .await
    }

    pub async fn set_group_ephemeral(
        &self,
        jid: &str,
        req: SetGroupEphemeralRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/group/{jid}/ephemeral"), &req)
            .await
    }

    pub async fn get_request_participants(
        &self,
        jid: &str,
    ) -> Result<Vec<MembershipRequestItem>, AwapiError> {
        self.get_json(&format!("/group/{jid}/requestparticipants"))
            .await
    }

    pub async fn update_request_participants(
        &self,
        jid: &str,
        req: UpdateMembershipRequestsRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/group/{jid}/updaterequestparticipants"), &req)
            .await
    }

    pub async fn set_group_join_approval_mode(
        &self,
        jid: &str,
        req: SetGroupJoinApprovalRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/group/{jid}/joinapprovalmode"), &req)
            .await
    }

    // ---- Users, Labels & Calls ----

    pub async fn check_users(
        &self,
        req: CheckUsersRequest,
    ) -> Result<Vec<CheckUserResult>, AwapiError> {
        self.post_json("/user/check", &req).await
    }

    pub async fn user_info(&self, req: UserInfoRequest) -> Result<Vec<UserInfoItem>, AwapiError> {
        self.post_json("/user/info", &req).await
    }

    pub async fn get_avatar(
        &self,
        jid: &str,
        preview: bool,
    ) -> Result<AvatarResponse, AwapiError> {
        let mut url = reqwest::Url::parse(&format!("{}/user/avatar", self.base_url))
            .map_err(|e| AwapiError::InvalidConfig(e.to_string()))?;
        url.query_pairs_mut()
            .append_pair("jid", jid)
            .append_pair("preview", if preview { "true" } else { "false" });
        let resp = self
            .http
            .get(url)
            .bearer_auth(&self.token)
            .send()
            .await?;
        parse_response(resp).await
    }

    pub async fn get_privacy(&self) -> Result<UserPrivacyResponse, AwapiError> {
        self.get_json("/user/privacy").await
    }

    pub async fn set_privacy(
        &self,
        req: SetUserPrivacyRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json("/user/privacy", &req).await
    }

    pub async fn presence_subscribe(
        &self,
        req: UserPresenceSubscribeRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json("/user/presence/subscribe", &req).await
    }

    pub async fn business_profile(
        &self,
        req: BusinessProfileRequest,
    ) -> Result<BusinessProfileResponse, AwapiError> {
        self.post_json("/user/business-profile", &req).await
    }

    pub async fn list_contacts(&self) -> Result<Vec<ContactItemDto>, AwapiError> {
        self.get_json("/user/contacts").await
    }

    pub async fn block_user(&self, req: BlockUserRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/user/block", &req).await
    }

    pub async fn unblock_user(&self, req: BlockUserRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/user/unblock", &req).await
    }

    pub async fn blocklist(&self) -> Result<BlocklistResponse, AwapiError> {
        self.get_json("/user/blocklist").await
    }

    pub async fn edit_label(
        &self,
        req: LabelEditRequest,
    ) -> Result<LabelItemResponse, AwapiError> {
        self.post_json("/labels/edit", &req).await
    }

    pub async fn label_chat(&self, req: LabelChatRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/labels/chat", &req).await
    }

    pub async fn label_message(&self, req: LabelMessageRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/labels/message", &req).await
    }

    pub async fn reject_call(&self, req: RejectCallRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/call/reject", &req).await
    }

    // ---- Extended WAHA-compatible endpoints ----

    pub async fn get_capping(&self) -> Result<AccountCappingResponse, AwapiError> {
        self.get_json("/session/capping").await
    }

    pub async fn get_timelock(&self) -> Result<AccountTimelockResponse, AwapiError> {
        self.get_json("/session/timelock").await
    }

    pub async fn forward_message(
        &self,
        req: ForwardMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/forward", &req).await
    }

    pub async fn archive_chat(&self, req: ArchiveChatRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/chat/archive", &req).await
    }

    pub async fn clear_chat(&self, req: ClearChatRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/chat/clear", &req).await
    }

    pub async fn delete_chat(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        self.delete_json(&format!("/chat/{jid}")).await
    }

    pub async fn send_list(&self, req: SendListRequest) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/send/list", &req).await
    }

    pub async fn send_event(
        &self,
        req: SendEventRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/chat/send/event", &req).await
    }

    pub async fn new_message_id(&self) -> Result<NewMessageIdResponse, AwapiError> {
        self.get_json("/chat/new-message-id").await
    }

    pub async fn list_chats(
        &self,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> Result<Vec<CachedChatRecord>, AwapiError> {
        let mut qs = Vec::new();
        if let Some(l) = limit {
            qs.push(format!("limit={l}"));
        }
        if let Some(o) = offset {
            qs.push(format!("offset={o}"));
        }
        let path = if qs.is_empty() {
            "/chat/list".to_string()
        } else {
            format!("/chat/list?{}", qs.join("&"))
        };
        self.get_json(&path).await
    }

    pub async fn list_chat_messages(
        &self,
        jid: &str,
        limit: Option<usize>,
        before: Option<i64>,
    ) -> Result<Vec<CachedMessageRecord>, AwapiError> {
        let mut qs = Vec::new();
        if let Some(l) = limit {
            qs.push(format!("limit={l}"));
        }
        if let Some(b) = before {
            qs.push(format!("before={b}"));
        }
        let path = if qs.is_empty() {
            format!("/chat/{jid}/messages")
        } else {
            format!("/chat/{jid}/messages?{}", qs.join("&"))
        };
        self.get_json(&path).await
    }

    pub async fn get_chat_message(
        &self,
        jid: &str,
        message_id: &str,
    ) -> Result<CachedMessageRecord, AwapiError> {
        self.get_json(&format!("/chat/{jid}/messages/{message_id}"))
            .await
    }

    pub async fn join_group(
        &self,
        invite_code: impl Into<String>,
    ) -> Result<serde_json::Value, AwapiError> {
        self.post_json(
            "/group/join",
            &JoinGroupRequest {
                invite_code: invite_code.into(),
            },
        )
        .await
    }

    pub async fn group_join_info(
        &self,
        invite_code: &str,
    ) -> Result<GroupInfoResponse, AwapiError> {
        self.get_json(&format!("/group/join-info?invite_code={invite_code}"))
            .await
    }

    pub async fn leave_group(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        self.post_empty(&format!("/group/{jid}/leave")).await
    }

    pub async fn set_group_description(
        &self,
        jid: &str,
        description: Option<String>,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(
            &format!("/group/{jid}/description"),
            &SetGroupDescriptionRequest { description },
        )
        .await
    }

    pub async fn revoke_group_invite_link(
        &self,
        jid: &str,
    ) -> Result<GroupInviteLinkResponse, AwapiError> {
        self.post_empty(&format!("/group/{jid}/invitelink/revoke"))
            .await
    }

    pub async fn set_group_member_label(
        &self,
        jid: &str,
        label: impl Into<String>,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(
            &format!("/group/{jid}/member-label"),
            &SetGroupMemberLabelRequest {
                label: label.into(),
            },
        )
        .await
    }

    pub async fn set_group_share_history_mode(
        &self,
        jid: &str,
        mode: impl Into<String>,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(
            &format!("/group/{jid}/share-history-mode"),
            &SetGroupShareHistoryModeRequest { mode: mode.into() },
        )
        .await
    }

    pub async fn list_lids(&self) -> Result<Vec<LidMappingDto>, AwapiError> {
        self.get_json("/user/lids").await
    }

    pub async fn get_pn_by_lid(&self, lid: &str) -> Result<LidMappingDto, AwapiError> {
        self.get_json(&format!("/user/lids/{lid}")).await
    }

    pub async fn get_lid_by_pn(&self, phone: &str) -> Result<LidMappingDto, AwapiError> {
        self.get_json(&format!("/user/lids/pn/{phone}")).await
    }

    pub async fn list_presence(&self) -> Result<Vec<PresenceEntryDto>, AwapiError> {
        self.get_json("/user/presence").await
    }

    pub async fn get_presence(&self, jid: &str) -> Result<PresenceEntryDto, AwapiError> {
        self.get_json(&format!("/user/presence/{jid}")).await
    }

    pub async fn get_own_profile(&self) -> Result<OwnProfileResponse, AwapiError> {
        self.get_json("/user/profile/me").await
    }

    pub async fn set_profile_name(
        &self,
        name: impl Into<String>,
    ) -> Result<OkResponse, AwapiError> {
        self.put_json(
            "/user/profile/name",
            &SetProfileNameRequest { name: name.into() },
        )
        .await
    }

    pub async fn set_profile_status(
        &self,
        req: SetProfileStatusRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.put_json("/user/profile/status", &req).await
    }

    pub async fn set_profile_picture(
        &self,
        req: SetProfilePictureRequest,
    ) -> Result<SetProfilePictureResponse, AwapiError> {
        self.put_json("/user/profile/picture", &req).await
    }

    pub async fn delete_profile_picture(&self) -> Result<OkResponse, AwapiError> {
        self.delete_json("/user/profile/picture").await
    }

    pub async fn send_text_status(
        &self,
        req: SendTextStatusRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/status/text", &req).await
    }

    pub async fn send_image_status(
        &self,
        req: SendMediaStatusRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/status/image", &req).await
    }

    pub async fn send_video_status(
        &self,
        req: SendMediaStatusRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/status/video", &req).await
    }

    pub async fn revoke_status(
        &self,
        req: RevokeStatusRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json("/status/revoke", &req).await
    }

    pub async fn list_channels(&self) -> Result<Vec<ChannelMetadataDto>, AwapiError> {
        self.get_json("/channel/list").await
    }

    pub async fn create_channel(
        &self,
        req: CreateChannelRequest,
    ) -> Result<ChannelMetadataDto, AwapiError> {
        self.post_json("/channel/create", &req).await
    }

    pub async fn get_channel(&self, jid: &str) -> Result<ChannelMetadataDto, AwapiError> {
        self.get_json(&format!("/channel/{jid}")).await
    }

    pub async fn delete_channel(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        self.delete_json(&format!("/channel/{jid}")).await
    }

    pub async fn follow_channel(&self, jid: &str) -> Result<ChannelMetadataDto, AwapiError> {
        self.post_empty(&format!("/channel/{jid}/follow")).await
    }

    pub async fn unfollow_channel(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        self.post_empty(&format!("/channel/{jid}/unfollow")).await
    }

    pub async fn mute_channel(&self, jid: &str, muted: bool) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/channel/{jid}/mute"), &MuteChannelRequest { muted })
            .await
    }

    pub async fn get_channel_messages(
        &self,
        jid: &str,
        count: Option<u32>,
        before: Option<u64>,
    ) -> Result<Vec<ChannelMessageDto>, AwapiError> {
        let mut qs = Vec::new();
        if let Some(c) = count {
            qs.push(format!("count={c}"));
        }
        if let Some(b) = before {
            qs.push(format!("before={b}"));
        }
        let path = if qs.is_empty() {
            format!("/channel/{jid}/messages")
        } else {
            format!("/channel/{jid}/messages?{}", qs.join("&"))
        };
        self.get_json(&path).await
    }

    pub async fn send_channel_text(
        &self,
        jid: &str,
        text: impl Into<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json(
            &format!("/channel/{jid}/send/text"),
            &ChannelSendTextRequest { text: text.into() },
        )
        .await
    }

    pub async fn react_channel(
        &self,
        jid: &str,
        req: ChannelReactRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/channel/{jid}/react"), &req).await
    }

    pub async fn send_channel_poll(
        &self,
        jid: &str,
        req: ChannelSendPollRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.post_json(&format!("/channel/{jid}/poll"), &req).await
    }

    pub async fn vote_channel_poll(
        &self,
        jid: &str,
        req: ChannelPollVoteRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/channel/{jid}/poll/vote"), &req)
            .await
    }

    pub async fn edit_channel_message(
        &self,
        jid: &str,
        req: ChannelEditMessageRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/channel/{jid}/edit"), &req).await
    }

    pub async fn delete_channel_message(
        &self,
        jid: &str,
        req: ChannelDeleteMessageRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.post_json(&format!("/channel/{jid}/delete"), &req)
            .await
    }

    pub async fn list_labels(&self) -> Result<Vec<CachedLabelRecord>, AwapiError> {
        self.get_json("/labels").await
    }

    pub async fn list_chat_labels(&self, jid: &str) -> Result<Vec<CachedLabelRecord>, AwapiError> {
        self.get_json(&format!("/labels/chats/{jid}")).await
    }

    pub async fn list_chats_by_label(&self, label_id: &str) -> Result<Vec<String>, AwapiError> {
        self.get_json(&format!("/labels/{label_id}/chats")).await
    }

    // ---- Internal HTTP helpers ----

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self.http.get(&url).bearer_auth(&self.token).send().await?;
        parse_response(resp).await
    }

    async fn delete_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .delete(&url)
            .bearer_auth(&self.token)
            .send()
            .await?;
        parse_response(resp).await
    }

    async fn post_empty<T: DeserializeOwned>(&self, path: &str) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self.http.post(&url).bearer_auth(&self.token).send().await?;
        parse_response(resp).await
    }

    async fn post_json<B: serde::Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.token)
            .json(body)
            .send()
            .await?;
        parse_response(resp).await
    }

    async fn put_json<B: serde::Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .put(&url)
            .bearer_auth(&self.token)
            .json(body)
            .send()
            .await?;
        parse_response(resp).await
    }

    async fn patch_json<B: serde::Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .patch(&url)
            .bearer_auth(&self.token)
            .json(body)
            .send()
            .await?;
        parse_response(resp).await
    }
}

pub(crate) async fn parse_response<T: DeserializeOwned>(
    resp: reqwest::Response,
) -> Result<T, AwapiError> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp.json::<T>().await?);
    }
    Err(map_error_status(status, resp).await)
}

pub(crate) async fn parse_empty_response(resp: reqwest::Response) -> Result<(), AwapiError> {
    let status = resp.status();
    if status.is_success() {
        return Ok(());
    }
    Err(map_error_status(status, resp).await)
}

pub(crate) async fn map_error_status(
    status: StatusCode,
    resp: reqwest::Response,
) -> AwapiError {
    let retry_after_secs = resp
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    let text = resp.text().await.unwrap_or_default();
    let (code, message) = match serde_json::from_str::<ErrorBody>(&text) {
        Ok(b) => (b.code, b.error),
        Err(_) => ("http_error".to_string(), text),
    };

    match status {
        StatusCode::UNAUTHORIZED => AwapiError::Unauthorized { message },
        StatusCode::FORBIDDEN => AwapiError::Forbidden { message },
        StatusCode::TOO_MANY_REQUESTS => AwapiError::RateLimited { retry_after_secs },
        _ => AwapiError::Api {
            status: status.as_u16(),
            code,
            message,
        },
    }
}
