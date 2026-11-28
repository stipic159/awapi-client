use bytes::Bytes;
use reqwest::StatusCode;
use reqwest::multipart::{Form, Part};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::config::ClientConfig;
use crate::error::AwapiError;
use crate::types::requests::SendMediaJsonRequest;
use crate::types::{
    AvatarResponse, BlockUserRequest, BlocklistResponse, CheckUserResult, CheckUsersRequest,
    CreateGroupRequest, DeleteMessageRequest, DownloadedMedia, EditMessageRequest,
    GroupInfoResponse, GroupInviteLinkResponse, GroupOverviewDto, GroupParticipantsRequest,
    GroupSettingsRequest, HealthResponse, MarkReadRequest, MediaUpload, MessageSentResponse,
    OkResponse, PairCodeRequest, PairCodeResponse, PollVoteRequest, PresenceRequest, QrResponse,
    RejectCallRequest, S3ConfigResponse, SendContactRequest, SendLocationRequest, SendMediaMeta,
    SendPollRequest, SendReactionRequest, SendTextRequest, SessionRuntimeStatus,
    SessionTokenRecord, UpdateProxyRequest, UpdateS3ConfigRequest, UpdateWebhookRequest,
    UserInfoItem, UserInfoRequest, WebhookConfigResponse,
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

    // ---- Health ----

    pub async fn health(&self) -> Result<HealthResponse, AwapiError> {
        let url = format!("{}/health", self.base_url);
        let resp = self.http.get(&url).send().await?;
        parse_response(resp).await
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

    // ---- Users & Calls ----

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
        self.get_json(&format!("/user/{jid}/avatar?preview={preview}"))
            .await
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

    pub async fn reject_call(&self, req: RejectCallRequest) -> Result<OkResponse, AwapiError> {
        self.post_json("/call/reject", &req).await
    }

    // ---- Internal HTTP helpers ----

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self.http.get(&url).bearer_auth(&self.token).send().await?;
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
