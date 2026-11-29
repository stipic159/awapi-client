use std::fmt;
use std::time::{Duration, Instant};

use bytes::Bytes;
use reqwest::multipart::{Form, Part};

use crate::config::ClientConfig;
use crate::error::AwapiError;
use crate::http::{
    HttpTransport, map_error_status, parse_response, require_non_empty, require_non_empty_slice,
};
use crate::types::requests::SendMediaJsonRequest;
use crate::types::{
    AccountCappingResponse, AccountTimelockResponse, ArchiveChatRequest, AvatarResponse,
    BlockUserRequest, BlocklistResponse, BusinessCatalogQuery, BusinessCatalogResponse,
    BusinessCollectionsQuery, BusinessCollectionsResponse, BusinessOrderResponse,
    BusinessProfileRequest, BusinessProfileResponse, CachedChatRecord, CachedLabelRecord,
    CachedMessageRecord, ChannelDeleteMessageRequest, ChannelEditMessageRequest,
    ChannelFollowerDto, ChannelJidBodyRequest, ChannelMessageDto, ChannelMetadataDto,
    ChannelPollVoteRequest, ChannelReactRequest, ChannelSendPollRequest, ChannelSendTextRequest,
    CheckUserResult, CheckUsersRequest, ClearChatRequest, CommunityJidRequest,
    CommunityOverviewDto, CommunityRemoveParticipantsRequest, CommunitySubgroupDto,
    ContactItemDto, CreateChannelRequest, CreateCommunityRequest, CreateCommunitySubgroupRequest,
    CreateGroupRequest, DeleteMessageRequest, DownloadedMedia, EditMessageRequest,
    ForwardMessageRequest, GroupInfoResponse, GroupInviteLinkResponse, GroupOverviewDto,
    GroupParticipantsRequest, GroupSettingsRequest, HealthResponse, JoinCommunitySubgroupRequest,
    JoinGroupRequest, LabelChatRequest, LabelEditRequest, LabelItemResponse, LabelMessageRequest,
    LidMappingDto, LinkCommunitySubgroupsRequest, LinkSubgroupsResponse, MarkPlayedRequest,
    MarkReadRequest, MediaKind, MediaUpload, MembershipRequestItem, MessageSentResponse,
    MuteChannelRequest, MuteChatRequest, NewMessageIdResponse, OkResponse, OwnProfileResponse,
    PairCodeRequest, PairCodeResponse, PinChatRequest, PinMessageRequest, PollVoteRequest,
    PresenceEntryDto, PresenceRequest, QrResponse, RejectCallRequest, RevokeStatusRequest,
    S3ConfigResponse, S3TestResponse, SendCarouselRequest, SendCatalogMessageRequest,
    SendCommunityCommentRequest, SendContactRequest, SendEventRequest, SendLinkPreviewRequest,
    SendListRequest, SendLiveLocationRequest, SendLocationRequest, SendMediaMeta,
    SendMediaStatusRequest, SendPollRequest, SendProductMessageRequest, SendQuizRequest,
    SendReactionRequest, SendTemplateRequest, SendTextRequest, SendTextStatusRequest,
    SessionRuntimeStatus, SessionSettings, SessionSettingsPatch, SessionState, SessionTokenRecord,
    SetBusinessCoverPhotoRequest, SetChannelPictureRequest, SetGroupDescriptionRequest,
    SetGroupEphemeralRequest, SetGroupJoinApprovalRequest, SetGroupLockedRequest,
    SetGroupMemberAddModeRequest, SetGroupMemberLabelRequest, SetGroupPhotoRequest,
    SetGroupShareHistoryModeRequest, SetProfileNameRequest, SetProfilePictureRequest,
    SetProfilePictureResponse, SetProfileStatusRequest, SetQuickReplyRequest,
    SetUserPrivacyRequest, StarMessageRequest, UnlinkCommunitySubgroupsRequest,
    UnlinkSubgroupsResponse, UnreadChatRequest, UpdateBusinessProfileRequest, UpdateChannelRequest,
    UpdateGroupNameRequest, UpdateMembershipRequestsRequest, UpdateProxyRequest,
    UpdateS3ConfigRequest, UpdateWebhookRequest, UserInfoItem, UserInfoRequest,
    UserPresenceSubscribeRequest, UserPrivacyResponse, WebhookConfigResponse,
};
use crate::ws::EventStream;

#[derive(Clone)]
pub struct AwapiClient {
    transport: HttpTransport,
    media_http: reqwest::Client,
}

