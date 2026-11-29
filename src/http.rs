use std::time::Duration;

use reqwest::{Method, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::config::ClientConfig;
use crate::error::AwapiError;

#[derive(Debug, Deserialize)]
struct ErrorBody {
    error: String,
    code: String,
}

#[derive(Clone)]
pub(crate) struct HttpTransport {
    pub(crate) base_url: String,
    pub(crate) token: String,
    pub(crate) config: ClientConfig,
    pub(crate) http: reqwest::Client,
}

impl HttpTransport {
    pub(crate) fn new(
        base_url: String,
        token: String,
        config: ClientConfig,
    ) -> Result<Self, AwapiError> {
        let http = reqwest::Client::builder()
            .timeout(config.request_timeout)
            .build()?;
        Ok(Self {
            base_url,
            token,
            config,
            http,
        })
    }

    pub(crate) fn build_url(&self, path: &str) -> Result<Url, AwapiError> {
        let raw = format!("{}{}", self.base_url, path);
        Url::parse(&raw).map_err(|e| AwapiError::InvalidConfig(format!("invalid url '{raw}': {e}")))
    }

    pub(crate) fn build_url_segments(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
    ) -> Result<Url, AwapiError> {
        let mut url = Url::parse(&self.base_url)
            .map_err(|e| AwapiError::InvalidConfig(format!("invalid base_url: {e}")))?;
        {
            let mut path_segs = url
                .path_segments_mut()
                .map_err(|_| AwapiError::InvalidConfig("base_url cannot be a base".into()))?;
            path_segs.pop_if_empty();
            for seg in segments {
                path_segs.push(seg);
            }
        }
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (k, v) in query {
                pairs.append_pair(k, v);
            }
        }
        Ok(url)
    }

    pub(crate) async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, AwapiError> {
        let url = self.build_url(path)?;
        self.send_json::<(), T>(Method::GET, url, None, true).await
    }

    pub(crate) async fn get_json_url<T: DeserializeOwned>(&self, url: Url) -> Result<T, AwapiError> {
        self.send_json::<(), T>(Method::GET, url, None, true).await
    }

    pub(crate) async fn delete_json<T: DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<T, AwapiError> {
        let url = self.build_url(path)?;
        self.send_json::<(), T>(Method::DELETE, url, None, true)
            .await
    }

    pub(crate) async fn delete_json_url<T: DeserializeOwned>(
        &self,
        url: Url,
    ) -> Result<T, AwapiError> {
        self.send_json::<(), T>(Method::DELETE, url, None, true)
            .await
    }

    pub(crate) async fn delete_empty_url(&self, url: Url) -> Result<(), AwapiError> {
        self.send_empty::<()>(Method::DELETE, url, None, true).await
    }

    pub(crate) async fn post_empty<T: DeserializeOwned>(&self, path: &str) -> Result<T, AwapiError> {
        let url = self.build_url(path)?;
        self.send_json::<(), T>(Method::POST, url, None, true)
            .await
    }

    pub(crate) async fn post_empty_url<T: DeserializeOwned>(
        &self,
        url: Url,
    ) -> Result<T, AwapiError> {
        self.send_json::<(), T>(Method::POST, url, None, true)
            .await
    }

    pub(crate) async fn post_empty_no_body(&self, path: &str) -> Result<(), AwapiError> {
        let url = self.build_url(path)?;
        self.send_empty::<()>(Method::POST, url, None, true).await
    }

    pub(crate) async fn post_empty_no_body_url(&self, url: Url) -> Result<(), AwapiError> {
        self.send_empty::<()>(Method::POST, url, None, true).await
    }

    pub(crate) async fn post_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, AwapiError> {
        let url = self.build_url(path)?;
        self.send_json(Method::POST, url, Some(body), true).await
    }

    pub(crate) async fn post_json_url<B: Serialize, T: DeserializeOwned>(
        &self,
        url: Url,
        body: &B,
    ) -> Result<T, AwapiError> {
        self.send_json(Method::POST, url, Some(body), true).await
    }

    pub(crate) async fn put_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, AwapiError> {
        let url = self.build_url(path)?;
        self.send_json(Method::PUT, url, Some(body), true).await
    }

    pub(crate) async fn patch_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, AwapiError> {
        let url = self.build_url(path)?;
        self.send_json(Method::PATCH, url, Some(body), true).await
    }

    pub(crate) async fn patch_json_url<B: Serialize, T: DeserializeOwned>(
        &self,
        url: Url,
        body: &B,
    ) -> Result<T, AwapiError> {
        self.send_json(Method::PATCH, url, Some(body), true).await
    }

    pub(crate) async fn delete_json_body<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, AwapiError> {
        let url = self.build_url(path)?;
        self.send_json(Method::DELETE, url, Some(body), true).await
    }

    pub(crate) async fn get_public_json<T: DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<T, AwapiError> {
        let url = self.build_url(path)?;
        self.send_json::<(), T>(Method::GET, url, None, false).await
    }

    pub(crate) async fn get_public_text(&self, path: &str) -> Result<String, AwapiError> {
        let url = self.build_url(path)?;
        let resp = self.send_raw::<()>(Method::GET, url, None, false).await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp.text().await?);
        }
        Err(map_error_status(status, resp).await)
    }

    async fn send_json<B: Serialize, T: DeserializeOwned>(
        &self,
        method: Method,
        url: Url,
        body: Option<&B>,
        auth: bool,
    ) -> Result<T, AwapiError> {
        let resp = self.send_raw(method, url, body, auth).await?;
        parse_response(resp).await
    }

    async fn send_empty<B: Serialize>(
        &self,
        method: Method,
        url: Url,
        body: Option<&B>,
        auth: bool,
    ) -> Result<(), AwapiError> {
        let resp = self.send_raw(method, url, body, auth).await?;
        parse_empty_response(resp).await
    }

    async fn send_raw<B: Serialize>(
        &self,
        method: Method,
        url: Url,
        body: Option<&B>,
        auth: bool,
    ) -> Result<reqwest::Response, AwapiError> {
        let max_retries = self.config.http_max_retries;
        let idempotent = matches!(method, Method::GET | Method::PUT | Method::DELETE);
        let mut attempt = 0u32;

        loop {
            let mut req = self.http.request(method.clone(), url.clone());
            if auth {
                req = req.bearer_auth(&self.token);
            }
            if let Some(b) = body {
                req = req.json(b);
            }

            match req.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    if attempt < max_retries && should_retry_status(status, idempotent) {
                        let delay = retry_delay(&self.config, attempt, Some(&resp));
                        attempt += 1;
                        warn!(
                            method = %method,
                            url = %url,
                            status = %status,
                            attempt,
                            delay_ms = delay.as_millis() as u64,
                            "retrying HTTP request"
                        );
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    return Ok(resp);
                }
                Err(err) => {
                    if attempt < max_retries && idempotent && is_transient_transport_err(&err) {
                        let delay = retry_delay(&self.config, attempt, None);
                        attempt += 1;
                        warn!(
                            method = %method,
                            url = %url,
                            error = %err,
                            attempt,
                            delay_ms = delay.as_millis() as u64,
                            "retrying HTTP request after transport error"
                        );
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    return Err(AwapiError::Http(err));
                }
            }
        }
    }
}

