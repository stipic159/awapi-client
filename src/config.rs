use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub request_timeout: Duration,
    pub media_timeout: Duration,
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
            ws_initial_backoff: Duration::from_secs(1),
            ws_max_backoff: Duration::from_secs(30),
            ws_ping_idle: Duration::from_secs(25),
            ws_pong_timeout: Duration::from_secs(10),
        }
    }
}