impl fmt::Debug for AwapiClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AwapiClient")
            .field("base_url", &self.transport.base_url)
            .field("token", &"***")
            .field("config", &self.transport.config)
            .finish()
    }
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
        require_non_empty("base_url", &base_url)?;
        let token = token.into();
        require_non_empty("token", &token)?;

        let media_http = reqwest::Client::builder()
            .timeout(config.media_timeout)
            .build()?;
        let transport = HttpTransport::new(base_url, token, config)?;

        Ok(Self {
            transport,
            media_http,
        })
    }

    pub fn base_url(&self) -> &str {
        &self.transport.base_url
    }

    pub fn subscribe(&self) -> EventStream {
        EventStream::connect(
            self.transport.base_url.clone(),
            self.transport.token.clone(),
            self.transport.config.clone(),
        )
    }

    // ---- Health & Observability ----

    pub async fn health(&self) -> Result<HealthResponse, AwapiError> {
        self.transport.get_public_json("/health").await
    }

    pub async fn readyz(&self) -> Result<HealthResponse, AwapiError> {
        self.transport.get_public_json("/readyz").await
    }

    pub async fn metrics(&self) -> Result<String, AwapiError> {
        self.transport.get_public_text("/metrics").await
    }

    // ---- Session ----

    pub async fn status(&self) -> Result<SessionRuntimeStatus, AwapiError> {
        self.transport.get_json("/session/status").await
    }

    pub async fn connect(&self) -> Result<SessionRuntimeStatus, AwapiError> {
        self.transport.post_empty("/session/connect").await
    }

    /// Ensures the session is connecting or connected: if `Disconnected` or `LoggedOut`, calls `connect()`.
    pub async fn ensure_connected(&self) -> Result<SessionRuntimeStatus, AwapiError> {
        let current = self.status().await?;
        if matches!(
            current.state,
            SessionState::Disconnected | SessionState::LoggedOut
        ) {
            return self.connect().await;
        }
        Ok(current)
    }

    /// Returns `true` if the session is currently in `SessionState::Connected`.
    pub async fn is_connected(&self) -> Result<bool, AwapiError> {
        Ok(self.status().await?.state == SessionState::Connected)
    }

    /// Polls `status()` until the session reaches `SessionState::Connected` or `timeout` elapses.
    pub async fn wait_until_connected(
        &self,
        timeout: Duration,
        poll_interval: Duration,
    ) -> Result<SessionRuntimeStatus, AwapiError> {
        let deadline = Instant::now() + timeout;
        let interval = poll_interval.max(Duration::from_millis(50));
        loop {
            let st = self.status().await?;
            if st.state == SessionState::Connected {
                return Ok(st);
            }
            if Instant::now() >= deadline {
                return Err(AwapiError::Api {
                    status: 408,
                    code: "session_connect_timeout".into(),
                    message: format!(
                        "session '{}' did not reach connected state within {:?} (last state: {:?})",
                        st.session_id, timeout, st.state
                    ),
                });
            }
            tokio::time::sleep(interval).await;
        }
    }

    pub async fn disconnect(&self) -> Result<(), AwapiError> {
        self.transport
            .post_empty_no_body("/session/disconnect")
            .await
    }

    pub async fn logout(&self) -> Result<OkResponse, AwapiError> {
        self.transport.post_empty("/session/logout").await
    }

    pub async fn qr(&self) -> Result<QrResponse, AwapiError> {
        self.transport.get_json("/session/qr").await
    }

    pub async fn pair(&self, req: PairCodeRequest) -> Result<PairCodeResponse, AwapiError> {
        require_non_empty("phone_number", &req.phone_number)?;
        self.transport.post_json("/session/pair", &req).await
    }

    pub async fn who_am_i(&self) -> Result<SessionTokenRecord, AwapiError> {
        self.transport.get_json("/session/tokens/me").await
    }

    pub async fn get_webhook(&self) -> Result<WebhookConfigResponse, AwapiError> {
        self.transport.get_json("/session/webhook").await
    }

    pub async fn update_webhook(
        &self,
        req: UpdateWebhookRequest,
    ) -> Result<WebhookConfigResponse, AwapiError> {
        self.transport.put_json("/session/webhook", &req).await
    }

    pub async fn update_proxy(&self, req: UpdateProxyRequest) -> Result<OkResponse, AwapiError> {
        self.transport.put_json("/session/proxy", &req).await
    }

    pub async fn get_s3_config(&self) -> Result<S3ConfigResponse, AwapiError> {
        self.transport.get_json("/session/s3/config").await
    }

    pub async fn update_s3_config(
        &self,
        req: UpdateS3ConfigRequest,
    ) -> Result<S3ConfigResponse, AwapiError> {
        require_non_empty("endpoint", &req.endpoint)?;
        require_non_empty("bucket", &req.bucket)?;
        self.transport.put_json("/session/s3/config", &req).await
    }

    pub async fn delete_s3_config(&self) -> Result<OkResponse, AwapiError> {
        self.transport.delete_json("/session/s3/config").await
    }

    pub async fn test_s3_config(&self) -> Result<S3TestResponse, AwapiError> {
        self.transport.post_empty("/session/s3/test").await
    }

    pub async fn get_settings(&self) -> Result<SessionSettings, AwapiError> {
        self.transport.get_json("/session/settings").await
    }

    pub async fn update_settings(
        &self,
        patch: SessionSettingsPatch,
    ) -> Result<SessionSettings, AwapiError> {
        self.transport.patch_json("/session/settings", &patch).await
    }

    // ---- Chat ----

    pub async fn send_text_to(
        &self,
        to: impl Into<String>,
        text: impl Into<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_text(SendTextRequest::new(to, text)).await
    }

    pub async fn send_text(
        &self,
        req: SendTextRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("text", &req.text)?;
        self.transport.post_json("/chat/send/text", &req).await
    }

    pub async fn react(
        &self,
        req: SendReactionRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("message_id", &req.message_id)?;
        self.transport.post_json("/chat/react", &req).await
    }

    pub async fn edit_message(
        &self,
        req: EditMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("message_id", &req.message_id)?;
        require_non_empty("text", &req.text)?;
        self.transport.post_json("/chat/edit", &req).await
    }

    pub async fn delete_message(
        &self,
        req: DeleteMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("message_id", &req.message_id)?;
        self.transport.post_json("/chat/delete", &req).await
    }

    pub async fn mark_read(&self, req: MarkReadRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty_slice("message_ids", &req.message_ids)?;
        self.transport.post_json("/chat/markread", &req).await
    }

    pub async fn set_presence(&self, req: PresenceRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        self.transport.post_json("/chat/presence", &req).await
    }

    /// Sends a "composing" (typing) chat presence indicator to `to`.
    pub async fn send_typing(&self, to: impl Into<String>) -> Result<OkResponse, AwapiError> {
        self.set_presence(PresenceRequest {
            to: to.into(),
            state: crate::types::ChatPresenceKind::Composing,
        })
        .await
    }

    /// Sends a "paused" chat presence indicator to `to`.
    pub async fn send_paused(&self, to: impl Into<String>) -> Result<OkResponse, AwapiError> {
        self.set_presence(PresenceRequest {
            to: to.into(),
            state: crate::types::ChatPresenceKind::Paused,
        })
        .await
    }

    pub async fn send_poll(
        &self,
        req: SendPollRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("question", &req.question)?;
        require_non_empty_slice("options", &req.options)?;
        self.transport.post_json("/chat/send/poll", &req).await
    }

    pub async fn poll_vote(
        &self,
        req: PollVoteRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("poll_message_id", &req.poll_message_id)?;
        self.transport.post_json("/chat/poll/vote", &req).await
    }

    pub async fn send_location(
        &self,
        req: SendLocationRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        self.transport.post_json("/chat/send/location", &req).await
    }

    pub async fn send_contact(
        &self,
        req: SendContactRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("vcard", &req.vcard)?;
        self.transport.post_json("/chat/send/contact", &req).await
    }

    pub async fn mark_played(&self, req: MarkPlayedRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty_slice("message_ids", &req.message_ids)?;
        self.transport.post_json("/chat/markplayed", &req).await
    }

    pub async fn pin_message(
        &self,
        req: PinMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("message_id", &req.message_id)?;
        self.transport.post_json("/chat/pin", &req).await
    }

    pub async fn pin_chat(&self, req: PinChatRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("chat_jid", &req.chat_jid)?;
        self.transport.post_json("/chat/pinchat", &req).await
    }

    pub async fn star_message(&self, req: StarMessageRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("message_id", &req.message_id)?;
        self.transport.post_json("/chat/star", &req).await
    }

    pub async fn mute_chat(&self, req: MuteChatRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("chat_jid", &req.chat_jid)?;
        self.transport.post_json("/chat/mute", &req).await
    }

    pub async fn unread_chat(&self, req: UnreadChatRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("chat_jid", &req.chat_jid)?;
        self.transport.post_json("/chat/unread", &req).await
    }

    pub async fn send_template(
        &self,
        req: SendTemplateRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        self.transport.post_json("/chat/send/template", &req).await
    }

    pub async fn send_carousel(
        &self,
        req: SendCarouselRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        self.transport.post_json("/chat/send/carousel", &req).await
    }

    // ---- Media ----

    pub async fn send_media(
        &self,
        mut meta: SendMediaMeta,
        upload: MediaUpload,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &meta.to)?;
        let url = format!("{}/media/send", self.transport.base_url);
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
                    .bearer_auth(&self.transport.token)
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
                    .bearer_auth(&self.transport.token)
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
                    .bearer_auth(&self.transport.token)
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
        require_non_empty("media_handle", media_handle)?;
        let url = format!("{}/media/download", self.transport.base_url);
        let resp = self
            .media_http
            .post(&url)
            .bearer_auth(&self.transport.token)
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
        require_non_empty("subject", &req.subject)?;
        self.transport.post_json("/group/create", &req).await
    }

    pub async fn list_groups(&self) -> Result<Vec<GroupOverviewDto>, AwapiError> {
        self.transport.get_json("/group/list").await
    }

    pub async fn get_group(&self, jid: &str) -> Result<GroupInfoResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self.transport.build_url_segments(&["group", jid], &[])?;
        self.transport.get_json_url(url).await
    }

    pub async fn invite_link(
        &self,
        jid: &str,
        reset: bool,
    ) -> Result<GroupInviteLinkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self.transport.build_url_segments(
            &["group", jid, "invitelink"],
            &[("reset", if reset { "true" } else { "false" })],
        )?;
        self.transport.get_json_url(url).await
    }

    pub async fn update_group_participants(
        &self,
        jid: &str,
        req: GroupParticipantsRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        require_non_empty_slice("participants", &req.participants)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "participants"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn update_group_settings(
        &self,
        jid: &str,
        req: GroupSettingsRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "settings"], &[])?;
        self.transport.patch_json_url(url, &req).await
    }

    pub async fn set_group_name(
        &self,
        jid: &str,
        req: UpdateGroupNameRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "name"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn set_group_photo(
        &self,
        jid: &str,
        req: SetGroupPhotoRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "photo"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn remove_group_photo(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "photo", "remove"], &[])?;
        self.transport.post_empty_url(url).await
    }

    pub async fn set_group_locked(
        &self,
        jid: &str,
        req: SetGroupLockedRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "locked"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn set_group_member_add_mode(
        &self,
        jid: &str,
        req: SetGroupMemberAddModeRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "memberaddmode"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn set_group_ephemeral(
        &self,
        jid: &str,
        req: SetGroupEphemeralRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "ephemeral"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn get_request_participants(
        &self,
        jid: &str,
    ) -> Result<Vec<MembershipRequestItem>, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "requestparticipants"], &[])?;
        self.transport.get_json_url(url).await
    }

    pub async fn update_request_participants(
        &self,
        jid: &str,
        req: UpdateMembershipRequestsRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "updaterequestparticipants"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn set_group_join_approval_mode(
        &self,
        jid: &str,
        req: SetGroupJoinApprovalRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "joinapprovalmode"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    // ---- Users, Labels & Calls ----

    pub async fn check_users(
        &self,
        req: CheckUsersRequest,
    ) -> Result<Vec<CheckUserResult>, AwapiError> {
        require_non_empty_slice("phones", &req.phones)?;
        self.transport.post_json("/user/check", &req).await
    }

    /// Checks WhatsApp registration for a single phone number.
    pub async fn check_user(
        &self,
        phone: impl Into<String>,
    ) -> Result<Option<CheckUserResult>, AwapiError> {
        let phone = phone.into();
        require_non_empty("phone", &phone)?;
        let res = self
            .check_users(CheckUsersRequest {
                phones: vec![phone],
            })
            .await?;
        Ok(res.into_iter().next())
    }

    /// Returns `true` if the given phone number is registered on WhatsApp.
    pub async fn is_registered(&self, phone: impl Into<String>) -> Result<bool, AwapiError> {
        Ok(self
            .check_user(phone)
            .await?
            .is_some_and(|r| r.is_registered))
    }

    pub async fn user_info(&self, req: UserInfoRequest) -> Result<Vec<UserInfoItem>, AwapiError> {
        require_non_empty_slice("jids", &req.jids)?;
        self.transport.post_json("/user/info", &req).await
    }

    pub async fn get_avatar(
        &self,
        jid: &str,
        preview: bool,
    ) -> Result<AvatarResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self.transport.build_url_segments(
            &["user", "avatar"],
            &[
                ("jid", jid),
                ("preview", if preview { "true" } else { "false" }),
            ],
        )?;
        self.transport.get_json_url(url).await
    }

    pub async fn get_privacy(&self) -> Result<UserPrivacyResponse, AwapiError> {
        self.transport.get_json("/user/privacy").await
    }

    pub async fn set_privacy(
        &self,
        req: SetUserPrivacyRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.transport.post_json("/user/privacy", &req).await
    }

    pub async fn presence_subscribe(
        &self,
        req: UserPresenceSubscribeRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", &req.jid)?;
        self.transport
            .post_json("/user/presence/subscribe", &req)
            .await
    }

    pub async fn business_profile(
        &self,
        req: BusinessProfileRequest,
    ) -> Result<BusinessProfileResponse, AwapiError> {
        require_non_empty("jid", &req.jid)?;
        self.transport
            .post_json("/user/business-profile", &req)
            .await
    }

    pub async fn list_contacts(&self) -> Result<Vec<ContactItemDto>, AwapiError> {
        self.transport.get_json("/user/contacts").await
    }

    pub async fn block_user(&self, req: BlockUserRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", &req.jid)?;
        self.transport.post_json("/user/block", &req).await
    }

    pub async fn unblock_user(&self, req: BlockUserRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", &req.jid)?;
        self.transport.post_json("/user/unblock", &req).await
    }

    pub async fn blocklist(&self) -> Result<BlocklistResponse, AwapiError> {
        self.transport.get_json("/user/blocklist").await
    }

    pub async fn edit_label(
        &self,
        req: LabelEditRequest,
    ) -> Result<LabelItemResponse, AwapiError> {
        self.transport.post_json("/labels/edit", &req).await
    }

    pub async fn label_chat(&self, req: LabelChatRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("label_id", &req.label_id)?;
        require_non_empty("chat_jid", &req.chat_jid)?;
        self.transport.post_json("/labels/chat", &req).await
    }

    pub async fn label_message(&self, req: LabelMessageRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("label_id", &req.label_id)?;
        require_non_empty("chat_jid", &req.chat_jid)?;
        require_non_empty("message_id", &req.message_id)?;
        self.transport.post_json("/labels/message", &req).await
    }

    pub async fn reject_call(&self, req: RejectCallRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("call_id", &req.call_id)?;
        require_non_empty("from_jid", &req.from_jid)?;
        self.transport.post_json("/call/reject", &req).await
    }

    // ---- Extended WAHA-compatible endpoints ----

    pub async fn get_capping(&self) -> Result<AccountCappingResponse, AwapiError> {
        self.transport.get_json("/session/capping").await
    }

    pub async fn get_timelock(&self) -> Result<AccountTimelockResponse, AwapiError> {
        self.transport.get_json("/session/timelock").await
    }

    pub async fn forward_message(
        &self,
        req: ForwardMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("from_chat_jid", &req.from_chat_jid)?;
        require_non_empty("message_id", &req.message_id)?;
        require_non_empty("to_chat_jid", &req.to_chat_jid)?;
        self.transport.post_json("/chat/forward", &req).await
    }

    pub async fn archive_chat(&self, req: ArchiveChatRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("chat_jid", &req.chat_jid)?;
        self.transport.post_json("/chat/archive", &req).await
    }

    pub async fn clear_chat(&self, req: ClearChatRequest) -> Result<OkResponse, AwapiError> {
        require_non_empty("chat_jid", &req.chat_jid)?;
        self.transport.post_json("/chat/clear", &req).await
    }

    pub async fn delete_chat(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self.transport.build_url_segments(&["chat", jid], &[])?;
        self.transport.delete_json_url(url).await
    }

    pub async fn send_list(&self, req: SendListRequest) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        self.transport.post_json("/chat/send/list", &req).await
    }

    pub async fn send_event(
        &self,
        req: SendEventRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        self.transport.post_json("/chat/send/event", &req).await
    }

    pub async fn new_message_id(&self) -> Result<NewMessageIdResponse, AwapiError> {
        self.transport.get_json("/chat/new-message-id").await
    }

    pub async fn list_chats(
        &self,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> Result<Vec<CachedChatRecord>, AwapiError> {
        let mut query_owned: Vec<(&str, String)> = Vec::new();
        if let Some(l) = limit {
            query_owned.push(("limit", l.to_string()));
        }
        if let Some(o) = offset {
            query_owned.push(("offset", o.to_string()));
        }
        let query: Vec<(&str, &str)> = query_owned.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let url = self
            .transport
            .build_url_segments(&["chat", "list"], &query)?;
        self.transport.get_json_url(url).await
    }

    pub async fn list_chat_messages(
        &self,
        jid: &str,
        limit: Option<usize>,
        before: Option<i64>,
    ) -> Result<Vec<CachedMessageRecord>, AwapiError> {
        require_non_empty("jid", jid)?;
        let mut query_owned: Vec<(&str, String)> = Vec::new();
        if let Some(l) = limit {
            query_owned.push(("limit", l.to_string()));
        }
        if let Some(b) = before {
            query_owned.push(("before", b.to_string()));
        }
        let query: Vec<(&str, &str)> = query_owned.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let url = self
            .transport
            .build_url_segments(&["chat", jid, "messages"], &query)?;
        self.transport.get_json_url(url).await
    }

    pub async fn get_chat_message(
        &self,
        jid: &str,
        message_id: &str,
    ) -> Result<CachedMessageRecord, AwapiError> {
        require_non_empty("jid", jid)?;
        require_non_empty("message_id", message_id)?;
        let url = self
            .transport
            .build_url_segments(&["chat", jid, "messages", message_id], &[])?;
        self.transport.get_json_url(url).await
    }

    pub async fn join_group(
        &self,
        invite_code: impl Into<String>,
    ) -> Result<serde_json::Value, AwapiError> {
        let invite_code = invite_code.into();
        require_non_empty("invite_code", &invite_code)?;
        self.transport
            .post_json("/group/join", &JoinGroupRequest { invite_code })
            .await
    }

    pub async fn group_join_info(
        &self,
        invite_code: &str,
    ) -> Result<GroupInfoResponse, AwapiError> {
        require_non_empty("invite_code", invite_code)?;
        let url = self.transport.build_url_segments(
            &["group", "join-info"],
            &[("invite_code", invite_code)],
        )?;
        self.transport.get_json_url(url).await
    }

    pub async fn leave_group(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "leave"], &[])?;
        self.transport.post_empty_url(url).await
    }

    pub async fn set_group_description(
        &self,
        jid: &str,
        description: Option<String>,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "description"], &[])?;
        self.transport
            .post_json_url(url, &SetGroupDescriptionRequest { description })
            .await
    }

    pub async fn revoke_group_invite_link(
        &self,
        jid: &str,
    ) -> Result<GroupInviteLinkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "invitelink", "revoke"], &[])?;
        self.transport.post_empty_url(url).await
    }

    pub async fn set_group_member_label(
        &self,
        jid: &str,
        label: impl Into<String>,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "member-label"], &[])?;
        self.transport
            .post_json_url(
                url,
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
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["group", jid, "share-history-mode"], &[])?;
        self.transport
            .post_json_url(url, &SetGroupShareHistoryModeRequest { mode: mode.into() })
            .await
    }

    pub async fn list_lids(&self) -> Result<Vec<LidMappingDto>, AwapiError> {
        self.transport.get_json("/user/lids").await
    }

    pub async fn get_pn_by_lid(&self, lid: &str) -> Result<LidMappingDto, AwapiError> {
        require_non_empty("lid", lid)?;
        let url = self
            .transport
            .build_url_segments(&["user", "lids", lid], &[])?;
        self.transport.get_json_url(url).await
    }

    pub async fn get_lid_by_pn(&self, phone: &str) -> Result<LidMappingDto, AwapiError> {
        require_non_empty("phone", phone)?;
        let url = self
            .transport
            .build_url_segments(&["user", "lids", "pn", phone], &[])?;
        self.transport.get_json_url(url).await
    }

    /// Resolves a JID (`@s.whatsapp.net` or `@lid`) to a phone number string if known.
    /// For `@s.whatsapp.net` extracts the user part locally; for `@lid` queries `/user/lids/{lid}`.
    pub async fn resolve_pn(&self, jid_or_lid: &str) -> Result<Option<String>, AwapiError> {
        require_non_empty("jid_or_lid", jid_or_lid)?;
        if crate::jid::is_pn_jid(jid_or_lid) {
            return Ok(crate::jid::jid_user(jid_or_lid).map(ToString::to_string));
        }
        if crate::jid::is_lid_jid(jid_or_lid) {
            let mapping = self.get_pn_by_lid(jid_or_lid).await?;
            if mapping.phone_number.trim().is_empty() {
                return Ok(None);
            }
            let pn = crate::jid::jid_user(&mapping.phone_number)
                .unwrap_or(&mapping.phone_number)
                .to_string();
            return Ok(Some(pn));
        }
        Ok(None)
    }

    pub async fn list_presence(&self) -> Result<Vec<PresenceEntryDto>, AwapiError> {
        self.transport.get_json("/user/presence").await
    }

    pub async fn get_presence(&self, jid: &str) -> Result<PresenceEntryDto, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["user", "presence", jid], &[])?;
        self.transport.get_json_url(url).await
    }

    pub async fn get_own_profile(&self) -> Result<OwnProfileResponse, AwapiError> {
        self.transport.get_json("/user/profile/me").await
    }

    pub async fn set_profile_name(
        &self,
        name: impl Into<String>,
    ) -> Result<OkResponse, AwapiError> {
        self.transport
            .put_json("/user/profile/name", &SetProfileNameRequest { name: name.into() })
            .await
    }

    pub async fn set_profile_status(
        &self,
        req: SetProfileStatusRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.transport.put_json("/user/profile/status", &req).await
    }

    pub async fn set_profile_picture(
        &self,
        req: SetProfilePictureRequest,
    ) -> Result<SetProfilePictureResponse, AwapiError> {
        self.transport.put_json("/user/profile/picture", &req).await
    }

    pub async fn delete_profile_picture(&self) -> Result<OkResponse, AwapiError> {
        self.transport.delete_json("/user/profile/picture").await
    }

    pub async fn send_text_status(
        &self,
        req: SendTextStatusRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.transport.post_json("/status/text", &req).await
    }

    pub async fn send_image_status(
        &self,
        req: SendMediaStatusRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.transport.post_json("/status/image", &req).await
    }

    pub async fn send_video_status(
        &self,
        req: SendMediaStatusRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.transport.post_json("/status/video", &req).await
    }

    pub async fn revoke_status(
        &self,
        req: RevokeStatusRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("message_id", &req.message_id)?;
        self.transport.post_json("/status/revoke", &req).await
    }

    pub async fn list_channels(&self) -> Result<Vec<ChannelMetadataDto>, AwapiError> {
        self.transport.get_json("/channel/list").await
    }

    pub async fn create_channel(
        &self,
        req: CreateChannelRequest,
    ) -> Result<ChannelMetadataDto, AwapiError> {
        require_non_empty("name", &req.name)?;
        self.transport.post_json("/channel/create", &req).await
    }

    pub async fn get_channel(&self, jid: &str) -> Result<ChannelMetadataDto, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self.transport.build_url_segments(&["channel", jid], &[])?;
        self.transport.get_json_url(url).await
    }

    pub async fn delete_channel(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self.transport.build_url_segments(&["channel", jid], &[])?;
        self.transport.delete_json_url(url).await
    }

    pub async fn follow_channel(&self, jid: &str) -> Result<ChannelMetadataDto, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "follow"], &[])?;
        self.transport.post_empty_url(url).await
    }

    pub async fn unfollow_channel(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "unfollow"], &[])?;
        self.transport.post_empty_url(url).await
    }

    pub async fn mute_channel(&self, jid: &str, muted: bool) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "mute"], &[])?;
        self.transport
            .post_json_url(url, &MuteChannelRequest { muted })
            .await
    }

    pub async fn get_channel_messages(
        &self,
        jid: &str,
        count: Option<u32>,
        before: Option<u64>,
    ) -> Result<Vec<ChannelMessageDto>, AwapiError> {
        require_non_empty("jid", jid)?;
        let mut query_owned: Vec<(&str, String)> = Vec::new();
        if let Some(c) = count {
            query_owned.push(("count", c.to_string()));
        }
        if let Some(b) = before {
            query_owned.push(("before", b.to_string()));
        }
        let query: Vec<(&str, &str)> = query_owned.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "messages"], &query)?;
        self.transport.get_json_url(url).await
    }

    pub async fn send_channel_text(
        &self,
        jid: &str,
        text: impl Into<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let text = text.into();
        require_non_empty("text", &text)?;
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "send", "text"], &[])?;
        self.transport
            .post_json_url(url, &ChannelSendTextRequest { text })
            .await
    }

    pub async fn react_channel(
        &self,
        jid: &str,
        req: ChannelReactRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "react"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn send_channel_poll(
        &self,
        jid: &str,
        req: ChannelSendPollRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "poll"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn vote_channel_poll(
        &self,
        jid: &str,
        req: ChannelPollVoteRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "poll", "vote"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn edit_channel_message(
        &self,
        jid: &str,
        req: ChannelEditMessageRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "edit"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn delete_channel_message(
        &self,
        jid: &str,
        req: ChannelDeleteMessageRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["channel", jid, "delete"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn list_labels(&self) -> Result<Vec<CachedLabelRecord>, AwapiError> {
        self.transport.get_json("/labels").await
    }

    pub async fn list_chat_labels(&self, jid: &str) -> Result<Vec<CachedLabelRecord>, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["labels", "chats", jid], &[])?;
        self.transport.get_json_url(url).await
    }

    pub async fn list_chats_by_label(&self, label_id: &str) -> Result<Vec<String>, AwapiError> {
        require_non_empty("label_id", label_id)?;
        let url = self
            .transport
            .build_url_segments(&["labels", label_id, "chats"], &[])?;
        self.transport.get_json_url(url).await
    }

    // ---- Rich Messages & Media Ergonomic Helpers ----

    async fn send_media_kind(
        &self,
        to: impl Into<String>,
        kind: MediaKind,
        media: MediaUpload,
        caption: Option<String>,
        is_voice_note: bool,
    ) -> Result<MessageSentResponse, AwapiError> {
        let meta = SendMediaMeta {
            to: to.into(),
            kind,
            mimetype: None,
            filename: None,
            caption,
            is_voice_note,
            reply_to_id: None,
            reply_to_participant: None,
            reply_to_text: None,
        };
        self.send_media(meta, media).await
    }

    pub async fn send_image(
        &self,
        to: impl Into<String>,
        media: MediaUpload,
        caption: Option<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_media_kind(to, MediaKind::Image, media, caption, false)
            .await
    }

    pub async fn send_video(
        &self,
        to: impl Into<String>,
        media: MediaUpload,
        caption: Option<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_media_kind(to, MediaKind::Video, media, caption, false)
            .await
    }

    /// Send a WhatsApp video note (PTV / кружок).
    pub async fn send_ptv(
        &self,
        to: impl Into<String>,
        media: MediaUpload,
        caption: Option<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_media_kind(to, MediaKind::Ptv, media, caption, false)
            .await
    }

    /// Send an animated GIF (MP4 video with `gif_playback`).
    pub async fn send_gif(
        &self,
        to: impl Into<String>,
        media: MediaUpload,
        caption: Option<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_media_kind(to, MediaKind::Gif, media, caption, false)
            .await
    }

    pub async fn send_voice(
        &self,
        to: impl Into<String>,
        media: MediaUpload,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_media_kind(to, MediaKind::Audio, media, None, true)
            .await
    }

    pub async fn send_document(
        &self,
        to: impl Into<String>,
        media: MediaUpload,
        caption: Option<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_media_kind(to, MediaKind::Document, media, caption, false)
            .await
    }

    pub async fn send_sticker(
        &self,
        to: impl Into<String>,
        media: MediaUpload,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_media_kind(to, MediaKind::Sticker, media, None, false)
            .await
    }

    pub async fn send_live_location(
        &self,
        req: SendLiveLocationRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        self.transport
            .post_json("/chat/send/live-location", &req)
            .await
    }

    pub async fn send_live_location_coords(
        &self,
        to: impl Into<String>,
        latitude: f64,
        longitude: f64,
        caption: Option<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_live_location(SendLiveLocationRequest {
            to: to.into(),
            latitude,
            longitude,
            accuracy_in_meters: None,
            speed_in_mps: None,
            degrees_clockwise: None,
            caption,
            sequence_number: None,
            jpeg_thumbnail_base64: None,
        })
        .await
    }

    pub async fn send_quiz(&self, req: SendQuizRequest) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("question", &req.question)?;
        require_non_empty_slice("options", &req.options)?;
        self.transport.post_json("/chat/send/quiz", &req).await
    }

    pub async fn send_quiz_to(
        &self,
        to: impl Into<String>,
        question: impl Into<String>,
        options: Vec<String>,
        correct_option: usize,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_quiz(SendQuizRequest {
            to: to.into(),
            question: question.into(),
            options,
            correct_option,
        })
        .await
    }

    pub async fn send_link_preview(
        &self,
        req: SendLinkPreviewRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("text", &req.text)?;
        self.transport
            .post_json("/chat/send/link-preview", &req)
            .await
    }

    pub async fn send_link_preview_to(
        &self,
        to: impl Into<String>,
        text: impl Into<String>,
        title: Option<String>,
        description: Option<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_link_preview(SendLinkPreviewRequest {
            to: to.into(),
            text: text.into(),
            matched_text: None,
            title,
            description,
            jpeg_thumbnail_base64: None,
        })
        .await
    }

    // ---- Business ----

    pub async fn get_business_catalog(
        &self,
        q: BusinessCatalogQuery,
    ) -> Result<BusinessCatalogResponse, AwapiError> {
        let mut params = Vec::new();
        if let Some(j) = q.jid {
            params.push(("jid", j));
        }
        if let Some(l) = q.limit {
            params.push(("limit", l.to_string()));
        }
        if let Some(a) = q.after {
            params.push(("after", a));
        }
        if let Some(w) = q.image_width {
            params.push(("image_width", w.to_string()));
        }
        if let Some(h) = q.image_height {
            params.push(("image_height", h.to_string()));
        }
        if let Some(s) = q.allow_shop_source {
            params.push(("allow_shop_source", s.to_string()));
        }
        let pairs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let url = self
            .transport
            .build_url_segments(&["business", "catalog"], &pairs)?;
        self.transport.get_json_url(url).await
    }

    /// Shortcut to fetch the authenticated account's own catalog.
    pub async fn get_own_catalog(
        &self,
        limit: u32,
        after: Option<String>,
    ) -> Result<BusinessCatalogResponse, AwapiError> {
        self.get_business_catalog(BusinessCatalogQuery {
            limit: Some(limit),
            after,
            ..Default::default()
        })
        .await
    }

    pub async fn get_business_collections(
        &self,
        q: BusinessCollectionsQuery,
    ) -> Result<BusinessCollectionsResponse, AwapiError> {
        let mut params = Vec::new();
        if let Some(j) = q.jid {
            params.push(("jid", j));
        }
        if let Some(cl) = q.collection_limit {
            params.push(("collection_limit", cl.to_string()));
        }
        if let Some(il) = q.item_limit {
            params.push(("item_limit", il.to_string()));
        }
        if let Some(a) = q.after {
            params.push(("after", a));
        }
        if let Some(w) = q.image_width {
            params.push(("image_width", w.to_string()));
        }
        if let Some(h) = q.image_height {
            params.push(("image_height", h.to_string()));
        }
        let pairs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let url = self
            .transport
            .build_url_segments(&["business", "collections"], &pairs)?;
        self.transport.get_json_url(url).await
    }

    pub async fn get_business_order(
        &self,
        order_id: &str,
        token: &str,
        jid: Option<&str>,
    ) -> Result<BusinessOrderResponse, AwapiError> {
        require_non_empty("order_id", order_id)?;
        require_non_empty("token", token)?;
        let mut params = vec![("token", token)];
        if let Some(j) = jid {
            params.push(("jid", j));
        }
        let url = self
            .transport
            .build_url_segments(&["business", "orders", order_id], &params)?;
        self.transport.get_json_url(url).await
    }

    pub async fn update_business_profile(
        &self,
        req: UpdateBusinessProfileRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.transport.patch_json("/business/profile", &req).await
    }

    pub async fn set_business_cover_photo(
        &self,
        req: SetBusinessCoverPhotoRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.transport
            .put_json("/business/profile/cover", &req)
            .await
    }

    pub async fn remove_business_cover_photo(&self, id: &str) -> Result<OkResponse, AwapiError> {
        require_non_empty("id", id)?;
        let url = self
            .transport
            .build_url_segments(&["business", "profile", "cover", id], &[])?;
        self.transport.delete_json_url(url).await
    }

    pub async fn set_quick_reply(
        &self,
        req: SetQuickReplyRequest,
    ) -> Result<OkResponse, AwapiError> {
        self.transport
            .put_json("/business/quick-replies", &req)
            .await
    }

    pub async fn delete_quick_reply(&self, id: &str) -> Result<OkResponse, AwapiError> {
        require_non_empty("id", id)?;
        let url = self
            .transport
            .build_url_segments(&["business", "quick-replies", id], &[])?;
        self.transport.delete_json_url(url).await
    }

    pub async fn send_product(
        &self,
        req: SendProductMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("product_id", &req.product_id)?;
        self.transport
            .post_json("/business/send/product", &req)
            .await
    }

    pub async fn send_catalog(
        &self,
        req: SendCatalogMessageRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        self.transport
            .post_json("/business/send/catalog", &req)
            .await
    }

    // ---- Communities ----

    pub async fn list_communities(&self) -> Result<Vec<CommunityOverviewDto>, AwapiError> {
        self.transport.get_json("/community/list").await
    }

    pub async fn create_community(
        &self,
        req: CreateCommunityRequest,
    ) -> Result<CommunityOverviewDto, AwapiError> {
        require_non_empty("name", &req.name)?;
        self.transport.post_json("/community/create", &req).await
    }

    pub async fn deactivate_community(
        &self,
        community_jid: impl Into<String>,
    ) -> Result<OkResponse, AwapiError> {
        let community_jid = community_jid.into();
        require_non_empty("community_jid", &community_jid)?;
        self.transport
            .post_json(
                "/community/deactivate",
                &CommunityJidRequest { community_jid },
            )
            .await
    }

    pub async fn get_community_subgroups(
        &self,
        community_jid: &str,
        include_counts: bool,
    ) -> Result<Vec<CommunitySubgroupDto>, AwapiError> {
        require_non_empty("community_jid", community_jid)?;
        let ic = include_counts.to_string();
        let url = self.transport.build_url_segments(
            &["community", "subgroups"],
            &[("community_jid", community_jid), ("include_counts", &ic)],
        )?;
        self.transport.get_json_url(url).await
    }

    pub async fn create_community_subgroup(
        &self,
        req: CreateCommunitySubgroupRequest,
    ) -> Result<CommunityOverviewDto, AwapiError> {
        require_non_empty("community_jid", &req.community_jid)?;
        require_non_empty("name", &req.name)?;
        self.transport
            .post_json("/community/subgroups/create", &req)
            .await
    }

    pub async fn link_community_subgroups(
        &self,
        req: LinkCommunitySubgroupsRequest,
    ) -> Result<LinkSubgroupsResponse, AwapiError> {
        require_non_empty("community_jid", &req.community_jid)?;
        self.transport
            .post_json("/community/subgroups/link", &req)
            .await
    }

    pub async fn unlink_community_subgroups(
        &self,
        req: UnlinkCommunitySubgroupsRequest,
    ) -> Result<UnlinkSubgroupsResponse, AwapiError> {
        require_non_empty("community_jid", &req.community_jid)?;
        self.transport
            .post_json("/community/subgroups/unlink", &req)
            .await
    }

    pub async fn join_community_subgroup(
        &self,
        community_jid: impl Into<String>,
        subgroup_jid: impl Into<String>,
    ) -> Result<CommunityOverviewDto, AwapiError> {
        let community_jid = community_jid.into();
        let subgroup_jid = subgroup_jid.into();
        require_non_empty("community_jid", &community_jid)?;
        require_non_empty("subgroup_jid", &subgroup_jid)?;
        self.transport
            .post_json(
                "/community/subgroups/join",
                &JoinCommunitySubgroupRequest {
                    community_jid,
                    subgroup_jid,
                },
            )
            .await
    }

    pub async fn remove_community_participants(
        &self,
        req: CommunityRemoveParticipantsRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("community_jid", &req.community_jid)?;
        require_non_empty_slice("participants", &req.participants)?;
        self.transport
            .post_json("/community/participants/remove", &req)
            .await
    }

    pub async fn send_community_comment(
        &self,
        req: SendCommunityCommentRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("chat", &req.chat)?;
        require_non_empty("parent_message_id", &req.parent_message_id)?;
        require_non_empty("text", &req.text)?;
        self.transport
            .post_json("/community/comments/send", &req)
            .await
    }

    /// Shortcut to reply with a text comment to a community announcement post.
    pub async fn reply_comment(
        &self,
        chat: impl Into<String>,
        parent_message_id: impl Into<String>,
        parent_participant: impl Into<String>,
        text: impl Into<String>,
    ) -> Result<MessageSentResponse, AwapiError> {
        self.send_community_comment(SendCommunityCommentRequest {
            chat: chat.into(),
            parent_message_id: parent_message_id.into(),
            parent_participant: parent_participant.into(),
            text: text.into(),
        })
        .await
    }

    // ---- Extended Channels ----

    pub async fn get_channel_invite_info(
        &self,
        invite_code: &str,
    ) -> Result<ChannelMetadataDto, AwapiError> {
        require_non_empty("invite_code", invite_code)?;
        let url = self
            .transport
            .build_url_segments(&["channel", "invite-info"], &[("invite_code", invite_code)])?;
        self.transport.get_json_url(url).await
    }

    pub async fn update_channel(
        &self,
        req: UpdateChannelRequest,
    ) -> Result<ChannelMetadataDto, AwapiError> {
        require_non_empty("jid", &req.jid)?;
        self.transport.patch_json("/channel/update", &req).await
    }

    pub async fn set_channel_picture(
        &self,
        req: SetChannelPictureRequest,
    ) -> Result<ChannelMetadataDto, AwapiError> {
        require_non_empty("jid", &req.jid)?;
        require_non_empty("jpeg_base64", &req.jpeg_base64)?;
        self.transport.put_json("/channel/picture", &req).await
    }

    pub async fn remove_channel_picture(
        &self,
        jid: impl Into<String>,
    ) -> Result<ChannelMetadataDto, AwapiError> {
        let jid = jid.into();
        require_non_empty("jid", &jid)?;
        self.transport
            .delete_json_body("/channel/picture", &ChannelJidBodyRequest { jid })
            .await
    }

    pub async fn get_channel_followers(
        &self,
        jid: &str,
        count: u32,
    ) -> Result<Vec<ChannelFollowerDto>, AwapiError> {
        require_non_empty("jid", jid)?;
        let cnt = count.to_string();
        let url = self
            .transport
            .build_url_segments(&["channel", "followers"], &[("jid", jid), ("count", &cnt)])?;
        self.transport.get_json_url(url).await
    }

    // ---- v0.4.1: Events, Polls, Chat Actions, Contacts, Bots, Call Links ----

    pub async fn respond_event(
        &self,
        req: crate::types::RespondEventRequest,
    ) -> Result<MessageSentResponse, AwapiError> {
        require_non_empty("to", &req.to)?;
        require_non_empty("event_message_id", &req.event_message_id)?;
        require_non_empty("event_creator_jid", &req.event_creator_jid)?;
        require_non_empty("message_secret", &req.message_secret)?;
        self.transport.post_json("/chat/event/respond", &req).await
    }

    pub async fn decrypt_event_response(
        &self,
        req: crate::types::DecryptEventResponseRequest,
    ) -> Result<crate::types::DecryptedEventResponse, AwapiError> {
        require_non_empty("event_message_id", &req.event_message_id)?;
        require_non_empty("message_secret", &req.message_secret)?;
        self.transport
            .post_json("/chat/event/decrypt-response", &req)
            .await
    }

    pub async fn decrypt_poll_vote(
        &self,
        req: crate::types::DecryptPollVoteRequest,
    ) -> Result<crate::types::DecryptedPollVoteResponse, AwapiError> {
        require_non_empty("poll_message_id", &req.poll_message_id)?;
        require_non_empty("message_secret", &req.message_secret)?;
        self.transport
            .post_json("/chat/poll/decrypt-vote", &req)
            .await
    }

    pub async fn lock_chat(&self, chat_jid: impl Into<String>, locked: bool) -> Result<OkResponse, AwapiError> {
        let chat_jid = chat_jid.into();
        require_non_empty("chat_jid", &chat_jid)?;
        self.transport
            .post_json("/chat/lock", &crate::types::LockChatRequest { chat_jid, locked })
            .await
    }

    pub async fn delete_message_for_me(
        &self,
        req: crate::types::DeleteMessageForMeRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("chat_jid", &req.chat_jid)?;
        require_non_empty("message_id", &req.message_id)?;
        self.transport.post_json("/chat/delete-for-me", &req).await
    }

    pub async fn set_link_previews_disabled(&self, disabled: bool) -> Result<OkResponse, AwapiError> {
        self.transport
            .put_json(
                "/session/settings/link-previews",
                &crate::types::LinkPreviewsSettingRequest { disabled },
            )
            .await
    }

    pub async fn resync_app_state(&self) -> Result<OkResponse, AwapiError> {
        self.transport
            .post_empty("/session/app-state/resync")
            .await
    }

    pub async fn save_contact(
        &self,
        req: crate::types::SaveContactRequest,
    ) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", &req.jid)?;
        self.transport.post_json("/user/contact", &req).await
    }

    pub async fn remove_contact(&self, jid: &str) -> Result<OkResponse, AwapiError> {
        require_non_empty("jid", jid)?;
        let url = self
            .transport
            .build_url_segments(&["user", "contact", jid], &[])?;
        self.transport.delete_json_url(url).await
    }

    pub async fn set_user_status_mute(
        &self,
        jid: impl Into<String>,
        muted: bool,
    ) -> Result<OkResponse, AwapiError> {
        let jid = jid.into();
        require_non_empty("jid", &jid)?;
        self.transport
            .post_json(
                "/user/status-mute",
                &crate::types::UserStatusMuteRequest { jid, muted },
            )
            .await
    }

    pub async fn find_by_username(
        &self,
        username: &str,
        username_key: Option<&str>,
    ) -> Result<crate::types::UsernameLookupResponse, AwapiError> {
        require_non_empty("username", username)?;
        let mut query = Vec::new();
        if let Some(key) = username_key {
            query.push(("username_key", key));
        }
        let url = self
            .transport
            .build_url_segments(&["user", "by-username", username], &query)?;
        self.transport.get_json_url(url).await
    }

    pub async fn list_bots(&self) -> Result<crate::types::BotDirectoryResponse, AwapiError> {
        self.transport.get_json("/user/bots").await
    }

    pub async fn get_own_username(&self) -> Result<crate::types::OwnUsernameResponse, AwapiError> {
        self.transport.get_json("/user/profile/username").await
    }

    pub async fn create_call_link(
        &self,
        media: crate::types::CallLinkMediaKind,
    ) -> Result<crate::types::CallLinkResponse, AwapiError> {
        self.transport
            .post_json("/call/link", &crate::types::CreateCallLinkRequest { media })
            .await
    }

    pub async fn preview_call_link(
        &self,
        token_or_url: &str,
        media: crate::types::CallLinkMediaKind,
    ) -> Result<crate::types::CallLinkPreviewResponse, AwapiError> {
        require_non_empty("token_or_url", token_or_url)?;
        let media_str = match media {
            crate::types::CallLinkMediaKind::Audio => "audio",
            crate::types::CallLinkMediaKind::Video => "video",
        };
        let url = self.transport.build_url_segments(
            &["call", "link", "preview"],
            &[("token_or_url", token_or_url), ("media", media_str)],
        )?;
        self.transport.get_json_url(url).await
    }

    pub async fn subscribe_channel_live_updates(
        &self,
        jid: impl Into<String>,
    ) -> Result<crate::types::ChannelLiveUpdatesResponse, AwapiError> {
        let jid = jid.into();
        require_non_empty("jid", &jid)?;
        self.transport
            .post_json("/channel/live-updates", &ChannelJidBodyRequest { jid })
            .await
    }
}
