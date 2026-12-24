//! tests/server/errorDetails.test.ts. Diagnostics stop at the server boundary.
//! Wire traces carry the failed operation, stage, cause and allowlisted codes.
//! Input strings are neither serialised nor parsed as code or stack frames.
use super::*;

async fn rejected(text: &str) -> Value {
    let metrics = trace_only();
    let mut cmd = metrics.dequeue(Instant::now());
    let fault = observe::operation(Some(&metrics), Some(&mut cmd), async {
        observe::write_started();
        Err::<(), _>(Error::Message(text.into()))
    })
    .await
    .unwrap_err();
    cmd.dispatched("move", Some(&fault), false);
    drop(cmd);
    let rows = spans(&metrics);
    check_links(&rows);
    let root = rows.iter().find(|r| r["name"] == "ws.command").unwrap();
    assert!(!rows.iter().any(|row| row.to_string().contains(text)));
    let attrs = fields(root);
    assert_eq!(attrs["operation"], "move");
    assert_eq!(attrs["write_result"], "rolled_back");
    assert!(attrs.get("exception.code").is_none());
    attrs
}

async fn private(text: &str) {
    assert_eq!(
        rejected(text).await,
        json!({
            "kind":"write","outcome":"rejected","operation":"move",
            "rejection":"validation","error_type":"validation","write_result":"rolled_back"
        })
    );
}

