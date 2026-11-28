use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::StatusCode;
use tracing::{debug, warn};

use crate::config::ClientConfig;
use crate::error::AwapiError;
use crate::types::AwapiEvent;

/// Resilient WebSocket event stream with exponential backoff reconnect and Ping/Pong watchdog.
pub struct EventStream {
    rx: mpsc::Receiver<Result<AwapiEvent, AwapiError>>,
}

impl EventStream {
    pub(crate) fn connect(base_url: String, token: String, config: ClientConfig) -> Self {
        let (tx, rx) = mpsc::channel(256);

        tokio::spawn(async move {
            run_ws_loop(base_url, token, config, tx).await;
        });

        Self { rx }
    }

    /// Returns the next event from the stream, or `None` when closed permanently.
    pub async fn next(&mut self) -> Option<Result<AwapiEvent, AwapiError>> {
        self.rx.recv().await
    }
}

async fn run_ws_loop(
    base_url: String,
    token: String,
    config: ClientConfig,
    tx: mpsc::Sender<Result<AwapiEvent, AwapiError>>,
) {
    let ws_url = to_ws_url(&base_url);
    let mut backoff = config.ws_initial_backoff;

    loop {
        let Ok(mut req) = ws_url.as_str().into_client_request() else {
            let _ = tx
                .send(Err(AwapiError::InvalidConfig(format!(
                    "invalid websocket url '{ws_url}'"
                ))))
                .await;
            return;
        };
        if let Ok(val) = format!("Bearer {token}").parse() {
            req.headers_mut().insert("Authorization", val);
        }

        match connect_async(req).await {
            Ok((ws_stream, _)) => {
                debug!(url = %ws_url, "awapi-client ws connected");
                backoff = config.ws_initial_backoff;

                let (mut sink, mut stream) = ws_stream.split();
                let mut awaiting_pong = false;

                loop {
                    let idle_timeout = if awaiting_pong {
                        config.ws_pong_timeout
                    } else {
                        config.ws_ping_idle
                    };

                    tokio::select! {
                        _ = tokio::time::sleep(idle_timeout) => {
                            if awaiting_pong {
                                warn!("awapi-client ws pong timeout, reconnecting");
                                break;
                            }
                            if sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                                break;
                            }
                            awaiting_pong = true;
                        }
                        frame = stream.next() => {
                            match frame {
                                Some(Ok(Message::Text(text))) => {
                                    awaiting_pong = false;
                                    match serde_json::from_str::<AwapiEvent>(&text) {
                                        Ok(ev) => {
                                            if tx.send(Ok(ev)).await.is_err() {
                                                return;
                                            }
                                        }
                                        Err(err) => {
                                            warn!(error = %err, "failed to deserialize AwapiEvent");
                                        }
                                    }
                                }
                                Some(Ok(Message::Pong(_))) => {
                                    awaiting_pong = false;
                                }
                                Some(Ok(Message::Ping(payload))) => {
                                    awaiting_pong = false;
                                    if sink.send(Message::Pong(payload)).await.is_err() {
                                        break;
                                    }
                                }
                                Some(Ok(Message::Close(_))) | None => break,
                                Some(Err(err)) => {
                                    warn!(error = %err, "ws read error, reconnecting");
                                    break;
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            Err(tokio_tungstenite::tungstenite::Error::Http(resp)) => {
                let status = resp.status();
                if status == StatusCode::UNAUTHORIZED {
                    let _ = tx
                        .send(Err(AwapiError::Unauthorized {
                            message: "websocket rejected with 401".into(),
                        }))
                        .await;
                    return;
                }
                if status == StatusCode::FORBIDDEN {
                    let _ = tx
                        .send(Err(AwapiError::Forbidden {
                            message: "websocket rejected with 403".into(),
                        }))
                        .await;
                    return;
                }
                warn!(status = %status, "ws handshake failed, will retry");
            }
            Err(err) => {
                warn!(error = %err, "ws connect failed, will retry");
            }
        }

        let jitter_ms = rand::random_range(0..=500);
        tokio::time::sleep(backoff + Duration::from_millis(jitter_ms)).await;
        backoff = (backoff * 2).min(config.ws_max_backoff);
    }
}

fn to_ws_url(base_url: &str) -> String {
    if let Some(rest) = base_url.strip_prefix("https://") {
        format!("wss://{rest}/ws")
    } else if let Some(rest) = base_url.strip_prefix("http://") {
        format!("ws://{rest}/ws")
    } else {
        format!("{base_url}/ws")
    }
}
