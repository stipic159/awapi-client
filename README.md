# awapi-client

Async Rust SDK for [`awapi-server`](../awapi-server) (**v0.4.1**), a multi-session WhatsApp API gateway.

`awapi-client` is lightweight and self-contained (built on `tokio`, `reqwest`, `tokio-tungstenite`, and `serde`) with no dependency on `whatsapp-rust`, `axum`, or SQLite.

## Features

- **Full `awapi-server` v0.4.1 API coverage:**
  - **Admin (`AwapiAdminClient`):** health check, server/session overview (`/admin/overview`), session CRUD + `PATCH`, session lifecycle (`connect`, `disconnect`, `logout`, `qr`, `pair`), scoped token issuance/listing/revocation, and admin proxy pool management (`/admin/proxy-pool`).
  - **Session (`AwapiClient`):** status, connect, disconnect (`204 No Content`), logout, QR & phone pairing codes (`/session/pair`), token introspection (`/session/tokens/me`), webhook config, per-session proxy, and S3 media export config.
  - **Chat:** text (with replies & mentions), reactions, edit, revoke/delete, mark read, chat presence, polls & votes, locations, and contacts.
  - **Media:** upload via `Bytes` (`multipart/form-data`), `Base64`, or `Url`; download decrypted bytes (`download_media`) or bytes + `Content-Type` + `X-Awapi-S3-Url` metadata (`download_media_with_meta`).
  - **Groups:** create, list, inspect metadata, get/reset invite links, manage participants, and update settings.
  - **Users & Calls:** check WhatsApp registration, fetch profile info & avatars, block/unblock/blocklist, and reject incoming calls (`reject_call` or `call.reject(&client)`).
- **Resilient WebSocket `EventStream`:**
  - Exponential backoff reconnect with jitter (`1s` to `30s` by default).
  - Ping/Pong watchdog to detect half-open connections.
  - Stops reconnecting automatically on fatal `401 Unauthorized` / `403 Forbidden` errors (`AwapiError::is_fatal_auth()`).
  - Forward-compatible `AwapiEvent` enum with `#[serde(other)] Unknown` and `Lagged { skipped }`.

## Requirements

- Rust **1.95+** (Edition **2024**).

## Installation

Add `awapi-client` to your `Cargo.toml`:

```toml
[dependencies]
awapi-client = { path = "../awapi-client" }
tokio = { version = "1", features = ["full"] }
```

## Quick Start (Bot Client)

See also [`examples/echo_bot.rs`](./examples/echo_bot.rs).

```rust,no_run
use awapi_client::{AwapiClient, AwapiEvent};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = AwapiClient::new("http://localhost:8080", "aw_tok_...")?;
    let mut events = client.subscribe();

    while let Some(event) = events.next().await {
        match event? {
            AwapiEvent::Message(msg) if !msg.from_me => {
                if msg.text() == Some("!ping") {
                    msg.react(&client, "🏓").await?;
                    msg.reply(&client, "pong!").await?;
                    msg.mark_read(&client).await?;
                }
                if msg.media.is_some() {
                    let media = client
                        .download_media_with_meta(&msg.media.as_ref().unwrap().media_handle)
                        .await?;
                    println!(
                        "Downloaded {} bytes ({}, s3={:?})",
                        media.bytes.len(),
                        media.mimetype,
                        media.s3_url
                    );
                }
            }
            AwapiEvent::Call(call) if call.action == "offer" => {
                call.reject(&client).await?;
            }
            AwapiEvent::Lagged { skipped } => {
                eprintln!("Skipped {skipped} events due to slow consumer");
            }
            _ => {}
        }
    }

    Ok(())
}
```

## Admin & Scoped Tokens

```rust,no_run
use awapi_client::{
    AwapiAdminClient, CreateSessionRequest, CreateTokenRequest, Scope, UpdateSessionRequest,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let admin = AwapiAdminClient::new("http://localhost:8080", "my-admin-secret")?;

    let created = admin
        .create_session(CreateSessionRequest {
            name: "Support Bot".into(),
            ..Default::default()
        })
        .await?;

    admin
        .update_session(
            &created.session.id,
            UpdateSessionRequest {
                name: Some("Support Bot EU".into()),
                ..Default::default()
            },
        )
        .await?;

    let scoped = admin
        .create_session_token(
            &created.session.id,
            CreateTokenRequest {
                name: "read-and-reply".into(),
                scopes: vec![Scope::SessionRead, Scope::MessagesRead, Scope::MessagesSend],
                allowed_jids: None,
                denied_jids: None,
                rate_limit_per_min: Some(60),
                expires_at: None,
            },
        )
        .await?;

    println!("Scoped token: {}", scoped.token);
    Ok(())
}
```

## Configuration (`ClientConfig`)

| Field | Default | Description |
| --- | --- | --- |
| `request_timeout` | `15s` | HTTP timeout for JSON API calls |
| `media_timeout` | `120s` | HTTP timeout for `/media/send` and `/media/download` |
| `ws_initial_backoff` | `1s` | Initial WebSocket reconnect delay |
| `ws_max_backoff` | `30s` | Maximum WebSocket reconnect delay |
| `ws_ping_idle` | `25s` | Idle interval before sending a WS `Ping` |
| `ws_pong_timeout` | `10s` | Timeout waiting for WS `Pong` before reconnecting |

## API Overview

- **Admin (`AwapiAdminClient`):**
  - `health`, `create_session`, `list_sessions`, `update_session`, `delete_session`
  - `create_session_token`, `list_session_tokens`, `revoke_session_token`
  - `add_proxy`, `list_proxies`, `delete_proxy`
- **Session (`AwapiClient`):**
  - `health`, `subscribe`, `status`, `connect`, `disconnect`, `logout`, `qr`, `pair`, `who_am_i`
  - `get_webhook`, `update_webhook`, `update_proxy`, `get_s3_config`, `update_s3_config`
- **Chat & Media (`AwapiClient`):**
  - `send_text`, `react`, `edit_message`, `delete_message`, `mark_read`, `set_presence`, `send_poll`, `poll_vote`, `send_location`, `send_contact`
  - `send_media`, `download_media`, `download_media_with_meta`
- **Groups, Users & Calls (`AwapiClient`):**
  - `create_group`, `list_groups`, `get_group`, `invite_link`, `update_group_participants`, `update_group_settings`
  - `check_users`, `user_info`, `get_avatar`, `block_user`, `unblock_user`, `blocklist`
  - `reject_call`

## Development & Tests

```powershell
cargo test
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
```
