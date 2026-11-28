# `awapi-client` — Детальная архитектура клиентской библиотеки (Rust SDK)

`awapi-client` — лёгкая, полностью автономная клиентская библиотека на Rust для работы с `awapi-server`. Имеет собственный `Cargo.toml`, не зависит от `whatsapp-rust`, `axum`, `sqlx` или системных C-библиотек — только `tokio`, `reqwest`, `tokio-tungstenite`, `serde`.

---

## 1. Стек и зависимости

- **Async runtime:** `tokio` (`sync`, `time`, `macros`)
- **HTTP & Multipart:** `reqwest` (`json`, `multipart`, `stream`, `rustls-tls`)
- **WebSocket:** `tokio-tungstenite` (`rustls-tls-webpki-roots`) + `futures-util`
- **Сериализация и типы:** `serde`, `serde_json`, `bytes`
- **Ошибки и логирование:** `thiserror`, `tracing` (опционально)

---

## 2. Структура проекта

```text
awapi-client/
├── Cargo.toml
├── README.md
├── tests/
│   └── contract_events.rs      # Golden JSON тесты совместимости с awapi-server DTO
└── src/
    ├── lib.rs                  # Реэкспорт публичного API
    ├── error.rs                # Детализированный AwapiError
    ├── config.rs               # ClientConfig (таймауты, параметры реконнекта WS)
    ├── admin.rs                # AwapiAdminClient (/health, /admin/sessions/*, /admin/proxy-pool*)
    ├── client.rs               # AwapiClient (/health, /session/*, /chat/*, /media/*, /group/*, /user/*, /call/*)
    ├── ws.rs                   # EventStream: state-machine автореконнекта + Ping/Pong watchdog
    └── types/
        ├── mod.rs
        ├── events.rs           # AwapiEvent (с Call и #[serde(other)] Unknown), IncomingMessage + хелперы
        ├── media.rs            # MediaMeta, DownloadedMedia, MediaUpload (Bytes / Base64 / Url)
        ├── requests.rs         # Типизированные запросы (SendTextRequest, UpdateSessionRequest, ...)
        └── models.rs           # SessionRecord (с S3Config), ProxyRecord, Scope, QrResponse, User/Group DTO
```

---

## 3. Обработка ошибок (`error.rs`)

Клиент должен чётко разделять сетевые сбои, ошибки протокола и бизнес-ошибки API:

```rust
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
```

Разделение `Unauthorized` и временных ошибок (`Http`, `5xx Api`) критично для `EventStream`: при `401` переподключаться бессмысленно, а при `502/503` или обрыве TCP — нужно делать backoff-реконнект.

---

## 4. Архитектура WebSocket-потока (`ws.rs` — `EventStream`)

Наивная реализация `connect_async` ломается при первом же рестарте сервера или «полуоткрытом» TCP-сокете. В `awapi-client` поток событий строится как надёжная машина состояний:

1. **Автореконнект с экспоненциальным backoff + jitter:**
   - При потере связи (EOF, `ConnectionReset`, ошибка чтения) цикл внутри `EventStream` ждёт `1s → 2s → 4s → 8s → max 30s` (с небольшим случайным джиттером) и переподключается к `GET /ws`.
   - Если сервер при handshake вернул `401 Unauthorized` / `403 Forbidden` (неверный или удалённый `session_token`), `EventStream` завершает поток с `Err(AwapiError::Unauthorized)` — вызывающий код понимает, что сессия мертва.
2. **Watchdog (Ping / Pong):**
   - Если от сервера не пришло ни одного кадра за `N` секунд (например, 25с), клиент сам шлёт WS `Ping` и ждёт `Pong` (10с). При таймауте соединение принудительно закрывается и уходит в реконнект.
3. **Обработка `AwapiEvent::Lagged` и `Unknown`:**
   - Если клиент не успевал вычитывать события и сервер прислал `Lagged { skipped }`, событие пробрасывается в `match` (или логируется через `tracing::warn!`), не роняя соединение.
   - `#[serde(other)] Unknown` на `enum AwapiEvent` гарантирует, что добавление новых типов событий на сервере не сломает парсинг у старых версий `awapi-client`.