fn should_retry_status(status: StatusCode, idempotent: bool) -> bool {
    if status == StatusCode::TOO_MANY_REQUESTS {
        return true;
    }
    idempotent
        && matches!(
            status,
            StatusCode::BAD_GATEWAY | StatusCode::SERVICE_UNAVAILABLE | StatusCode::GATEWAY_TIMEOUT
        )
}

fn is_transient_transport_err(err: &reqwest::Error) -> bool {
    err.is_timeout() || err.is_connect()
}

fn retry_delay(
    config: &ClientConfig,
    attempt: u32,
    resp: Option<&reqwest::Response>,
) -> Duration {
    if let Some(r) = resp
        && r.status() == StatusCode::TOO_MANY_REQUESTS
        && let Some(secs) = r
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
    {
        return Duration::from_secs(secs).min(config.http_retry_max_delay);
    }

    let exp = 1u32.checked_shl(attempt.min(10)).unwrap_or(u32::MAX);
    let base = config.http_retry_base_delay.saturating_mul(exp);
    let jitter_ms = rand::random_range(0..=100);
    (base + Duration::from_millis(jitter_ms)).min(config.http_retry_max_delay)
}

pub(crate) fn require_non_empty(field: &str, value: &str) -> Result<(), AwapiError> {
    if value.trim().is_empty() {
        return Err(AwapiError::InvalidConfig(format!(
            "{field} cannot be empty"
        )));
    }
    Ok(())
}

pub(crate) fn require_non_empty_slice<T>(field: &str, values: &[T]) -> Result<(), AwapiError> {
    if values.is_empty() {
        return Err(AwapiError::InvalidConfig(format!(
            "{field} cannot be empty"
        )));
    }
    Ok(())
}

pub(crate) async fn parse_response<T: DeserializeOwned>(
    resp: reqwest::Response,
) -> Result<T, AwapiError> {
    let status = resp.status();
    if status.is_success() {
        let bytes = resp.bytes().await?;
        return Ok(serde_json::from_slice(&bytes)?);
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