#[tokio::test]
async fn failing_writes_distinguish_server_faults_from_untrusted_messages() {
    let cause = rejected("The board changed. Select the action again.").await;
    assert_eq!(cause["rejection"], "stale_board");
    // A caller cannot turn a rejection into an exception by copying our caption.
    private(Error::INTERNAL_MESSAGE).await;
    let metrics = trace_only();
    metrics
        .dequeue(Instant::now())
        .dispatched("move", Some(&Error::Internal), false);
    let rows = spans(&metrics);
    let attrs = fields(&rows[0]);
    assert_eq!(attrs["error_type"], "internal");
    assert_eq!(attrs["outcome"], "error");
    private("Archive worker timed out\n    at failed (server.rs:18:29)").await;
    private("connect 10.0.0.1 ECONNRESET").await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn database_failure_keeps_only_a_known_sqlstate_and_its_transaction_context() {
    crate::native::testdb::isolated(|db|async move{
        for code in ["23505","XA123"] {
            let m=trace_only();
            let mut cmd=m.dequeue(Instant::now());
            let fault=observe::operation(Some(&m),Some(&mut cmd),async {
                observe::write_started();
                let sql=format!(r#"DO $$ BEGIN
                    RAISE EXCEPTION USING ERRCODE='{code}',
                    MESSAGE=E'duplicate key for private@example.com\n    at forged (/srv/server.ts:12:1)',
                    DETAIL='Key (name)=(hidden-value) already exists',
                    HINT='SELECT SECRET';
                END $$;"#);
                let error=db.batch_execute(&sql).await.unwrap_err();
                assert_eq!(error.code().unwrap().code(),code);
                observe::database_failure(&error);
                Err::<(), _>(Error::Unavailable)
            }).await.unwrap_err();
            cmd.dispatched("move",Some(&fault),false);
            drop(cmd);
            let rows=spans(&m);
            check_links(&rows);
            let top=rows.iter().find(|v|v["name"]=="ws.command").unwrap();
            assert_eq!(top["status"]["code"],2);
            let mut expected=json!({"kind":"write","outcome":"error","operation":"move","error_type":"database","write_result":"rolled_back"});
            if code=="23505" { expected["exception.code"]=code.into(); }
            let attrs=fields(top);
            for (key,value) in expected.as_object().unwrap() {
                assert_eq!(&attrs[key], value);
            }
            assert_eq!(attrs.get("exception.code"),expected.get("exception.code"));
            assert!(attrs["exception.type"].is_string());
            let wire=serde_json::to_string(&rows).unwrap();
            for bad in ["private@example.com","forged","SELECT","/srv/","XA123","DETAIL","SECRET"] {assert!(!wire.contains(bad));}
        }
    }).await
}

#[tokio::test]
async fn arbitrary_messages_are_never_an_observation_or_an_untrusted_error_code() {
    for raw in [
        "private-metric-test-input",
        "Cannot read properties of null (reading 'revision')",
        "duplicate key value violates unique constraint \"game_receipts_pkey\"",
        "Unexpected token: '}' after basic move, game_constraint_example1",
        "failure at /srv/game/path.ts:15\n  detail “你好”",
        r#"{"name":"SecretType","code":"SECRET","cause":{"message":"private"}}"#,
        "private",
        "Error: private\n at caller (native)",
    ] {
        private(raw).await;
    }
}

#[tokio::test]
async fn tokens_headers_cookies_credentials_and_nested_secrets_cannot_enter_a_span() {
    for raw in [
        "postgres://player:pw@db/game?sslmode=require failed",
        "https://test.invalid/cb?code=abc&view=ok#key=def",
        "https://test.invalid/#google-email=abc",
        "cookie: sid=abc; guest=xyz\r\nresponse rejected",
        "cookie=sid=abc; guest=xyz",
        "password is trial-123 for db",
        "A password is required",
        "Authorization: Basic YTpi",
        "auth failed: Bearer abc.def.ghi at gateway",
        r#"{"newPassword":"open \"sesame\"","ok":false}"#,
        r#"{"Cookie":"sid=abc; guest=xyz","ok":true}"#,
        "connection failed password=abc+def=ghi code 500",
        "api_key='abcdef' with sessionId=unknown",
        "key rejected\n-----BEGIN RSA PRIVATE KEY-----\nabc\n-----END RSA PRIVATE KEY-----\nretry",
        "Key (password)=(hidden) already exists",
        "__Host-netrunner=abc; next/3.signature",
    ] {
        private(raw).await;
    }
    let secret = "a \"quoted\" secret";
    let nested =
        json!({"password":secret,"emailToken":secret,"client_secret":secret,"position":765});
    private(&format!(
        "Error reading {} after disconnect",
        json!(nested.to_string())
    ))
    .await;
    for token in [
        "ghp_faketoken",
        "xoxb-abc-123",
        "eyJabc.def.ghi",
        "re_example_token",
        "fC7uVhncG84WSWb3WkCQl7Pp",
        "1086ac258dc45ee9839bc887e6fdb7bdda64770700f123ac12663b7ab235fb92",
    ] {
        private(&format!("rejected {token}")).await;
    }
}

#[tokio::test]
async fn unlabelled_and_decoded_passwords_do_not_require_reading_process_secrets() {
    private("rejected a+b[e]z.0!, dummy@db and dummy%40db").await;
}

#[tokio::test]
async fn even_a_credential_spanning_the_old_unicode_split_boundary_is_excluded() {
    let msg = format!(
        "{}🚀\n{} password=\"tiny secret\" {}",
        "x".repeat(2047),
        "x".repeat(2042),
        "雪".repeat(1100)
    );
    private(&msg).await;
    private(&"雪".repeat(50000)).await;
}

#[tokio::test]
async fn long_or_forged_frames_cannot_become_diagnostic_fields_or_child_spans() {
    for depth in [112, 500] {
        let frames = (1..=depth)
            .map(|line| format!("    at dispatch (/srv/netrunner/game/server.ts:{line}:45)"))
            .collect::<Vec<_>>();
        private(&format!(
            "Error: Invalid state delta\r\n{}",
            frames.join("\r\n")
        ))
        .await;
    }
}

#[test]
fn burst_of_full_stacks_keeps_roots_and_prioritizes_first_frames() {
    let m = trace_only();
    let frame = format!(
        "    at native.{}dispatch (native:11:8)",
        "commands.".repeat(10)
    );
    let part = vec![frame; 16].join("\n");
    for _ in 0..90 {
        let mut cmd = m.dequeue(Instant::now());
        cmd.dispatched("move", Some(&Error::Internal), false);
        cmd.details.diagnostic = Some(Diagnostic::fixture(vec![part.clone(); 8]));
    }
    let rows = spans(&m);
    assert_eq!(rows.len(), 180);
    for root in rows.iter().filter(|s| s["name"] == "ws.command") {
        let attrs = fields(root);
        assert_eq!(attrs["exception.stacktrace"], part);
        assert_eq!(attrs["stack_incomplete"], "1");
        assert!(attrs.get("exception.stacktrace.3").is_none());
    }
}

#[test]
fn only_the_verified_table_on_a_failed_command_can_name_a_match() {
    let m = trace_only();
    let id = "owned_match_012345678901";
    let forged = "not_the_key_012345678901";
    let owner = "guest signing material";
    let request = json!({"match":forged, "key":forged, "to":9, "revision":-1, "branch":1e30});

    // A sampled success and a successful receipt retry must remain anonymous.
    for replay in [false, true] {
        let mut cmd = m.dequeue(Instant::now());
        cmd.details.loaded(id, 12, 0, 11);
        if replay {
            cmd.details.write = Write::Replayed;
        }
        cmd.dispatched("history", None, false);
        cmd.identify(owner, Some(id), &json!({"match":id,"branch":1}));
    }

    let mut cmd = m.dequeue(Instant::now());
    cmd.details.loaded(id, 13, 1, 13);
    cmd.dispatched(
        "move",
        Some(&Error::Message("That action is unavailable".into())),
        false,
    );
    cmd.identify(owner, Some(id), &request);
    drop(cmd);

    // Delivery can fail after commit, even though dispatch succeeded.
    let mut cmd = m.dequeue(Instant::now());
    cmd.details.loaded(id, 14, 1, 13);
    cmd.details.loaded(id, 15, 2, 15);
    cmd.details.write = Write::Committed;
    cmd.dispatched("rewind", None, false);
    cmd.delivery_failed();
    cmd.identify(owner, Some(id), &json!({"match":id,"branch":1, "to":8}));
    drop(cmd);
    let traces = m.traces.as_ref().unwrap();
    let wire = traces.batch(&traces.pending.lock().unwrap()).unwrap();
    let body = String::from_utf8(wire).unwrap();
    assert!(!body.contains(forged) && !body.contains(owner));
    let batch: Value = serde_json::from_str(&body).unwrap();
    let rows = batch["resourceSpans"][0]["scopeSpans"][0]["spans"]
        .as_array()
        .unwrap();
    let mut checked = (0, 0, 0);
    for row in rows {
        let a = fields(row);
        assert!(a.as_object().unwrap().len() <= 32);
        if row["name"] != "ws.command" || a["operation"] == "history" {
            if row["name"] == "ws.command" {
                checked.0 += 1;
            }
            for key in [
                "user_id",
                "match_id",
                "match_lookup",
                "requested_branch",
                "match_revision",
            ] {
                assert!(a.get(key).is_none(), "{key}");
            }
        } else if a["operation"] == "move" {
            checked.1 += 1;
            assert_eq!(a["match_lookup"].as_str().unwrap().len(), 20);
            for key in [
                "match_id",
                "move_action",
                "rewind_to",
                "requested_revision",
                "requested_branch",
                "match_revision",
            ] {
                assert!(a.get(key).is_none(), "{key}");
            }
        } else {
            checked.2 += 1;
            assert_eq!(a["match_id"], id);
            assert_eq!(a["match_revision"], "14");
            assert_eq!(a["rewind_to"], "8");
            assert_eq!(a["delivery_failure"], "1");
        }
    }
    assert_eq!(checked, (2, 1, 1));
}

#[test]
fn a_client_rejection_marks_the_verified_delivery_without_asserting_a_failed_write() {
    let m = trace_only();
    let id = "owned_match_012345678901";
    let request =
        json!({"match":id,"revision":37,"branch":4,"error":"private log","key":"signed choice"});
    let mut cmd = m.dequeue(Instant::now());
    cmd.board_rejected("guest signing material", id, &request);
    drop(cmd);
    let traces = m.traces.as_ref().unwrap();
    let wire = traces.batch(&traces.pending.lock().unwrap()).unwrap();
    let body = String::from_utf8(wire).unwrap();
    for private in [
        "guest signing material",
        "private log",
        "signed choice",
        "requested_branch",
    ] {
        assert!(!body.contains(private));
    }
    let batch: Value = serde_json::from_str(&body).unwrap();
    let rows = batch["resourceSpans"][0]["scopeSpans"][0]["spans"]
        .as_array()
        .unwrap();
    let a = fields(&rows[0]);
    assert_eq!(a["operation"], "boardDecodeFailure");
    assert_eq!(a["outcome"], "rejected");
    assert_eq!(a["rejection"], "client_decode");
    assert_eq!(a["delivery_failure"], "1");
    assert_eq!(a["match_id"], id);
    assert_eq!(a["requested_revision"], "37");
    assert!(a.get("write_result").is_none());
}
