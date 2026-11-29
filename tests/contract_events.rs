use awapi_client::{
    AwapiEvent, ChatPresenceKind, MediaKind, ReceiptKind, Scope, SessionRecord, SessionState,
    UpdateSessionRequest,
};

#[test]
fn deserializes_all_awapi_event_variants() {
    let samples = [
        r#"{
            "type": "session_status",
            "session_id": "sess-1",
            "state": "connected",
            "qr_code": null,
            "pair_code": null,
            "reason": null,
            "timestamp": "2026-11-28T10:00:00Z"
        }"#,
        r#"{
            "type": "message",
            "id": "MSG123",
            "session_id": "sess-1",
            "chat_jid": "123456789@lid",
            "sender_jid": "123456789@lid",
            "sender_pn": "79991234567",
            "push_name": "Alice",
            "from_me": false,
            "is_group": false,
            "timestamp": "2026-11-28T10:01:00Z",
            "reply_to_id": null,
            "mentioned_jids": [],
            "text": "!ping",
            "media": null,
            "location": null,
            "poll": null
        }"#,
        r#"{
            "type": "message",
            "id": "MSG124",
            "session_id": "sess-1",
            "chat_jid": "120363000000000000@g.us",
            "sender_jid": "79991234567@s.whatsapp.net",
            "sender_pn": "79991234567",
            "push_name": "Bob",
            "from_me": false,
            "is_group": true,
            "timestamp": "2026-11-28T10:02:00Z",
            "reply_to_id": "MSG123",
            "mentioned_jids": ["79990000000@s.whatsapp.net"],
            "text": null,
            "media": {
                "kind": "audio",
                "mimetype": "audio/ogg; codecs=opus",
                "filename": null,
                "size": 12345,
                "caption": null,
                "is_voice_note": true,
                "media_handle": "abc.def"
            },
            "location": null,
            "poll": null
        }"#,
        r#"{
            "type": "reaction",
            "session_id": "sess-1",
            "chat_jid": "123456789@lid",
            "sender_jid": "123456789@lid",
            "sender_pn": null,
            "target_message_id": "MSG123",
            "emoji": "👍",
            "from_me": false,
            "timestamp": "2026-11-28T10:03:00Z"
        }"#,
        r#"{
            "type": "reaction",
            "session_id": "sess-1",
            "chat_jid": "123456789@lid",
            "sender_jid": "123456789@lid",
            "sender_pn": null,
            "target_message_id": "MSG123",
            "emoji": "",
            "from_me": false,
            "timestamp": "2026-11-28T10:03:05Z"
        }"#,
        r#"{
            "type": "message_edited",
            "session_id": "sess-1",
            "chat_jid": "79991234567@s.whatsapp.net",
            "sender_jid": "79991234567@s.whatsapp.net",
            "message_id": "MSG123",
            "new_text": "edited text",
            "timestamp": "2026-11-28T10:04:00Z"
        }"#,
        r#"{
            "type": "message_deleted",
            "session_id": "sess-1",
            "chat_jid": "79991234567@s.whatsapp.net",
            "sender_jid": "79991234567@s.whatsapp.net",
            "message_id": "MSG123",
            "timestamp": "2026-11-28T10:05:00Z"
        }"#,
        r#"{
            "type": "receipt",
            "session_id": "sess-1",
            "chat_jid": "79991234567@s.whatsapp.net",
            "sender_jid": "79991234567@s.whatsapp.net",
            "kind": "read",
            "message_ids": ["MSG123", "MSG124"],
            "timestamp": "2026-11-28T10:06:00Z"
        }"#,
        r#"{
            "type": "chat_presence",
            "session_id": "sess-1",
            "chat_jid": "79991234567@s.whatsapp.net",
            "sender_jid": "79991234567@s.whatsapp.net",
            "state": "composing",
            "timestamp": "2026-11-28T10:07:00Z"
        }"#,
        r#"{
            "type": "call",
            "session_id": "sess-1",
            "call_id": "CALL123",
            "from_jid": "79991234567@s.whatsapp.net",
            "call_creator_jid": "79991234567@s.whatsapp.net",
            "action": "offer",
            "is_video": true,
            "timestamp": "2026-11-28T10:08:00Z"
        }"#,
        r#"{
            "type": "lagged",
            "skipped": 42
        }"#,
        r#"{
            "type": "future_server_event",
            "foo": "bar"
        }"#,
    ];

    let parsed: Vec<AwapiEvent> = samples
        .iter()
        .map(|s| serde_json::from_str(s).expect("valid AwapiEvent json"))
        .collect();

    assert!(matches!(
        parsed[0],
        AwapiEvent::SessionStatus {
            state: SessionState::Connected,
            ..
        }
    ));
    match &parsed[1] {
        AwapiEvent::Message(m) => {
            assert_eq!(m.text(), Some("!ping"));
            assert_eq!(m.sender_pn.as_deref(), Some("79991234567"));
        }
        other => panic!("unexpected: {other:?}"),
    }
    match &parsed[2] {
        AwapiEvent::Message(m) => {
            let media = m.media.as_ref().unwrap();
            assert_eq!(media.kind, MediaKind::Audio);
            assert!(media.is_voice_note);
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert!(matches!(&parsed[3], AwapiEvent::Reaction(r) if r.emoji == "👍"));
    assert!(matches!(&parsed[4], AwapiEvent::Reaction(r) if r.emoji.is_empty()));
    assert!(matches!(&parsed[5], AwapiEvent::MessageEdited(e) if e.new_text.as_deref() == Some("edited text")));
    assert!(matches!(&parsed[6], AwapiEvent::MessageDeleted(_)));
    assert!(matches!(&parsed[7], AwapiEvent::Receipt(r) if r.kind == ReceiptKind::Read));
    assert!(matches!(&parsed[8], AwapiEvent::ChatPresence(p) if p.state == ChatPresenceKind::Composing));
    assert!(matches!(&parsed[9], AwapiEvent::Call(c) if c.call_id == "CALL123" && c.is_video && c.action == "offer"));
    assert!(matches!(&parsed[10], AwapiEvent::Lagged { skipped: 42 }));
    assert!(matches!(&parsed[11], AwapiEvent::Unknown));
}

#[test]
fn deserializes_v0_1_2_models_and_serializes_patch() {
    let session_json = r#"{
        "id": "sess_1",
        "name": "Bot",
        "phone_jid": null,
        "proxy_url": null,
        "webhook_url": null,
        "webhook_secret": null,
        "webhook_events": [],
        "settings": {
            "sync_history": false,
            "emit_offline_history": false,
            "ignore_from_me": true,
            "auto_connect": true
        },
        "s3_config": {
            "endpoint": "https://s3.example.com",
            "bucket": "wa-media",
            "region": "us-east-1",
            "access_key": "AKIA",
            "public_url_prefix": null,
            "enabled": true
        },
        "created_at": "2026-11-28T10:00:00Z",
        "updated_at": "2026-11-28T10:00:00Z"
    }"#;
    let session: SessionRecord = serde_json::from_str(session_json).unwrap();
    assert_eq!(session.s3_config.as_ref().unwrap().bucket, "wa-media");

    let scope: Scope = serde_json::from_str(r#""contacts:manage""#).unwrap();
    assert_eq!(scope, Scope::ContactsManage);

    let patch = UpdateSessionRequest {
        name: Some("Renamed".into()),
        ..Default::default()
    };
    let patch_json = serde_json::to_value(&patch).unwrap();
    assert_eq!(patch_json, serde_json::json!({"name": "Renamed"}));
}

#[test]
fn event_and_message_helpers_work() {
    let ev: AwapiEvent = serde_json::from_str(
        r#"{
            "type": "message",
            "id": "MSG200",
            "session_id": "sess-1",
            "chat_jid": "120363000000000000@g.us",
            "sender_jid": "79991234567@s.whatsapp.net",
            "sender_pn": null,
            "push_name": "Bob",
            "from_me": false,
            "is_group": true,
            "timestamp": "2026-11-28T10:02:00Z",
            "reply_to_id": "MSG123",
            "mentioned_jids": ["79990000000:1@s.whatsapp.net"],
            "text": null,
            "media": {
                "kind": "audio",
                "mimetype": "audio/ogg; codecs=opus",
                "filename": null,
                "size": 12345,
                "caption": null,
                "is_voice_note": true,
                "media_handle": "abc.def"
            },
            "location": null,
            "poll": null
        }"#,
    )
    .unwrap();

    assert_eq!(ev.session_id(), Some("sess-1"));
    let msg = ev.as_message().unwrap();
    assert!(msg.is_reply());
    assert!(msg.has_media());
    assert!(msg.is_voice_note());
    assert!(msg.is_mentioned("79990000000"));
    assert!(!msg.is_mentioned("79991111111"));
    assert_eq!(msg.sender_phone(), Some("79991234567"));

    let lagged: AwapiEvent = serde_json::from_str(r#"{"type":"lagged","skipped":3}"#).unwrap();
    assert_eq!(lagged.session_id(), None);
    assert!(lagged.as_message().is_none());
}


#[test]
fn deserializes_v0_4_1_events_and_secret() {
    let event_msg = r#"{
        "type": "message",
        "id": "EVT1",
        "session_id": "sess-1",
        "chat_jid": "120363012345678901@g.us",
        "sender_jid": "79991234567@s.whatsapp.net",
        "sender_pn": null,
        "push_name": "Alice",
        "from_me": false,
        "is_group": true,
        "timestamp": "2026-11-28T10:10:00Z",
        "reply_to_id": null,
        "mentioned_jids": [],
        "text": null,
        "media": null,
        "location": null,
        "poll": null,
        "event": {
            "name": "Weekly Sync",
            "start_time": 1735689600,
            "is_scheduled_call": true
        }
    }"#;
    let parsed_msg: AwapiEvent = serde_json::from_str(event_msg).expect("valid event message");
    assert_eq!(parsed_msg.as_message().unwrap().event.as_ref().unwrap().name, "Weekly Sync");

    let rsvp = r#"{
        "type": "event_response",
        "session_id": "sess-1",
        "chat_jid": "120363012345678901@g.us",
        "sender_jid": "79991234567@s.whatsapp.net",
        "sender_pn": null,
        "event_message_id": "EVT1",
        "event_creator_jid": null,
        "enc_payload_b64": "AAAA",
        "enc_iv_b64": "BBBB",
        "timestamp": "2026-11-28T10:11:00Z"
    }"#;
    let parsed_rsvp: AwapiEvent = serde_json::from_str(rsvp).expect("valid event_response");
    assert!(matches!(parsed_rsvp, AwapiEvent::EventResponse(_)));

    let sent: awapi_client::types::MessageSentResponse = serde_json::from_str(
        r#"{"message_id":"M1","chat_jid":"c@s.whatsapp.net","timestamp":"2026-11-28T10:00:00Z","message_secret":"deadbeef"}"#,
    )
    .unwrap();
    assert_eq!(sent.message_secret.as_deref(), Some("deadbeef"));
}
