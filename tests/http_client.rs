use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use awapi_client::{
    AddProxyRequest, AwapiAdminClient, AwapiClient, AwapiError, BlockUserRequest, CallEvent,
    CheckUsersRequest, ClientConfig, MarkReadRequest, PairCodeRequest, RejectCallRequest,
    S3ConfigResponse, UpdateProxyRequest, UpdateS3ConfigRequest, UpdateSessionRequest,
    UpdateWebhookRequest, UserInfoRequest,
};
use chrono::Utc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Debug, Clone)]
struct RecordedRequest {
    method: String,
    target: String,
    authorization: Option<String>,
    body: String,
}

#[derive(Clone)]
struct MockResponse {
    status: &'static str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl MockResponse {
    fn json(status: &'static str, body: &str) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: body.as_bytes().to_vec(),
        }
    }

    fn no_content() -> Self {
        Self {
            status: "204 No Content",
            headers: Vec::new(),
            body: Vec::new(),
        }
    }
}

async fn spawn_mock_server<F>(handler: F) -> (String, Arc<Mutex<Vec<RecordedRequest>>>)
where
    F: Fn(&RecordedRequest) -> MockResponse + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let recorded_clone = recorded.clone();
    let handler = Arc::new(handler);

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let recorded = recorded_clone.clone();
            let handler = handler.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let header_end;
                loop {
                    let n = match stream.read(&mut tmp).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => n,
                    };
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = pos + 4;
                        break;
                    }
                }

                let head_str = String::from_utf8_lossy(&buf[..header_end]).to_string();
                let mut lines = head_str.split("\r\n");
                let req_line = lines.next().unwrap_or_default();
                let mut parts = req_line.split_whitespace();
                let method = parts.next().unwrap_or_default().to_string();
                let target = parts.next().unwrap_or_default().to_string();

                let mut content_len = 0usize;
                let mut authorization = None;
                for line in lines {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse().unwrap_or(0);
                        } else if k.eq_ignore_ascii_case("authorization") {
                            authorization = Some(v.trim().to_string());
                        }
                    }
                }

                while buf.len() < header_end + content_len {
                    let n = match stream.read(&mut tmp).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    buf.extend_from_slice(&tmp[..n]);
                }

                let body_end = (header_end + content_len).min(buf.len());
                let body = String::from_utf8_lossy(&buf[header_end..body_end]).to_string();
                let req = RecordedRequest {
                    method,
                    target,
                    authorization,
                    body,
                };
                recorded.lock().unwrap().push(req.clone());

                let resp = handler(&req);
                let mut raw = format!(
                    "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                    resp.status,
                    resp.body.len()
                );
                for (k, v) in resp.headers {
                    raw.push_str(&format!("{k}: {v}\r\n"));
                }
                raw.push_str("\r\n");

                let _ = stream.write_all(raw.as_bytes()).await;
                if !resp.body.is_empty() {
                    let _ = stream.write_all(&resp.body).await;
                }
            });
        }
    });

    (format!("http://{addr}"), recorded)
}

#[tokio::test]
async fn handles_204_no_content_for_disconnect_and_admin_deletes() {
    let (base_url, requests) = spawn_mock_server(|_| MockResponse::no_content()).await;

    let client = AwapiClient::new(&base_url, "sess-tok").unwrap();
    client.disconnect().await.unwrap();

    let admin = AwapiAdminClient::new(&base_url, "admin-tok").unwrap();
    admin.delete_session("sess_1").await.unwrap();
    admin.revoke_session_token("sess_1", "tok_1").await.unwrap();
    admin.delete_proxy("prx_1").await.unwrap();

    let recorded = requests.lock().unwrap();
    assert_eq!(recorded.len(), 4);
    assert_eq!((recorded[0].method.as_str(), recorded[0].target.as_str()), ("POST", "/session/disconnect"));
    assert_eq!((recorded[1].method.as_str(), recorded[1].target.as_str()), ("DELETE", "/admin/sessions/sess_1"));
    assert_eq!((recorded[2].method.as_str(), recorded[2].target.as_str()), ("DELETE", "/admin/sessions/sess_1/tokens/tok_1"));
    assert_eq!((recorded[3].method.as_str(), recorded[3].target.as_str()), ("DELETE", "/admin/proxy-pool/prx_1"));
}