4. **Привязка контекста к `IncomingMessage`:**
   - Чтобы на входящем сообщении работали методы `msg.reply(&client, ...)` и `msg.download_media(&client)`, все нужные идентификаторы (`chat_jid`, `id`, `sender_jid`, `media_handle`) уже лежат в `IncomingMessage`, а `&AwapiClient` передаётся аргументом (без циклических `Arc`-ссылок и утечек памяти).

---

## 5. Работа с HTTP и медиа (`client.rs`, `types/media.rs`)

- **Два профиля таймаутов на `reqwest::Client`:**
  - Стандартные JSON-команды (`send_text`, `react`, `status`) — короткий таймаут (например, 15с по умолчанию, настраивается в `ClientConfig`).
  - Медиа-операции (`send_media`, `download_media`) — расширенный таймаут (например, 120с) и работа через `bytes::Bytes` без лишнего копирования в `String`/base64 там, где используется `multipart/form-data`.
- **`MediaUpload`:**
  ```rust
  pub enum MediaUpload {
      Bytes {
          data: bytes::Bytes,
          filename: String,
          mimetype: String,
      },
      Url {
          url: String,
          filename: Option<String>,
      },
  }
  ```
  Клиент сам формирует `multipart/form-data` для `Bytes` или JSON-запрос для `Url`.
- **Работа со Scoped Tokens и правами:**
  - `AwapiAdminClient` умеет выпускать и отзывать scoped-токены (`create_session_token`, `revoke_session_token`) с указанием `scopes`, `allowed_jids`, `rate_limit_per_min` и `expires_at`, а также управлять пулом прокси (`proxy-pool`).
  - `AwapiClient::who_am_i()` (`GET /session/tokens/me`) позволяет боту при старте проверить свои реальные права (`scopes`, `allowed_jids`) и лимиты.
  - В `EventStream` ошибки `401 Unauthorized` и `403 Forbidden` считаются фатальными (останавливают цикл реконнекта), а `429 RateLimited` и `5xx` уходят в backoff.

---

## 6. Целевой API для разработчика бота

```rust
use awapi_client::{AwapiClient, AwapiEvent, MediaUpload};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = AwapiClient::new("http://localhost:8080", "session-token");
    let mut events = client.subscribe().await?;

    while let Some(event) = events.next().await {
        let event = event?; // фатальные ошибки (например, 401) выходят из цикла
        match event {
            AwapiEvent::Message(msg) if !msg.from_me => {
                if msg.text() == Some("!ping") {
                    msg.react(&client, "🏓").await?;
                    msg.reply(&client, "pong!").await?;
                    msg.mark_read(&client).await?;
                }

                if let Some(media) = &msg.media {
                    let bytes = msg.download_media(&client).await?;
                    println!("Медиа ({}, {} байт)", media.mimetype, bytes.len());
                }
            }
            AwapiEvent::Reaction(rxn) => {
                println!("{} -> {} ({})", rxn.sender_jid, rxn.emoji, rxn.target_message_id);
            }
            AwapiEvent::MessageEdited(edit) => {
                println!("Изменено {}: {:?}", edit.message_id, edit.new_text);
            }
            AwapiEvent::MessageDeleted(del) => {
                println!("Удалено {}", del.message_id);
            }
            AwapiEvent::Receipt(rcpt) => {
                println!("Receipt {:?}: {:?}", rcpt.kind, rcpt.message_ids);
            }
            AwapiEvent::SessionStatus(status) => {
                println!("Сессия: {:?}", status);
            }
            AwapiEvent::Lagged { skipped } => {
                eprintln!("Пропущено {} событий из-за медленной обработки", skipped);
            }
            AwapiEvent::Unknown => {}
            _ => {}
        }
    }
    Ok(())
}
```

---

## 7. Тестирование контракта (`tests/contract_events.rs`)

Чтобы избежать рассинхронизации JSON-моделей между `awapi-server` и `awapi-client`:
- В `tests/contract_events.rs` хранятся эталонные JSON-сэмплы всех вариантов `AwapiEvent` (включая `@lid` JID, реакции, снятие реакции, голосовые `ptt`, редактирование, удаление, `Lagged` и неизвестное будущее событие `{"type": "future_event"}`).
- Любое изменение DTO в `awapi-server` проверяется против этих фикстур.
