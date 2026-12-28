//! Only a loopback collector and the suite's private PostgreSQL schema.
//! Exercise the public HTTP parser, socket queue and commit hooks together.
use super::*;
use crate::native::{metrics::sink, rooms::deck::opponent};
use sha2::{Digest, Sha256};
use tokio::{
    net::TcpListener,
    time::{sleep, timeout},
};
use tokio_postgres::Client;
use trace7_command::Side;

async fn collect(
    listener: TcpListener,
    mut stop: tokio::sync::oneshot::Receiver<()>,
) -> (Vec<u8>, Vec<Value>) {
    let mut metrics = Vec::new();
    let mut traces = Vec::new();
    loop {
        let (mut stream, headers, body) = tokio::select! {
            _=&mut stop=>break,
            batch=sink::next_upload(&listener)=>batch,
        };
        if headers.starts_with("post /v1/metrics ") {
            assert!(headers.contains("content-type: application/x-protobuf"));
            metrics.extend_from_slice(&body);
            sink::reply(&mut stream, 200, "").await;
            continue;
        } else {
            assert!(headers.starts_with("post /custom/traces "));
            assert!(headers.contains("content-type: application/json"));
            traces.push(serde_json::from_slice(&body).unwrap());
        }
        sink::reply(&mut stream, 200, "{}").await;
    }
    (metrics, traces)
}

const PRIVATE: &str = "private-metric-test-input";
const UNKNOWN: &str = "unknown_match_0123456789";
const EMAIL: &str = "privatetraceprobe@example.org";
async fn proof(db: &Client, site: &Local, headers: &str, token: &str) {
    let digest = format!("{:x}", Sha256::digest(token));
    db.execute("INSERT INTO email_verifications(token,email,purpose,expires) VALUES($1,$2,'verify',now()+interval '15 minutes')",&[&digest,&EMAIL]).await.unwrap();
    db.batch_execute("BEGIN; LOCK TABLE email_verifications IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let body = json!({"purpose":"verify","emailToken":token}).to_string();
    let request = format!(
        "POST /api/verification-details?probe={PRIVATE} HTTP/1.1\r\n{headers}content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    let ((mut response, _), ()) = tokio::join!(site.http(&request, 200), async {
        timeout(Duration::from_secs(4),async{
            while db.query("SELECT 1 FROM pg_locks WHERE relation='email_verifications'::regclass AND NOT granted AND pg_backend_pid()=ANY(pg_blocking_pids(pid))",&[]).await.unwrap().is_empty(){
                sleep(Duration::from_millis(10)).await;
            }
        }).await.expect("proof lookup did not begin");
        sleep(Duration::from_millis(300)).await;
        db.batch_execute("ROLLBACK").await.unwrap();
    });
    let mut data = Vec::new();
    timeout(Duration::from_secs(2), async {
        while !data.windows(EMAIL.len()).any(|s| s == EMAIL.as_bytes()) {
            assert_ne!(response.read_buf(&mut data).await.unwrap(), 0);
        }
    })
    .await
    .unwrap();
}

async fn rejected(client: &mut Wire, op: &str, id: &str, args: Value, reasons: &[&str]) {
    let reply = request(client, op, id, args).await;
    let msg = reply["error"].as_str().unwrap_or_default().to_lowercase();
    assert!(reasons.iter().any(|r| msg.contains(r)), "{id}: {reply}");
}
async fn ok(client: &mut Wire, op: &str, id: &str, args: Value) -> Value {
    let reply = request(client, op, id, args).await;
    assert!(reply["error"].is_null(), "{id}: {reply}");
    reply["value"].clone()
}
fn child<'a>(spans: &'a [&Value], parent: &Value, name: &str) -> &'a Value {
    let span = spans
        .iter()
        .find(|s| {
            s["name"] == name
                && s["parentSpanId"] == parent["spanId"]
                && s["traceId"] == parent["traceId"]
        })
        .unwrap_or_else(|| panic!("missing {name} under {}", parent["name"]));
    assert!(time(span, "startTimeUnixNano") >= time(parent, "startTimeUnixNano"));
    assert!(time(span, "endTimeUnixNano") <= time(parent, "endTimeUnixNano"));
    span
}
fn time(span: &Value, key: &str) -> u64 {
    span[key].as_str().unwrap().parse().unwrap()
}
fn attrs(row: &Value) -> Value {
    let mut result = json!({});
    for a in row["attributes"].as_array().unwrap() {
        let v = &a["value"];
        result[a["key"].as_str().unwrap()] = v.get("stringValue").unwrap_or(&v["intValue"]).clone();
    }
    result
}

