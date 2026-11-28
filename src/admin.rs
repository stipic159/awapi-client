use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::client::{parse_empty_response, parse_response};
use crate::config::ClientConfig;
use crate::error::AwapiError;
use crate::types::{
    AddProxyRequest, CreateSessionRequest, CreateSessionResponse, CreateTokenRequest,
    CreateTokenResponse, HealthResponse, ProxyRecord, SessionRecord, SessionTokenRecord,
    UpdateSessionRequest,
};

#[derive(Clone)]
pub struct AwapiAdminClient {
    base_url: String,
    admin_token: String,
    http: reqwest::Client,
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
        if base_url.is_empty() {
            return Err(AwapiError::InvalidConfig("base_url cannot be empty".into()));
        }
        let admin_token = admin_token.into();
        if admin_token.trim().is_empty() {
            return Err(AwapiError::InvalidConfig(
                "admin_token cannot be empty".into(),
            ));
        }

        let http = reqwest::Client::builder()
            .timeout(config.request_timeout)
            .build()?;

        Ok(Self {
            base_url,
            admin_token,
            http,
        })
    }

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

    pub async fn create_session(
        &self,
        req: CreateSessionRequest,
    ) -> Result<CreateSessionResponse, AwapiError> {
        self.post_json("/admin/sessions", &req).await
    }

    pub async fn list_sessions(&self) -> Result<Vec<SessionRecord>, AwapiError> {
        self.get_json("/admin/sessions").await
    }

    pub async fn update_session(
        &self,
        session_id: &str,
        req: UpdateSessionRequest,
    ) -> Result<SessionRecord, AwapiError> {
        self.patch_json(&format!("/admin/sessions/{session_id}"), &req)
            .await
    }

    pub async fn delete_session(&self, session_id: &str) -> Result<(), AwapiError> {
        self.delete_empty(&format!("/admin/sessions/{session_id}"))
            .await
    }

    pub async fn create_session_token(
        &self,
        session_id: &str,
        req: CreateTokenRequest,
    ) -> Result<CreateTokenResponse, AwapiError> {
        self.post_json(&format!("/admin/sessions/{session_id}/tokens"), &req)
            .await
    }

    pub async fn list_session_tokens(
        &self,
        session_id: &str,
    ) -> Result<Vec<SessionTokenRecord>, AwapiError> {
        self.get_json(&format!("/admin/sessions/{session_id}/tokens"))
            .await
    }

    pub async fn revoke_session_token(
        &self,
        session_id: &str,
        token_id: &str,
    ) -> Result<(), AwapiError> {
        self.delete_empty(&format!("/admin/sessions/{session_id}/tokens/{token_id}"))
            .await
    }

    pub async fn add_proxy(&self, req: AddProxyRequest) -> Result<ProxyRecord, AwapiError> {
        self.post_json("/admin/proxy-pool", &req).await
    }

    pub async fn list_proxies(&self) -> Result<Vec<ProxyRecord>, AwapiError> {
        self.get_json("/admin/proxy-pool").await
    }

    pub async fn delete_proxy(&self, proxy_id: &str) -> Result<(), AwapiError> {
        self.delete_empty(&format!("/admin/proxy-pool/{proxy_id}"))
            .await
    }

    pub async fn release_session_proxy(
        &self,
        session_id: &str,
    ) -> Result<SessionRecord, AwapiError> {
        self.post_json(
            &format!("/admin/sessions/{session_id}/proxy-pool/release"),
            &serde_json::json!({}),
        )
        .await
    }

    // ---- Internal HTTP helpers ----

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .get(&url)
            .bearer_auth(&self.admin_token)
            .send()
            .await?;
        parse_response(resp).await
    }

    async fn post_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.admin_token)
            .json(body)
            .send()
            .await?;
        parse_response(resp).await
    }

    async fn patch_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .patch(&url)
            .bearer_auth(&self.admin_token)
            .json(body)
            .send()
            .await?;
        parse_response(resp).await
    }

    async fn delete_empty(&self, path: &str) -> Result<(), AwapiError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .delete(&url)
            .bearer_auth(&self.admin_token)
            .send()
            .await?;
        parse_empty_response(resp).await
    }
}
