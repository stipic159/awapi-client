use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub request_timeout: Duration,
    pub media_timeout: Duration,
    pub http_max_retries: u32,
    pub http_retry_base_delay: Duration,
    pub http_retry_max_delay: Duration,
    pub ws_initial_backoff: Duration,
    pub ws_max_backoff: Duration,
    pub ws_ping_idle: Duration,
    pub ws_pong_timeout: Duration,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            request_timeout: Duration::from_secs(15),
            media_timeout: Duration::from_secs(120),
            http_max_retries: 0,
            http_retry_base_delay: Duration::from_millis(200),
            http_retry_max_delay: Duration::from_secs(10),
            ws_initial_backoff: Duration::from_secs(1),
            ws_max_backoff: Duration::from_secs(30),
            ws_ping_idle: Duration::from_secs(25),
            ws_pong_timeout: Duration::from_secs(10),
        }
    }
}

impl ClientConfig {
    /// Enables automatic HTTP retries for 429 (rate limit) and transient 5xx/transport errors.
    pub fn with_retries(mut self, max_retries: u32) -> Self {
        self.http_max_retries = max_retries;
        self
    }
}