fn verify(
    metrics: &[u8],
    traces: &[Value],
    owner: &str,
    requested: &Value,
    board: &Value,
    private: &[&str],
) {
    let game = board["brief"]["id"].as_str().unwrap();
    assert_eq!(requested["match"], game);
    let reporter = crate::native::reports::reporter(owner);
    let lookup = format!("{:x}", Sha256::digest(UNKNOWN));
    let exported = String::from_utf8_lossy(metrics);
    for expected in [
        "trace7_http_request_duration_seconds",
        "trace7_browser_errors_total",
        "api",
        "2xx",
        "trace7_websocket_connections",
        "trace7_websocket_queue_wait_seconds",
        "trace7_queue_waiting",
        "trace7_queue_busy_seconds_total",
        "trace7_queue_errors_total",
        "trace7_pool_waiting",
        "trace7_pool_in_use",
        "trace7_pool_acquire_seconds",
        "trace7_pool_wait_seconds",
        "trace7_admission_wait_seconds",
        "trace7_database_lock_seconds",
        "trace7_database_connect_seconds",
        "trace7_websocket_command_duration_seconds",
        "trace7_websocket_operation_duration_seconds",
        "playSpeed",
        "rewind",
        "move",
        "trace7_websocket_upgrades_total",
        "trace7_websocket_closes_total",
        "trace7_restores_total",
        "trace7_postgres_commit_duration_seconds",
        "trace7_ai_think_seconds",
        "trace7_ai_attempts_total",
        "trace7_match_duration_seconds",
        "hello",
        "read",
        "write",
        "invalid",
        "rejected",
    ] {
        assert!(exported.contains(expected), "missing {expected}");
    }
    // Allow correlation on failed commands, browser errors and socket lifecycle roots. Scan everything else,
    // including resource attributes, child spans and metrics, for leaks.
    let mut redacted = traces.to_vec();
    for span in redacted
        .iter_mut()
        .flat_map(|b| b["resourceSpans"].as_array_mut().unwrap())
        .flat_map(|r| r["scopeSpans"].as_array_mut().unwrap())
        .flat_map(|s| s["spans"].as_array_mut().unwrap())
    {
        if matches!(
            span["name"].as_str(),
            Some("ws.close" | "ws.reconnect" | "ws.board")
        ) {
            assert!(span["parentSpanId"].is_null());
            assert_eq!(span["kind"], 2);
            span["attributes"].as_array_mut().unwrap().retain(|a| {
                if a["key"] != "match_id" {
                    return true;
                }
                assert_eq!(a["value"]["stringValue"], game);
                false
            });
        } else if span["name"] == "browser.error" {
            span["attributes"].as_array_mut().unwrap().retain(|a| {
                match a["key"].as_str() {
                    Some("match_id") => assert_eq!(a["value"]["stringValue"], game),
                    Some("user_id") => assert_eq!(a["value"]["stringValue"], reporter),
                    _ => return true,
                }
                false
            });
        } else if span["name"] == "ws.command"
            && span["parentSpanId"].is_null()
            && matches!(attrs(span)["outcome"].as_str(), Some("rejected" | "error"))
        {
            span["attributes"].as_array_mut().unwrap().retain(|a| {
                match a["key"].as_str() {
                    Some("match_id") => assert_eq!(a["value"]["stringValue"], game),
                    Some("user_id") => assert_eq!(a["value"]["stringValue"], reporter),
                    Some("match_lookup") => {
                        let value = a["value"]["stringValue"].as_str().unwrap();
                        assert_eq!(value.len(), 20);
                        assert!(value.bytes().all(|b| b.is_ascii_hexdigit()));
                    }
                    _ => return true,
                }
                false
            });
        }
    }
    let wire = serde_json::to_string(&redacted).unwrap();
    for secret in private.iter().copied().chain([
        owner,
        game,
        reporter.as_str(),
        &lookup[..20],
        PRIVATE,
        "Receipt diverged",
        "unrelated-row-data",
        "/api/verification-details",
        EMAIL,
        IP,
        "WITH RECURSIVE",
        "pg_stat_activity",
        "pg_stat_get_activity",
        "pg_backend_pid",
        "pg_postmaster_start_time",
        UNKNOWN,
        "user_id",
        "match_id",
        "match_lookup",
    ]) {
        assert!(
            !exported.contains(secret) && !wire.contains(secret),
            "unsafe telemetry"
        );
    }
    let mut spans = Vec::new();
    for group in traces
        .iter()
        .flat_map(|b| b["resourceSpans"].as_array().unwrap())
    {
        assert_eq!(
            attrs(&group["resource"]),
            json!({"service.name":"trace7","service.namespace":"trace7","service.instance.id":"91b6f99f-8fa2-4d9c-aa23-5c834ae93c02","service.version":"83","deployment.environment.name":"production"})
        );
        spans.extend(group["scopeSpans"][0]["spans"].as_array().unwrap().iter());
    }
    let closed = spans
        .iter()
        .find(|s| s["name"] == "ws.close" && attrs(s)["close_reason"] == "abnormal")
        .unwrap();
    let old = attrs(closed);
    assert_eq!(old["match_id"], game);
    assert_eq!(old["board_state"], "playing");
    assert_eq!(old["ack_revision"], old["match_revision"]);
    assert_eq!(old["socket_id"].as_str().unwrap().len(), 20);
    let resumes: Vec<_> = spans
        .iter()
        .filter(|s| s["name"] == "ws.reconnect")
        .map(|s| attrs(s))
        .collect();
    assert_eq!(resumes.len(), 2);
    assert_eq!(resumes[0]["previous_socket"], old["socket_id"]);
    assert_eq!(resumes[0]["phase"], "hello");
    assert_eq!(resumes[0]["pending_count"], "1");
    assert!(resumes[0].get("match_id").is_none());
    assert_eq!(resumes[1]["previous_socket"], old["socket_id"]);
    assert_eq!(resumes[1]["socket_id"], resumes[0]["socket_id"]);
    assert_ne!(resumes[1]["socket_id"], old["socket_id"]);
    assert_eq!(resumes[1]["phase"], "board");
    assert_eq!(resumes[1]["match_id"], game);
    assert_eq!(resumes[1]["ack_revision"], old["ack_revision"]);
    assert_eq!(resumes[1]["elapsed_ms"], "1456");
    let mut restarts = spans
        .iter()
        .filter(|s| s["name"] == "ws.close")
        .map(|s| attrs(s))
        .filter(|a| a["close_reason"] == "restart");
    let last = restarts.next().expect("missing final peer close");
    assert_eq!(last["socket_id"], resumes[1]["socket_id"]);
    assert_eq!(last["pending_count"], "0");
    assert!(restarts.next().is_none());
    verify_final_connections(metrics);
    let browser: Vec<_> = spans
        .iter()
        .filter(|s| s["name"] == "browser.error")
        .collect();
    assert_eq!(browser.len(), 3);
    let error = |source: &str| {
        **browser
            .iter()
            .find(|s| attrs(s)["source"] == source)
            .unwrap()
    };
    let startup = error("error");
    assert!(startup["parentSpanId"].is_null());
    assert!(attrs(startup)["user_id"].is_null());
    let render = error("react");
    assert!(render["parentSpanId"].is_null());
    assert_eq!(attrs(render)["user_id"], reporter);
    assert_eq!(attrs(render)["match_id"], game);
    assert_eq!(attrs(render)["replay_step"], "7");
    let reply = error("reply");
    assert_eq!(attrs(reply)["user_id"], reporter);
    assert_eq!(attrs(reply)["match_id"], game);
    assert_eq!(attrs(reply)["frame1.module"], "00abcde12345");
    assert!(spans.iter().any(|s| s["name"] == "ws.command"
        && attrs(s)["operation"] == "history"
        && s["traceId"] == reply["traceId"]
        && s["spanId"] == reply["parentSpanId"]));
    let http = spans
        .iter()
        .filter(|s| s["name"] == "http.request" && attrs(s)["operation"] == "verification-details")
        .collect::<Vec<_>>();
    assert_eq!(http.len(), 1);
    let http = http[0];
    assert!(http["parentSpanId"].is_null());
    assert_eq!(
        attrs(http),
        json!({"route":"api","method":"POST","operation":"verification-details","status_class":"2xx","status_code":"200"})
    );
    for name in ["http.read_body", "auth.queue_wait", "http.encode"] {
        child(&spans, http, name);
    }
    let tx = child(
        &spans,
        child(&spans, http, "auth.rate_limit"),
        "db.transaction",
    );
    child(&spans, tx, "db.commit");
    let read = child(&spans, http, "db.email_proof");
    assert!(time(read, "endTimeUnixNano") - time(read, "startTimeUnixNano") > 250_000_000);

    let roots = spans
        .iter()
        .copied()
        .filter(|s| s["name"] == "ws.command")
        .collect::<Vec<_>>();
    let find = |op: &str, outcome: &str| {
        roots
            .iter()
            .copied()
            .find(|s| attrs(s)["operation"] == op && attrs(s)["outcome"] == outcome)
            .unwrap_or_else(|| panic!("missing {op}/{outcome}"))
    };
    let solo = find("solo", "ok");
    assert_eq!(attrs(solo)["slow_commit"], "1");
    assert_eq!(attrs(solo)["write_result"], "committed");
    let tx = child(&spans, solo, "db.transaction");
    child(&spans, solo, "db.pool_wait");
    let auth = child(&spans, tx, "ws.authorize");
    child(&spans, auth, "db.lock");
    child(&spans, tx, "ws.dispatch");
    child(&spans, solo, "ws.publish");
    child(&spans, solo, "ws.reply");
    let commit = child(&spans, tx, "db.commit");
    assert!(time(commit, "endTimeUnixNano") - time(commit, "startTimeUnixNano") > 100_000_000);
    let probe = attrs(commit);
    assert_eq!(probe["commit_probe"], "active");
    assert_eq!(probe["wait_event_type"], "Timeout");
    assert_eq!(probe["wait_event"], "PgSleep");
    for field in ["server_us", "probe_elapsed_us", "probe_lag_us"] {
        let us = probe[field].as_str().unwrap().parse::<u64>().unwrap();
        assert!(us > 0 || field == "probe_lag_us");
    }
    let failure = attrs(find("move", "error"));
    assert_eq!(failure["socket_id"], resumes[1]["socket_id"]);
    let signals: Vec<_> = spans
        .iter()
        .filter(|s| s["name"] == "ws.board")
        .map(|s| attrs(s))
        .collect();
    for signal in &signals {
        assert_eq!(signal["match_id"], game);
        assert_eq!(signal["socket_id"], resumes[1]["socket_id"]);
        assert_eq!(signal["mode"], "solo");
    }
    let refresh = signals.iter().find(|s| s["operation"] == "watch").unwrap();
    assert_eq!(refresh["phase"], "current");
    assert_eq!(refresh["match_revision"], refresh["ack_revision"]);
    let left = signals.iter().find(|s| s["phase"] == "left").unwrap();
    assert_eq!(left["operation"], "move");
    assert_eq!(left["ack_revision"], refresh["ack_revision"]);
    assert_ne!(left["match_revision"], left["ack_revision"]);
    assert_eq!(signals.iter().filter(|s| s["phase"] == "left").count(), 1);
    assert_eq!(failure["error_type"], "database");
    assert_eq!(failure["write_result"], "rolled_back");
    assert_eq!(failure["exception.code"], "P0001");
    assert_eq!(failure["exception.type"], "DatabaseError");
    assert_eq!(failure["exception.message"], "Database operation failed");
    for row in &spans {
        let detail = attrs(row);
        if detail.get("exception.message").is_some() || detail.get("exception.stacktrace").is_some()
        {
            assert_eq!(row["status"]["code"], 2);
            assert!(row.get("parentSpanId").is_none());
        }
    }
    assert_eq!(attrs(find("log", "rejected"))["rejection"], "stale_log");
    let absent = attrs(find("watch", "rejected"));
    assert_eq!(absent["rejection"], "table_unavailable");
    assert!(absent.get("match_id").is_none());
    assert_eq!(absent["match_lookup"], &lookup[..20]);
    assert_eq!(
        attrs(find("rewind", "rejected"))["write_result"],
        "rolled_back"
    );
    assert_eq!(
        attrs(find("abandonHeist", "rejected"))["rejection"],
        "heist_changed"
    );
    let mut rejected = Vec::new();
    for root in roots
        .iter()
        .copied()
        .filter(|r| attrs(r)["operation"] == "move" && attrs(r)["outcome"] == "rejected")
    {
        let a = attrs(root);
        assert_eq!(a["error_type"], "validation");
        assert_eq!(a["write_result"], "rolled_back");
        if a["rejection"] == "stale_board" {
            assert_eq!(a["socket_id"], refresh["socket_id"]);
            assert_eq!(a["match_id"], game);
            assert!(a.get("match_lookup").is_none());
            assert_eq!(a["user_id"], reporter);
            for (field, expected) in [
                ("requested_revision", &requested["revision"]),
                ("requested_branch", &requested["branch"]),
                ("match_revision", &board["brief"]["revision"]),
                ("match_branch", &board["brief"]["branch"]),
                ("match_head", &board["step"]),
            ] {
                assert_eq!(a[field], expected.as_i64().unwrap().to_string(), "{field}");
            }
        } else if a["rejection"] == "missing_receipt" {
            // The authorized watch still names the game before a DB read.
            assert_eq!(a["match_id"], game);
            assert!(a.get("match_revision").is_none());
        }
        rejected.push(a["rejection"].as_str().unwrap().to_owned());
    }
    rejected.sort();
    assert_eq!(rejected, ["match_over", "missing_receipt", "stale_board"]);
    let reads = roots
        .iter()
        .copied()
        .filter(|s| attrs(s)["operation"] == "history" && attrs(s)["outcome"] == "ok")
        .collect::<Vec<_>>();
    assert_eq!(reads.len(), 2);
    assert_ne!(reads[0]["traceId"], reads[1]["traceId"]);
    for root in reads {
        assert!(root["parentSpanId"].is_null());
        assert_eq!(attrs(root)["kind"], "read");
        assert_eq!(
            attrs(child(&spans, root, "ws.queue_wait"))["queue"],
            "archive"
        );
        let tx = child(&spans, root, "db.transaction");
        let dispatch = child(&spans, tx, "ws.dispatch");
        let reconstruction = attrs(child(&spans, dispatch, "game.reconstruct"));
        assert_eq!(reconstruction["reader"], "history");
        assert_eq!(reconstruction["outcome"], "cold");
        assert!(
            reconstruction["steps"]
                .as_str()
                .unwrap()
                .parse::<usize>()
                .unwrap()
                > 1
        );
    }
}

