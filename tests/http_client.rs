use std::sync::{Arc, Mutex};

use awapi_client::{
    AddProxyRequest, AwapiAdminClient, AwapiClient, AwapiError, BlockUserRequest, CallEvent,
    CheckUsersRequest, PairCodeRequest, RejectCallRequest, S3ConfigResponse,
    UpdateProxyRequest, UpdateS3ConfigRequest, UpdateSessionRequest, UpdateWebhookRequest,
    UserInfoRequest,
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