#[tokio::test]
async fn admin_v0_1_2_endpoints_work() {
    let (base_url, requests) = spawn_mock_server(|req| match (req.method.as_str(), req.target.as_str()) {
        ("GET", "/health") => MockResponse::json("200 OK", r#"{"status":"ok","version":"0.1.2"}"#),
        ("PATCH", "/admin/sessions/sess_1") => MockResponse::json(
            "200 OK",
            r#"{
                "id":"sess_1",
                "name":"Updated",
                "phone_jid":null,
                "proxy_url":null,
                "webhook_url":null,
                "webhook_secret":null,
                "webhook_events":[],
                "settings":{"sync_history":false,"emit_offline_history":false,"ignore_from_me":true,"auto_connect":true},
                "s3_config":{
                    "endpoint":"https://s3.example.com",
                    "bucket":"wa",
                    "region":"us-east-1",
                    "access_key":"AKIA",
                    "public_url_prefix":null,
                    "enabled":true
                },
                "created_at":"2026-11-28T10:00:00Z",
                "updated_at":"2026-11-28T10:05:00Z"
            }"#,
        ),
        ("POST", "/admin/proxy-pool") => MockResponse::json(
            "201 Created",
            r#"{
                "id":"prx_1",
                "url":"socks5://127.0.0.1:1080",
                "label":"local",
                "enabled":true,
                "healthy":true,
                "last_checked_at":"2026-11-28T10:05:00Z",
                "created_at":"2026-11-28T10:00:00Z"
            }"#,
        ),
        ("GET", "/admin/proxy-pool") => MockResponse::json(
            "200 OK",
            r#"[{
                "id":"prx_1",
                "url":"socks5://127.0.0.1:1080",
                "label":"local",
                "enabled":true,
                "healthy":true,
                "last_checked_at":null,
                "created_at":"2026-11-28T10:00:00Z"
            }]"#,
        ),
        _ => MockResponse::json("404 Not Found", r#"{"error":"not found","code":"not_found"}"#),
    })
    .await;

    let admin = AwapiAdminClient::new(&base_url, "admin-tok").unwrap();
    let health = admin.health().await.unwrap();
    assert_eq!(health.version, "0.1.2");

    let updated = admin
        .update_session(
            "sess_1",
            UpdateSessionRequest {
                name: Some("Updated".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.name, "Updated");
    assert_eq!(updated.s3_config.unwrap().bucket, "wa");

    let proxy = admin
        .add_proxy(AddProxyRequest {
            url: "socks5://127.0.0.1:1080".into(),
            label: Some("local".into()),
            enabled: true,
            check_alive: true,
        })
        .await
        .unwrap();
    assert_eq!(proxy.id, "prx_1");

    let proxies = admin.list_proxies().await.unwrap();
    assert_eq!(proxies.len(), 1);
    let recorded = requests.lock().unwrap();
    assert_eq!(recorded[1].authorization.as_deref(), Some("Bearer admin-tok"));
    assert_eq!(recorded[1].body, r#"{"name":"Updated"}"#);
}

#[tokio::test]
async fn session_media_user_and_call_v0_1_2_endpoints_work() {
    let (base_url, _requests) = spawn_mock_server(|req| match (req.method.as_str(), req.target.as_str()) {
        ("GET", "/health") => MockResponse::json("200 OK", r#"{"status":"ok","version":"0.2.1"}"#),
        ("GET", "/readyz") => MockResponse::json("200 OK", r#"{"status":"ready","version":"0.2.1"}"#),
        ("GET", "/metrics") => MockResponse {
            status: "200 OK",
            headers: vec![("Content-Type".into(), "text/plain; version=0.0.4; charset=utf-8".into())],
            body: b"awapi_sessions_total{state=\"connected\"} 1\n".to_vec(),
        },
        ("POST", "/session/logout") => MockResponse::json("200 OK", r#"{"ok":true}"#),
        ("POST", "/session/pair") => MockResponse::json("200 OK", r#"{"session_id":"sess_1","pair_code":"ABCD-EFGH"}"#),
        ("GET", "/session/webhook") | ("PUT", "/session/webhook") => MockResponse::json(
            "200 OK",
            r#"{"webhook_url":"https://hook.local/wa","webhook_secret_set":true,"webhook_events":["message"]}"#,
        ),
        ("PUT", "/session/proxy") => MockResponse::json("200 OK", r#"{"ok":true}"#),
        ("GET", "/session/s3/config") | ("PUT", "/session/s3/config") => MockResponse::json(
            "200 OK",
            r#"{"configured":true,"endpoint":"https://s3.local","bucket":"wa","region":"us-east-1","access_key":"AKIA","secret_key_set":true,"public_url_prefix":"https://cdn.local","enabled":true}"#,
        ),
        ("POST", "/media/download") => MockResponse {
            status: "200 OK",
            headers: vec![
                ("Content-Type".into(), "image/png".into()),
                ("X-Awapi-S3-Url".into(), "https://cdn.local/sess_1/123.png".into()),
            ],
            body: b"PNGDATA".to_vec(),
        },
        ("POST", "/user/check") => MockResponse::json(
            "200 OK",
            r#"[{"jid":"79991234567@s.whatsapp.net","lid":null,"pn_jid":"79991234567@s.whatsapp.net","is_registered":true,"is_business":false}]"#,
        ),
        ("POST", "/user/info") => MockResponse::json(
            "200 OK",
            r#"[{"jid":"79991234567@s.whatsapp.net","pn_jid":"79991234567@s.whatsapp.net","lid":null,"status":"Available","picture_id":"pic1"}]"#,
        ),
        ("GET", "/user/avatar?jid=79991234567%40s.whatsapp.net&preview=true") => MockResponse::json(
            "200 OK",
            r#"{"jid":"79991234567@s.whatsapp.net","found":true,"id":"pic1","url":"https://pps.whatsapp.net/1","direct_path":"/v/1"}"#,
        ),
        ("POST", "/user/block") | ("POST", "/user/unblock") | ("POST", "/call/reject") => {
            MockResponse::json("200 OK", r#"{"ok":true}"#)
        }
        ("GET", "/user/blocklist") => {
            MockResponse::json("200 OK", r#"{"jids":["79990000000@s.whatsapp.net"]}"#)
        }
        _ => MockResponse::json("404 Not Found", r#"{"error":"not found","code":"not_found"}"#),
    })
    .await;

    let client = AwapiClient::new(&base_url, "sess-tok").unwrap();
    assert_eq!(client.health().await.unwrap().version, "0.2.1");
    assert_eq!(client.readyz().await.unwrap().status, "ready");
    assert!(client.metrics().await.unwrap().contains("awapi_sessions_total"));
    assert!(client.logout().await.unwrap().ok);
    assert_eq!(
        client
            .pair(PairCodeRequest {
                phone_number: "79991234567".into(),
            })
            .await
            .unwrap()
            .pair_code,
        "ABCD-EFGH"
    );
    assert!(client.get_webhook().await.unwrap().webhook_secret_set);
    assert_eq!(
        client
            .update_webhook(UpdateWebhookRequest {
                webhook_url: Some("https://hook.local/wa".into()),
                webhook_secret: Some("sec".into()),
                webhook_events: vec!["message".into()],
            })
            .await
            .unwrap()
            .webhook_events,
        vec!["message"]
    );
    assert!(
        client
            .update_proxy(UpdateProxyRequest {
                proxy_url: Some("socks5://127.0.0.1:1080".into()),
            })
            .await
            .unwrap()
            .ok
    );

    let s3: S3ConfigResponse = client.get_s3_config().await.unwrap();
    assert!(s3.configured && s3.secret_key_set);
    let s3_upd = client
        .update_s3_config(UpdateS3ConfigRequest {
            endpoint: "https://s3.local".into(),
            bucket: "wa".into(),
            region: "us-east-1".into(),
            access_key: "AKIA".into(),
            secret_key: "SECRET".into(),
            public_url_prefix: Some("https://cdn.local".into()),
            enabled: true,
        })
        .await
        .unwrap();
    assert_eq!(s3_upd.public_url_prefix.as_deref(), Some("https://cdn.local"));

    let dl = client.download_media_with_meta("handle-1").await.unwrap();
    assert_eq!(dl.bytes.as_ref(), b"PNGDATA");
    assert_eq!(dl.mimetype, "image/png");
    assert_eq!(dl.s3_url.as_deref(), Some("https://cdn.local/sess_1/123.png"));

    let checked = client
        .check_users(CheckUsersRequest {
            phones: vec!["79991234567".into()],
        })
        .await
        .unwrap();
    assert!(checked[0].is_registered);

    let info = client
        .user_info(UserInfoRequest {
            jids: vec!["79991234567@s.whatsapp.net".into()],
        })
        .await
        .unwrap();
    assert_eq!(info[0].status.as_deref(), Some("Available"));

    let avatar = client
        .get_avatar("79991234567@s.whatsapp.net", true)
        .await
        .unwrap();
    assert!(avatar.found);

    assert!(
        client
            .block_user(BlockUserRequest {
                jid: "79990000000@s.whatsapp.net".into(),
            })
            .await
            .unwrap()
            .ok
    );
    assert!(
        client
            .unblock_user(BlockUserRequest {
                jid: "79990000000@s.whatsapp.net".into(),
            })
            .await
            .unwrap()
            .ok
    );
    assert_eq!(
        client.blocklist().await.unwrap().jids,
        vec!["79990000000@s.whatsapp.net"]
    );
    assert!(
        client
            .reject_call(RejectCallRequest {
                call_id: "call-1".into(),
                from_jid: "79991234567@s.whatsapp.net".into(),
                call_creator_jid: None,
            })
            .await
            .unwrap()
            .ok
    );

    let call_ev = CallEvent {
        session_id: "sess_1".into(),
        call_id: "call-2".into(),
        from_jid: "79991234567@s.whatsapp.net".into(),
        call_creator_jid: Some("79991234567@s.whatsapp.net".into()),
        action: "offer".into(),
        is_video: false,
        timestamp: Utc::now(),
    };
    assert!(call_ev.reject(&client).await.unwrap().ok);
}

#[tokio::test]
async fn maps_401_403_429_and_api_errors() {
    let (base_url, _) = spawn_mock_server(|req| match req.target.as_str() {
        "/session/status" => {
            MockResponse::json("401 Unauthorized", r#"{"error":"unauthorized: bad token","code":"unauthorized"}"#)
        }
        "/session/logout" => {
            MockResponse::json("403 Forbidden", r#"{"error":"forbidden: missing scope","code":"forbidden"}"#)
        }
        "/user/blocklist" => MockResponse {
            status: "429 Too Many Requests",
            headers: vec![
                ("Content-Type".into(), "application/json".into()),
                ("Retry-After".into(), "12".into()),
            ],
            body: br#"{"error":"too many requests","code":"rate_limited"}"#.to_vec(),
        },
        _ => MockResponse::json("400 Bad Request", r#"{"error":"bad input","code":"bad_request"}"#),
    })
    .await;

    let client = AwapiClient::new(&base_url, "sess-tok").unwrap();

    let err_401 = client.status().await.unwrap_err();
    assert!(err_401.is_fatal_auth());
    assert!(matches!(err_401, AwapiError::Unauthorized { .. }));

    let err_403 = client.logout().await.unwrap_err();
    assert!(err_403.is_fatal_auth());
    assert!(matches!(err_403, AwapiError::Forbidden { .. }));

    let err_429 = client.blocklist().await.unwrap_err();
    assert!(matches!(
        err_429,
        AwapiError::RateLimited {
            retry_after_secs: Some(12)
        }
    ));

    let err_400 = client
        .block_user(BlockUserRequest {
            jid: "invalid".into(),
        })
        .await
        .unwrap_err();
    assert!(matches!(
        err_400,
        AwapiError::Api {
            status: 400,
            ref code,
            ..
        } if code == "bad_request"
    ));
}

#[tokio::test]
async fn debug_redacts_tokens_and_validation_rejects_empty_inputs() {
    let client = AwapiClient::new("http://127.0.0.1:1", "super-secret-token").unwrap();
    let admin = AwapiAdminClient::new("http://127.0.0.1:1", "super-secret-admin").unwrap();

    let client_dbg = format!("{client:?}");
    let admin_dbg = format!("{admin:?}");
    assert!(!client_dbg.contains("super-secret-token"));
    assert!(client_dbg.contains("***"));
    assert!(!admin_dbg.contains("super-secret-admin"));
    assert!(admin_dbg.contains("***"));

    assert!(matches!(
        client.send_text_to("", "hi").await,
        Err(AwapiError::InvalidConfig(_))
    ));
    assert!(matches!(
        client.mark_read(MarkReadRequest::new("123@s.whatsapp.net", vec![])).await,
        Err(AwapiError::InvalidConfig(_))
    ));
    assert!(matches!(
        client.get_group("  ").await,
        Err(AwapiError::InvalidConfig(_))
    ));
    assert!(matches!(
        admin.delete_session("").await,
        Err(AwapiError::InvalidConfig(_))
    ));
}

#[tokio::test]
async fn encodes_path_segments_and_retries_transient_errors() {
    let attempts = Arc::new(AtomicUsize::new(0));
    let attempts_clone = attempts.clone();

    let (base_url, requests) = spawn_mock_server(move |req| {
        match (req.method.as_str(), req.target.as_str()) {
            ("GET", "/session/status") => {
                let n = attempts_clone.fetch_add(1, Ordering::SeqCst);
                if n == 0 {
                    MockResponse::json(
                        "503 Service Unavailable",
                        r#"{"error":"busy","code":"unavailable"}"#,
                    )
                } else {
                    MockResponse::json(
                        "200 OK",
                        r#"{"session_id":"s1","name":"Bot","state":"disconnected","phone_jid":null,"qr_code":null,"pair_code":null}"#,
                    )
                }
            }
            ("POST", "/session/connect") => MockResponse::json(
                "200 OK",
                r#"{"session_id":"s1","name":"Bot","state":"connected","phone_jid":"7999@s.whatsapp.net","qr_code":null,"pair_code":null}"#,
            ),
            ("GET", "/group/bad%2Fjid%3Fx=1") => MockResponse::json(
                "200 OK",
                r#"{"jid":"bad/jid?x=1","subject":"Test","description":null,"owner_jid":null,"is_locked":false,"is_announce":false,"ephemeral_seconds":null,"participants":[]}"#,
            ),
            ("POST", "/chat/send/text") => {
                MockResponse::json("200 OK", r#"{"message_id":"M1","chat_jid":"7999@s.whatsapp.net","timestamp":"2026-11-28T10:00:00Z"}"#)
            }
            _ => MockResponse::json("404 Not Found", r#"{"error":"not found","code":"not_found"}"#),
        }
    })
    .await;

    let cfg = ClientConfig {
        http_retry_base_delay: Duration::from_millis(10),
        ..ClientConfig::default().with_retries(2)
    };
    let client = AwapiClient::with_config(&base_url, "sess-tok", cfg).unwrap();

    // ensure_connected retries 503 on /session/status, sees disconnected, and calls /session/connect
    let st = client.ensure_connected().await.unwrap();
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    assert_eq!(st.session_id, "s1");

    // Path segment with '/' and '?' is safely percent-encoded
    let grp = client.get_group("bad/jid?x=1").await.unwrap();
    assert_eq!(grp.jid, "bad/jid?x=1");

    // send_text_to shorthand works
    let sent = client.send_text_to("7999@s.whatsapp.net", "hello").await.unwrap();
    assert_eq!(sent.message_id, "M1");

    let recorded = requests.lock().unwrap();
    assert!(recorded.iter().any(|r| r.target == "/group/bad%2Fjid%3Fx=1"));
}

#[tokio::test]
async fn client_presence_registration_and_status_helpers_work() {
    let (base_url, requests) = spawn_mock_server(|req| match (req.method.as_str(), req.target.as_str()) {
        ("GET", "/session/status") => MockResponse::json(
            "200 OK",
            r#"{"session_id":"s1","name":"Bot","state":"connected","phone_jid":"7999@s.whatsapp.net","qr_code":null,"pair_code":null}"#,
        ),
        ("POST", "/chat/presence") => MockResponse::json("200 OK", r#"{"ok":true}"#),
        ("POST", "/user/check") => MockResponse::json(
            "200 OK",
            r#"[{"jid":"79991234567@s.whatsapp.net","lid":null,"pn_jid":"79991234567@s.whatsapp.net","is_registered":true,"is_business":false}]"#,
        ),
        _ => MockResponse::json("404 Not Found", r#"{"error":"not found","code":"not_found"}"#),
    })
    .await;

    let client = AwapiClient::new(&base_url, "sess-tok").unwrap();
    assert!(client.is_connected().await.unwrap());
    assert!(client.send_typing("7999@s.whatsapp.net").await.unwrap().ok);
    assert!(client.send_paused("7999@s.whatsapp.net").await.unwrap().ok);
    assert!(client.is_registered("79991234567").await.unwrap());
    assert!(client.check_user("79991234567").await.unwrap().is_some());

    let recorded = requests.lock().unwrap();
    assert_eq!(recorded.len(), 5);
    assert!(recorded[1].body.contains("composing"));
    assert!(recorded[2].body.contains("paused"));
}

#[tokio::test]
async fn waha_v0_3_0_endpoints_work() {
    use awapi_client::{
        ArchiveChatRequest, ChannelDeleteMessageRequest, ChannelEditMessageRequest,
        ChannelPollVoteRequest, ChannelReactRequest, ChannelSendPollRequest, ClearChatRequest,
        CreateChannelRequest, ForwardMessageRequest, ListRowDto, ListSectionDto,
        RevokeStatusRequest, SendEventRequest, SendListRequest, SendMediaStatusRequest,
        SendTextStatusRequest, SetProfilePictureRequest, SetProfileStatusRequest, StatusPrivacyDto,
    };

    let (base_url, requests) = spawn_mock_server(|req| {
        let path = req.target.split('?').next().unwrap_or(&req.target);
        match (req.method.as_str(), path) {
            ("GET", "/session/capping") | ("GET", "/session/timelock") => {
                MockResponse::json("200 OK", r#"{"raw":{"ok":true}}"#)
            }
            ("POST", "/chat/forward")
            | ("POST", "/chat/send/list")
            | ("POST", "/chat/send/event")
            | ("POST", "/status/text")
            | ("POST", "/status/image")
            | ("POST", "/status/video")
            | ("POST", "/status/revoke")
            | ("POST", "/channel/123@newsletter/send/text")
            | ("POST", "/channel/123@newsletter/poll") => MockResponse::json(
                "200 OK",
                r#"{"message_id":"MSG1","chat_jid":"7999@s.whatsapp.net","timestamp":"2026-11-28T00:00:00Z"}"#,
            ),
            ("POST", "/chat/archive")
            | ("POST", "/chat/clear")
            | ("DELETE", "/chat/7999@s.whatsapp.net")
            | ("POST", "/group/120@g.us/leave")
            | ("POST", "/group/120@g.us/description")
            | ("POST", "/group/120@g.us/member-label")
            | ("POST", "/group/120@g.us/share-history-mode")
            | ("PUT", "/user/profile/name")
            | ("PUT", "/user/profile/status")
            | ("DELETE", "/user/profile/picture")
            | ("DELETE", "/channel/123@newsletter")
            | ("POST", "/channel/123@newsletter/unfollow")
            | ("POST", "/channel/123@newsletter/mute")
            | ("POST", "/channel/123@newsletter/react")
            | ("POST", "/channel/123@newsletter/poll/vote")
            | ("POST", "/channel/123@newsletter/edit")
            | ("POST", "/channel/123@newsletter/delete") => MockResponse::json("200 OK", r#"{"ok":true}"#),
            ("GET", "/chat/new-message-id") => {
                MockResponse::json("200 OK", r#"{"message_id":"3EB012345"}"#)
            }
            ("GET", "/chat/list") => MockResponse::json(
                "200 OK",
                r#"[{"session_id":"s1","chat_jid":"7999@s.whatsapp.net","name":"Alice","last_message_id":"m1","last_message_preview":"hi","last_message_ts":1700000000,"unread_count":1,"archived":false,"pinned":false,"muted_until":null,"updated_at":"2026-11-28T00:00:00Z"}]"#,
            ),
            ("GET", "/chat/7999@s.whatsapp.net/messages") => MockResponse::json(
                "200 OK",
                r#"[{"session_id":"s1","chat_jid":"7999@s.whatsapp.net","message_id":"m1","sender_jid":"7999@s.whatsapp.net","from_me":false,"timestamp":1700000000,"kind":"text","text":"hi","payload_json":"{}"}]"#,
            ),
            ("GET", "/chat/7999@s.whatsapp.net/messages/m1") => MockResponse::json(
                "200 OK",
                r#"{"session_id":"s1","chat_jid":"7999@s.whatsapp.net","message_id":"m1","sender_jid":"7999@s.whatsapp.net","from_me":false,"timestamp":1700000000,"kind":"text","text":"hi","payload_json":"{}"}"#,
            ),
            ("POST", "/group/join") => MockResponse::json("200 OK", r#"{"joined":"120@g.us"}"#),
            ("GET", "/group/join-info") => MockResponse::json(
                "200 OK",
                r#"{"jid":"120@g.us","subject":"Test","description":null,"owner_jid":null,"is_locked":false,"is_announce":false,"ephemeral_seconds":null,"participants":[]}"#,
            ),
            ("POST", "/group/120@g.us/invitelink/revoke") => MockResponse::json(
                "200 OK",
                r#"{"jid":"120@g.us","invite_link":"https://chat.whatsapp.com/NEW"}"#,
            ),
            ("GET", "/user/lids") => {
                MockResponse::json("200 OK", r#"[{"lid":"111","phone_number":"7999"}]"#)
            }
            ("GET", "/user/lids/111") | ("GET", "/user/lids/pn/7999") => {
                MockResponse::json("200 OK", r#"{"lid":"111","phone_number":"7999"}"#)
            }
            ("GET", "/user/presence") => MockResponse::json(
                "200 OK",
                r#"[{"jid":"7999@s.whatsapp.net","unavailable":false,"last_seen":null,"updated_at":"2026-11-28T00:00:00Z"}]"#,
            ),
            ("GET", "/user/presence/7999@s.whatsapp.net") => MockResponse::json(
                "200 OK",
                r#"{"jid":"7999@s.whatsapp.net","unavailable":false,"last_seen":null,"updated_at":"2026-11-28T00:00:00Z"}"#,
            ),
            ("GET", "/user/profile/me") => MockResponse::json(
                "200 OK",
                r#"{"session_id":"s1","phone_jid":"7999@s.whatsapp.net","push_name":"Bot"}"#,
            ),
            ("PUT", "/user/profile/picture") => {
                MockResponse::json("200 OK", r#"{"picture_id":"pic1"}"#)
            }
            ("GET", "/channel/list") => MockResponse::json(
                "200 OK",
                r#"[{"jid":"123@newsletter","name":"News","description":null,"subscriber_count":10,"verified":false,"state":"active","picture_url":null,"preview_url":null,"invite_code":null,"role":"owner","creation_time":1700000000,"muted":false}]"#,
            ),
            ("POST", "/channel/create")
            | ("GET", "/channel/123@newsletter")
            | ("POST", "/channel/123@newsletter/follow") => MockResponse::json(
                "200 OK",
                r#"{"jid":"123@newsletter","name":"News","description":null,"subscriber_count":10,"verified":false,"state":"active","picture_url":null,"preview_url":null,"invite_code":null,"role":"owner","creation_time":1700000000,"muted":false}"#,
            ),
            ("GET", "/channel/123@newsletter/messages") => MockResponse::json(
                "200 OK",
                r#"[{"message_id":"M1","server_id":1,"timestamp":1700000000,"message_type":"text","is_sender":true,"text":"hello"}]"#,
            ),
            ("GET", "/labels") | ("GET", "/labels/chats/7999@s.whatsapp.net") => MockResponse::json(
                "200 OK",
                r#"[{"session_id":"s1","label_id":"l1","name":"VIP","color":1,"updated_at":"2026-11-28T00:00:00Z"}]"#,
            ),
            ("GET", "/labels/l1/chats") => {
                MockResponse::json("200 OK", r#"["7999@s.whatsapp.net"]"#)
            }
            _ => MockResponse::json("404 Not Found", r#"{"error":"not found","code":"not_found"}"#),
        }
    })
    .await;

    let client = AwapiClient::new(&base_url, "sess-tok").unwrap();

    assert_eq!(client.get_capping().await.unwrap().raw["ok"], true);
    assert_eq!(client.get_timelock().await.unwrap().raw["ok"], true);
    assert_eq!(
        client
            .forward_message(ForwardMessageRequest {
                from_chat_jid: "7999@s.whatsapp.net".into(),
                message_id: "m1".into(),
                to_chat_jid: "7888@s.whatsapp.net".into(),
            })
            .await
            .unwrap()
            .message_id,
        "MSG1"
    );
    assert!(
        client
            .archive_chat(ArchiveChatRequest {
                chat_jid: "7999@s.whatsapp.net".into(),
                archive: true,
            })
            .await
            .unwrap()
            .ok
    );
    assert!(
        client
            .clear_chat(ClearChatRequest {
                chat_jid: "7999@s.whatsapp.net".into(),
                keep_starred: false,
                delete_media: false,
            })
            .await
            .unwrap()
            .ok
    );
    assert!(client.delete_chat("7999@s.whatsapp.net").await.unwrap().ok);
    assert_eq!(
        client
            .send_list(SendListRequest {
                to: "7999@s.whatsapp.net".into(),
                title: Some("Menu".into()),
                body: "Pick one".into(),
                footer: None,
                button_text: "Open".into(),
                sections: vec![ListSectionDto {
                    title: "Main".into(),
                    rows: vec![ListRowDto {
                        id: "r1".into(),
                        title: "Option 1".into(),
                        description: None,
                    }],
                }],
            })
            .await
            .unwrap()
            .message_id,
        "MSG1"
    );
    assert_eq!(
        client
            .send_event(SendEventRequest {
                to: "7999@s.whatsapp.net".into(),
                name: "Sync".into(),
                description: None,
                start_time: 1700000000,
                end_time: None,
                location_name: None,
                location_latitude: None,
                location_longitude: None,
                location_address: None,
                join_link: None,
                is_scheduled_call: false,
                extra_guests_allowed: false,
            })
            .await
            .unwrap()
            .message_id,
        "MSG1"
    );
    assert_eq!(client.new_message_id().await.unwrap().message_id, "3EB012345");
    assert_eq!(client.list_chats(Some(10), Some(0)).await.unwrap().len(), 1);
    assert_eq!(
        client
            .list_chat_messages("7999@s.whatsapp.net", Some(10), None)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        client
            .get_chat_message("7999@s.whatsapp.net", "m1")
            .await
            .unwrap()
            .message_id,
        "m1"
    );

    assert_eq!(client.join_group("CODE123").await.unwrap()["joined"], "120@g.us");
    assert_eq!(client.group_join_info("CODE123").await.unwrap().jid, "120@g.us");
    assert!(client.leave_group("120@g.us").await.unwrap().ok);
    assert!(
        client
            .set_group_description("120@g.us", Some("Desc".into()))
            .await
            .unwrap()
            .ok
    );
    assert!(
        client
            .revoke_group_invite_link("120@g.us")
            .await
            .unwrap()
            .invite_link
            .ends_with("NEW")
    );
    assert!(
        client
            .set_group_member_label("120@g.us", "Mod")
            .await
            .unwrap()
            .ok
    );
    assert!(
        client
            .set_group_share_history_mode("120@g.us", "all")
            .await
            .unwrap()
            .ok
    );

    assert_eq!(client.list_lids().await.unwrap().len(), 1);
    assert_eq!(client.get_pn_by_lid("111").await.unwrap().phone_number, "7999");
    assert_eq!(client.get_lid_by_pn("7999").await.unwrap().lid, "111");
    assert_eq!(client.list_presence().await.unwrap().len(), 1);
    assert!(!client.get_presence("7999@s.whatsapp.net").await.unwrap().unavailable);

    assert_eq!(
        client.get_own_profile().await.unwrap().push_name.as_deref(),
        Some("Bot")
    );
    assert!(client.set_profile_name("NewBot").await.unwrap().ok);
    assert!(
        client
            .set_profile_status(SetProfileStatusRequest {
                text: Some("Busy".into()),
                emoji: None,
                expires_in_seconds: None,
            })
            .await
            .unwrap()
            .ok
    );
    assert_eq!(
        client
            .set_profile_picture(SetProfilePictureRequest {
                base64: Some("AQID".into()),
                url: None,
            })
            .await
            .unwrap()
            .picture_id,
        "pic1"
    );
    assert!(client.delete_profile_picture().await.unwrap().ok);

    assert_eq!(
        client
            .send_text_status(SendTextStatusRequest {
                text: "Hello".into(),
                background_argb: None,
                font: None,
                recipients: vec![],
                privacy: StatusPrivacyDto::Contacts,
            })
            .await
            .unwrap()
            .message_id,
        "MSG1"
    );
    assert_eq!(
        client
            .send_image_status(SendMediaStatusRequest {
                base64: Some("AQID".into()),
                url: None,
                caption: None,
                duration_seconds: None,
                recipients: vec![],
                privacy: StatusPrivacyDto::Contacts,
            })
            .await
            .unwrap()
            .message_id,
        "MSG1"
    );
    assert_eq!(
        client
            .send_video_status(SendMediaStatusRequest {
                base64: Some("AQID".into()),
                url: None,
                caption: None,
                duration_seconds: Some(5),
                recipients: vec![],
                privacy: StatusPrivacyDto::Contacts,
            })
            .await
            .unwrap()
            .message_id,
        "MSG1"
    );
    assert_eq!(
        client
            .revoke_status(RevokeStatusRequest {
                message_id: "MSG1".into(),
                recipients: vec![],
                privacy: StatusPrivacyDto::Contacts,
            })
            .await
            .unwrap()
            .message_id,
        "MSG1"
    );

    assert_eq!(client.list_channels().await.unwrap().len(), 1);
    assert_eq!(
        client
            .create_channel(CreateChannelRequest {
                name: "News".into(),
                description: None,
            })
            .await
            .unwrap()
            .jid,
        "123@newsletter"
    );
    assert_eq!(client.get_channel("123@newsletter").await.unwrap().name, "News");
    assert!(client.follow_channel("123@newsletter").await.unwrap().jid == "123@newsletter");
    assert!(client.unfollow_channel("123@newsletter").await.unwrap().ok);
    assert!(client.mute_channel("123@newsletter", true).await.unwrap().ok);
    assert_eq!(
        client
            .get_channel_messages("123@newsletter", Some(10), None)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        client
            .send_channel_text("123@newsletter", "post")
            .await
            .unwrap()
            .message_id,
        "MSG1"
    );
    assert!(
        client
            .react_channel(
                "123@newsletter",
                ChannelReactRequest {
                    server_id: 1,
                    reaction: "👍".into(),
                }
            )
            .await
            .unwrap()
            .ok
    );
    assert_eq!(
        client
            .send_channel_poll(
                "123@newsletter",
                ChannelSendPollRequest {
                    name: "Q?".into(),
                    options: vec!["A".into(), "B".into()],
                    selectable_count: 1,
                }
            )
            .await
            .unwrap()
            .message_id,
        "MSG1"
    );
    assert!(
        client
            .vote_channel_poll(
                "123@newsletter",
                ChannelPollVoteRequest {
                    server_id: 1,
                    option_hashes: vec!["00".repeat(32)],
                }
            )
            .await
            .unwrap()
            .ok
    );
    assert!(
        client
            .edit_channel_message(
                "123@newsletter",
                ChannelEditMessageRequest {
                    message_id: "M1".into(),
                    text: "edited".into(),
                }
            )
            .await
            .unwrap()
            .ok
    );
    assert!(
        client
            .delete_channel_message(
                "123@newsletter",
                ChannelDeleteMessageRequest {
                    message_id: "M1".into(),
                }
            )
            .await
            .unwrap()
            .ok
    );
    assert!(client.delete_channel("123@newsletter").await.unwrap().ok);

    assert_eq!(client.list_labels().await.unwrap().len(), 1);
    assert_eq!(
        client
            .list_chat_labels("7999@s.whatsapp.net")
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        client.list_chats_by_label("l1").await.unwrap(),
        vec!["7999@s.whatsapp.net"]
    );

    assert!(requests.lock().unwrap().len() >= 45);
}

#[tokio::test]
async fn v0_4_1_endpoints_work() {
    use awapi_client::{
        CallLinkMediaKind, DecryptEventResponseRequest, DecryptPollVoteRequest,
        DeleteMessageForMeRequest, EventResponseKind, RespondEventRequest, SaveContactRequest,
    };

    let (base_url, requests) = spawn_mock_server(move |req| {
        let target_path = req.target.split('?').next().unwrap_or(&req.target);
        match (req.method.as_str(), target_path) {
            ("POST", "/chat/event/respond") => MockResponse::json(
                "200 OK",
                r#"{"message_id":"RESP1","chat_jid":"7999@s.whatsapp.net","timestamp":"2026-11-29T10:00:00Z"}"#,
            ),
            ("POST", "/chat/event/decrypt-response") => MockResponse::json(
                "200 OK",
                r#"{"response":"going","timestamp_ms":1700000100000,"extra_guest_count":1}"#,
            ),
            ("POST", "/chat/poll/decrypt-vote") => {
                MockResponse::json("200 OK", r#"{"selected_option_hashes_hex":["aa","bb"]}"#)
            }
            ("POST", "/chat/lock") => MockResponse::json("200 OK", r#"{"ok":true}"#),
            ("POST", "/chat/delete-for-me") => MockResponse::json("200 OK", r#"{"ok":true}"#),
            ("PUT", "/session/settings/link-previews") => {
                MockResponse::json("200 OK", r#"{"ok":true}"#)
            }
            ("POST", "/session/app-state/resync") => MockResponse::json("200 OK", r#"{"ok":true}"#),
            ("POST", "/user/contact") => MockResponse::json("200 OK", r#"{"ok":true}"#),
            ("DELETE", "/user/contact/7999@s.whatsapp.net") => {
                MockResponse::json("200 OK", r#"{"ok":true}"#)
            }
            ("POST", "/user/status-mute") => MockResponse::json("200 OK", r#"{"ok":true}"#),
            ("GET", "/user/by-username/alice") => MockResponse::json(
                "200 OK",
                r#"{"status":"found","jid":"7999@s.whatsapp.net","pn_jid":null,"username":"alice","is_business":false,"verified_name":"Alice"}"#,
            ),
            ("GET", "/user/bots") => MockResponse::json("200 OK", r#"{"directory":{"bots":[]}}"#),
            ("GET", "/user/profile/username") => {
                MockResponse::json("200 OK", r#"{"username":"mybot"}"#)
            }
            ("POST", "/call/link") => MockResponse::json(
                "200 OK",
                r#"{"token":"tok123","url":"https://call.whatsapp.com/video/tok123","media":"video"}"#,
            ),
            ("GET", "/call/link/preview") => MockResponse::json(
                "200 OK",
                r#"{"token":"tok123","media":"video","creator_jid":"7999@s.whatsapp.net","creator_pn":null,"waiting_room_enabled":false,"is_admin":true}"#,
            ),
            ("POST", "/channel/live-updates") => {
                MockResponse::json("200 OK", r#"{"ok":true,"ttl_seconds":300}"#)
            }
            ("GET", "/admin/overview") => MockResponse::json(
                "200 OK",
                r#"{"server":{"rss_bytes":1024,"virtual_bytes":2048,"total_sessions_ram_bytes":512,"total_sessions_disk_bytes":4096,"uptime_secs":42,"storage_mode":"unified","ws_connections":1,"webhook_delivered_total":5,"webhook_retried_total":1,"webhook_failed_total":0,"webhook_dropped_total":0},"sessions":[]}"#,
            ),
            ("POST", "/admin/sessions/s1/connect") => MockResponse::json(
                "200 OK",
                r#"{"session_id":"s1","name":"Session 1","state":"connecting","phone_jid":null,"qr_code":null,"pair_code":null}"#,
            ),
            ("POST", "/admin/sessions/s1/disconnect") => MockResponse::no_content(),
            ("POST", "/admin/sessions/s1/logout") => MockResponse::no_content(),
            ("GET", "/admin/sessions/s1/qr") => MockResponse::json(
                "200 OK",
                r#"{"session_id":"s1","state":"qr_pending","qr_code":"QR_DATA"}"#,
            ),
            ("POST", "/admin/sessions/s1/pair") => {
                MockResponse::json("200 OK", r#"{"session_id":"s1","pair_code":"ABCD-1234"}"#)
            }
            _ => MockResponse::json(
                "404 Not Found",
                r#"{"error":{"code":"not_found","message":"unexpected route"}}"#,
            ),
        }
    })
    .await;

    let client = AwapiClient::new(&base_url, "tok").unwrap();

    assert_eq!(
        client
            .respond_event(RespondEventRequest {
                to: "7999@s.whatsapp.net".into(),
                event_message_id: "EV1".into(),
                event_creator_jid: "7999@s.whatsapp.net".into(),
                message_secret: "c2VjcmV0".into(),
                response: EventResponseKind::Going,
                extra_guest_count: Some(1),
            })
            .await
            .unwrap()
            .message_id,
        "RESP1"
    );
    assert_eq!(
        client
            .decrypt_event_response(DecryptEventResponseRequest {
                event_message_id: "EV1".into(),
                event_creator_jid: "7999@s.whatsapp.net".into(),
                responder_jid: "7999@s.whatsapp.net".into(),
                message_secret: "c2VjcmV0".into(),
                enc_payload_b64: "cGF5".into(),
                enc_iv_b64: "aXY=".into(),
            })
            .await
            .unwrap()
            .response,
        EventResponseKind::Going
    );
    assert_eq!(
        client
            .decrypt_poll_vote(DecryptPollVoteRequest {
                poll_message_id: "POLL1".into(),
                poll_creator_jid: "7999@s.whatsapp.net".into(),
                voter_jid: "7999@s.whatsapp.net".into(),
                message_secret: "c2VjcmV0".into(),
                enc_payload_b64: "cGF5".into(),
                enc_iv_b64: "aXY=".into(),
            })
            .await
            .unwrap()
            .selected_option_hashes_hex,
        vec!["aa", "bb"]
    );
    assert!(client.lock_chat("7999@s.whatsapp.net", true).await.unwrap().ok);
    assert!(
        client
            .delete_message_for_me(DeleteMessageForMeRequest {
                chat_jid: "7999@s.whatsapp.net".into(),
                message_id: "M1".into(),
                participant_jid: None,
                from_me: true,
                delete_media: false,
                message_timestamp: Some(1700000000),
            })
            .await
            .unwrap()
            .ok
    );
    assert!(client.set_link_previews_disabled(true).await.unwrap().ok);
    assert!(client.resync_app_state().await.unwrap().ok);
    assert!(
        client
            .save_contact(SaveContactRequest {
                jid: "7999@s.whatsapp.net".into(),
                full_name: Some("Alice".into()),
                first_name: Some("Alice".into()),
                save_on_primary_addressbook: true,
            })
            .await
            .unwrap()
            .ok
    );
    assert!(client.remove_contact("7999@s.whatsapp.net").await.unwrap().ok);
    assert!(client.set_user_status_mute("7999@s.whatsapp.net", true).await.unwrap().ok);
    assert_eq!(
        client
            .find_by_username("alice", Some("key1"))
            .await
            .unwrap()
            .username
            .as_deref(),
        Some("alice")
    );
    assert!(client.list_bots().await.unwrap().directory["bots"].is_array());
    assert_eq!(
        client.get_own_username().await.unwrap().username.as_deref(),
        Some("mybot")
    );
    assert_eq!(
        client.create_call_link(CallLinkMediaKind::Video).await.unwrap().token,
        "tok123"
    );
    assert!(
        client
            .preview_call_link("tok123", CallLinkMediaKind::Video)
            .await
            .unwrap()
            .is_admin
    );
    assert_eq!(
        client
            .subscribe_channel_live_updates("123@newsletter")
            .await
            .unwrap()
            .ttl_seconds,
        Some(300)
    );

    let admin = AwapiAdminClient::new(&base_url, "admin_tok").unwrap();
    assert_eq!(admin.overview().await.unwrap().server.uptime_secs, 42);
    assert_eq!(
        admin.connect_session("s1").await.unwrap().session_id,
        "s1"
    );
    admin.disconnect_session("s1").await.unwrap();
    admin.logout_session("s1").await.unwrap();
    assert_eq!(
        admin.session_qr("s1").await.unwrap().qr_code.as_deref(),
        Some("QR_DATA")
    );
    assert_eq!(
        admin.pair_session("s1", "79991234567").await.unwrap().pair_code,
        "ABCD-1234"
    );

    assert_eq!(requests.lock().unwrap().len(), 22);
}