fn verify_final_connections(metrics: &[u8]) {
    use opentelemetry_proto::tonic::{
        collector::metrics::v1::ExportMetricsServiceRequest,
        metrics::v1::{metric::Data, number_data_point::Value::AsInt},
    };
    use prost::Message as _;
    // The collector concatenates uploads. Each adds a ResourceMetrics
    // message, so an earlier zero at startup cannot mask an open peer.
    let batch = ExportMetricsServiceRequest::decode(metrics).unwrap();
    let last = batch.resource_metrics.last().unwrap();
    let data = |name: &str| {
        last.scope_metrics
            .iter()
            .flat_map(|s| &s.metrics)
            .find(|m| m.name == name)
            .unwrap()
            .data
            .as_ref()
            .unwrap()
    };
    let Data::Gauge(active) = data("trace7_websocket_connections") else {
        panic!()
    };
    assert_eq!(active.data_points[0].value, Some(AsInt(0)));
    let Data::Sum(closes) = data("trace7_websocket_closes_total") else {
        panic!()
    };
    let count: i64 = closes
        .data_points
        .iter()
        .map(|p| match p.value {
            Some(AsInt(n)) => n,
            _ => panic!("expected an integer socket count"),
        })
        .sum();
    assert_eq!(count, 2);
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn server_exports_bounded_diagnostics_for_auth_commit_rollback_and_history() {
    replicas(|db, left, _| Box::pin(command_stream(db, left))).await
}

async fn command_stream(db: Client, mut left: Node) {
    let (listener, m) = sink::sink().await;
    let (stop, finish) = tokio::sync::oneshot::channel();
    let collected = tokio::spawn(collect(listener, finish));
    let state = Arc::get_mut(&mut left.0).unwrap();
    state.bind_metrics(&m);
    state.telemetry = Some(m.clone());
    let worker = m.start();
    let (api, server) = Local::start(left, true);
    let mut fault = json!({"source":"error","kind":"TypeError","route":"home",
        "frames":[{"module":"00abcde12345","line":1,"column":20}]});
    for (origin, expected) in [(proxy(HOST, IP), 400), (site(HOST), 204)] {
        let post = format!(
            "POST /browser-error HTTP/1.1\r\n{origin}content-type: application/json\r\ncontent-length: {}\r\n\r\n{fault}",
            fault.to_string().len()
        );
        api.http(&post, expected).await;
    }
    let (_, headers) = api
        .exchange(&format!("/api/account?probe={PRIVATE}"), &site(HOST), 200)
        .await;
    let cookie = headers
        .lines()
        .find_map(|line| line.strip_prefix("set-cookie: __Host-trace7-guest="))
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    assert!(!cookie.is_empty());
    let headers = format!("{}cookie: __Host-trace7-guest={cookie}\r\n", site(HOST));
    let token = "w".repeat(43);
    proof(&db, &api, &headers, &token).await;
    let mut player = api.ws(&headers).await;
    send(
        &mut player,
        json!({"op":"hello","protocol":1,"socketTraces":true}),
    )
    .await;
    let hello = recv(&mut player).await;
    assert!(hello["connectionId"].is_string());
    assert_eq!(hello["browserErrors"], true);
    assert_eq!(hello["socketTraces"], true);
    ok(&mut player, "playSpeed", "speed", json!({"speed":1})).await;
    rejected(
        &mut player,
        "rewind",
        "missing",
        json!({"match":PRIVATE}),
        &["unavailable", "not found", "invalid"],
    )
    .await;
    rejected(
        &mut player,
        PRIVATE,
        "unknown",
        json!({}),
        &["unknown request"],
    )
    .await;
    db.batch_execute(
        "CREATE FUNCTION delay_commit() RETURNS trigger LANGUAGE plpgsql AS $$
            BEGIN PERFORM pg_sleep(0.6); RETURN NEW; END $$;
            CREATE CONSTRAINT TRIGGER delay_commit AFTER INSERT ON native_matches
            DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION delay_commit()",
    )
    .await
    .unwrap();
    let deal = json!({
        "side":"corp","level":1,
        "deck":opponent(&json!("starter-corp"),Side::Corp).unwrap(),
        "enemy":"starter-runner"
    });
    let game = ok(&mut player, "solo", "deal", deal).await;
    db.batch_execute("DROP TRIGGER delay_commit ON native_matches")
        .await
        .unwrap();
    let owner: String = db
        .query_one(
            "SELECT data#>>'{seats,corp,owner}' FROM native_matches WHERE id=$1",
            &[&game.as_str().unwrap()],
        )
        .await
        .unwrap()
        .get(0);
    let opening = ok(&mut player, "watch", "watch", json!({"match":game})).await;
    let mut seen = json!({"match":game,"revision":opening["brief"]["revision"],"hidden":false});
    send(&mut player, json!({"boardSeen":seen})).await;
    ok(&mut player, "playSpeed", "flush", json!({"speed":1})).await;
    drop(player); // TCP loss without a WebSocket close handshake.
    let mut player = api.ws(&headers).await;
    send(
        &mut player,
        json!({"op":"hello","protocol":1,"socketTraces":true,"resumeSocket":{
            "previous":hello["connectionId"],"elapsedMs":1234,"pending":1,"hidden":false
        }}),
    )
    .await;
    let replacement = recv(&mut player).await;
    assert_eq!(replacement["socketTraces"], true);
    let reopened = ok(&mut player, "watch", "renew", json!({"match":game})).await;
    assert_eq!(reopened["brief"]["revision"], seen["revision"]);
    seen["elapsedMs"] = json!(1456);
    seen["pending"] = json!(0);
    send(&mut player, json!({"boardSeen":seen})).await;
    let mut keep = Socket::stamp(&opening);
    keep["key"] = opening["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == "keep")
        .unwrap()["key"]
        .clone();
    let mut bad = keep.clone();
    bad["connectionId"] = PRIVATE.into();
    rejected(
        &mut player,
        "move",
        "unconfirmed",
        bad,
        &["could not confirm"],
    )
    .await;
    rejected(
        &mut player,
        "abandonHeist",
        "not-heist",
        json!({"match":game}),
        &["no longer your current heist"],
    )
    .await;
    rejected(
        &mut player,
        "watch",
        "invisible",
        json!({"match":UNKNOWN}),
        &["unavailable"],
    )
    .await;
    ok(&mut player, "move", "keep", keep.clone()).await;
    let board = timeout(Duration::from_secs(12), async {
        loop {
            let board = ok(&mut player, "watch", "look", json!({"match":game})).await;
            if board["brief"]["revision"].as_i64().unwrap() >= 2 {
                break board;
            }
            sleep(Duration::from_millis(120)).await;
        }
    })
    .await
    .unwrap();
    // Confirm the newer board, then submit the earlier command to
    // distinguish a genuinely stale action from a missed board.
    seen["revision"] = board["brief"]["revision"].clone();
    send(&mut player, json!({"boardSeen":seen})).await;
    let mut stale = keep;
    stale["key"] = PRIVATE.into();
    stale["branch"] = 7.into();
    rejected(
        &mut player,
        "move",
        "stale",
        stale.clone(),
        &["board changed"],
    )
    .await;
    db.batch_execute("CREATE FUNCTION fail_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
           BEGIN RAISE EXCEPTION 'Receipt diverged at revision 37 password=private-metric-test-input'
           USING DETAIL='unrelated-row-data'; END $$;
           CREATE TRIGGER fail_receipt BEFORE INSERT ON receipts FOR EACH ROW EXECUTE FUNCTION fail_receipt()").await.unwrap();
    let mut concede = Socket::stamp(&board);
    concede["key"] = "concede".into();
    rejected(
        &mut player,
        "move",
        "poor",
        concede.clone(),
        &["could not apply this decision"],
    )
    .await;
    db.batch_execute("DROP TRIGGER fail_receipt ON receipts")
        .await
        .unwrap();
    ok(&mut player, "move", "done", concede).await;
    // Navigate before confirming the committed final board. Neither the
    // preceding rollback nor the next watch may count as another commit.
    send(&mut player, json!({"boardSeen":null})).await;
    let mut over = Socket::stamp(&ok(&mut player, "watch", "closed", json!({"match":game})).await);
    over["key"] = "windows".into();
    rejected(&mut player, "move", "closed-move", over, &["match is over"]).await;
    rejected(
        &mut player,
        "log",
        "rewound",
        json!({"match":game,"branch":999,"revision":1}),
        &["rewound"],
    )
    .await;
    let browser_request = "a1".repeat(32);
    for id in [PRIVATE, &browser_request] {
        ok(&mut player, "history", id, json!({"match":game})).await;
    }
    fault["route"] = json!("replay");
    fault["match"] = game.clone();
    fault["step"] = json!(7);
    fault["source"] = json!("react");
    send(&mut player, json!({"browserError":fault})).await;
    fault["source"] = json!("reply");
    fault["request"] = json!(browser_request);
    send(&mut player, json!({"browserError":fault})).await;
    // Reports have no reply and must leave the next game command usable.
    ok(&mut player, "playSpeed", "after", json!({"speed":1})).await;
    // This peer never negotiated handoff. It stays connected until the
    // server closes the remaining sockets after processing accepted work.
    server.sockets.drain().await;
    server.app.stop().await;
    server.task.await.unwrap();
    tokio::join!(
        crate::finish_connections(&server.sockets, tokio::task::JoinSet::new(), Some(worker)),
        async {
            let frame = player.next().await.unwrap().unwrap();
            assert!(matches!(frame, Message::Close(Some(c)) if u16::from(c.code) == 1012));
            player.flush().await.unwrap();
        }
    );
    stop.send(()).unwrap();
    let (metrics, traces) = collected.await.unwrap();
    verify(
        &metrics,
        &traces,
        &owner,
        &stale,
        &board,
        &[
            &token,
            cookie,
            &browser_request,
            hello["connectionId"].as_str().unwrap(),
            replacement["connectionId"].as_str().unwrap(),
        ],
    );
}
