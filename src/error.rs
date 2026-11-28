#[derive(Debug, thiserror::Error)]
pub enum AwapiError {
    #[error("authentication failed (401): {message}")]
    Unauthorized { message: String },

    #[error("forbidden / insufficient scope or JID access (403): {message}")]
    Forbidden { message: String },

    #[error("rate limit exceeded (429), retry after {retry_after_secs:?}s")]
    RateLimited { retry_after_secs: Option<u64> },

    #[error("api error ({status}): {code} - {message}")]
    Api {
        status: u16,
        code: String,
        message: String,
    },

    #[error("http transport error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("websocket error: {0}")]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),

    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
}

impl AwapiError {
    /// Returns true if the error is permanent (bad credentials/permissions) and should stop WS reconnects.
    pub fn is_fatal_auth(&self) -> bool {
        matches!(self, Self::Unauthorized { .. } | Self::Forbidden { .. })
    }
}
