use std::fmt;

use crate::config::ClientConfig;
use crate::error::AwapiError;
use crate::http::{HttpTransport, require_non_empty};
use crate::types::{
    AddProxyRequest, CreateSessionRequest, CreateSessionResponse, CreateTokenRequest,
    CreateTokenResponse, HealthResponse, ProxyRecord, SessionRecord, SessionTokenRecord,
    UpdateSessionRequest,
};

#[derive(Clone)]
pub struct AwapiAdminClient {
    transport: HttpTransport,
}

impl fmt::Debug for AwapiAdminClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AwapiAdminClient")
            .field("base_url", &self.transport.base_url)
            .field("admin_token", &"***")
            .finish()
    }
}

impl AwapiAdminClient {
    pub fn new(
        base_url: impl Into<String>,
        admin_token: impl Into<String>,
    ) -> Result<Self, AwapiError> {
        Self::with_config(base_url, admin_token, ClientConfig::default())
    }

    pub fn with_config(
        base_url: impl Into<String>,
        admin_token: impl Into<String>,
        config: ClientConfig,
    ) -> Result<Self, AwapiError> {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        require_non_empty("base_url", &base_url)?;
        let admin_token = admin_token.into();
        require_non_empty("admin_token", &admin_token)?;

        let transport = HttpTransport::new(base_url, admin_token, config)?;
        Ok(Self { transport })
    }

    pub fn base_url(&self) -> &str {
        &self.transport.base_url
    }

    pub async fn health(&self) -> Result<HealthResponse, AwapiError> {
        self.transport.get_public_json("/health").await
    }

    pub async fn readyz(&self) -> Result<HealthResponse, AwapiError> {
        self.transport.get_public_json("/readyz").await
    }

    pub async fn create_session(
        &self,
        req: CreateSessionRequest,
    ) -> Result<CreateSessionResponse, AwapiError> {
        require_non_empty("name", &req.name)?;
        self.transport.post_json("/admin/sessions", &req).await
    }

    pub async fn list_sessions(&self) -> Result<Vec<SessionRecord>, AwapiError> {
        self.transport.get_json("/admin/sessions").await
    }

    pub async fn update_session(
        &self,
        session_id: &str,
        req: UpdateSessionRequest,
    ) -> Result<SessionRecord, AwapiError> {
        require_non_empty("session_id", session_id)?;
        let url = self
            .transport
            .build_url_segments(&["admin", "sessions", session_id], &[])?;
        self.transport.patch_json_url(url, &req).await
    }

    pub async fn delete_session(&self, session_id: &str) -> Result<(), AwapiError> {
        require_non_empty("session_id", session_id)?;
        let url = self
            .transport
            .build_url_segments(&["admin", "sessions", session_id], &[])?;
        self.transport.delete_empty_url(url).await
    }

    pub async fn create_session_token(
        &self,
        session_id: &str,
        req: CreateTokenRequest,
    ) -> Result<CreateTokenResponse, AwapiError> {
        require_non_empty("session_id", session_id)?;
        require_non_empty("name", &req.name)?;
        let url = self
            .transport
            .build_url_segments(&["admin", "sessions", session_id, "tokens"], &[])?;
        self.transport.post_json_url(url, &req).await
    }

    pub async fn list_session_tokens(
        &self,
        session_id: &str,
    ) -> Result<Vec<SessionTokenRecord>, AwapiError> {
        require_non_empty("session_id", session_id)?;
        let url = self
            .transport
            .build_url_segments(&["admin", "sessions", session_id, "tokens"], &[])?;
        self.transport.get_json_url(url).await
    }

    pub async fn revoke_session_token(
        &self,
        session_id: &str,
        token_id: &str,
    ) -> Result<(), AwapiError> {
        require_non_empty("session_id", session_id)?;
        require_non_empty("token_id", token_id)?;
        let url = self.transport.build_url_segments(
            &["admin", "sessions", session_id, "tokens", token_id],
            &[],
        )?;
        self.transport.delete_empty_url(url).await
    }

    pub async fn add_proxy(&self, req: AddProxyRequest) -> Result<ProxyRecord, AwapiError> {
        require_non_empty("url", &req.url)?;
        self.transport.post_json("/admin/proxy-pool", &req).await
    }

    pub async fn list_proxies(&self) -> Result<Vec<ProxyRecord>, AwapiError> {
        self.transport.get_json("/admin/proxy-pool").await
    }

    pub async fn delete_proxy(&self, proxy_id: &str) -> Result<(), AwapiError> {
        require_non_empty("proxy_id", proxy_id)?;
        let url = self
            .transport
            .build_url_segments(&["admin", "proxy-pool", proxy_id], &[])?;
        self.transport.delete_empty_url(url).await
    }

    pub async fn release_session_proxy(
        &self,
        session_id: &str,
    ) -> Result<SessionRecord, AwapiError> {
        require_non_empty("session_id", session_id)?;
        let url = self.transport.build_url_segments(
            &["admin", "sessions", session_id, "proxy-pool", "release"],
            &[],
        )?;
        self.transport
            .post_json_url(url, &serde_json::json!({}))
            .await
    }
}
