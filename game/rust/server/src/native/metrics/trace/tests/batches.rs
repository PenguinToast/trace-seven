mod browser;
mod errors;
mod hello;
use super::*;
use crate::native::metrics::{ARCHIVE, READ, WRITE};
use serde_json::json;
use std::collections::BTreeSet;

fn spans(metrics: &Metrics) -> Vec<Value> {
    let traces = metrics.traces.as_ref().unwrap();
    let bytes = traces.batch(&traces.pending.lock().unwrap()).unwrap();
    assert!(bytes.len() < 524288);
    let body = String::from_utf8(bytes).unwrap();
    for private in [
        "private-",
        "SECRET",
        "hidden-value",
        "user_id",
        "move_action",
        "match_id",
        "requested_revision",
        "位置",
    ] {
        assert!(!body.contains(private), "leaked {private}");
    }
    let parsed: Value = serde_json::from_str(&body).unwrap();
    let rows = parsed["resourceSpans"][0]["scopeSpans"][0]["spans"]
        .as_array()
        .unwrap();
    for row in rows {
        let attrs = fields(row);
        assert!(attrs.as_object().unwrap().len() <= 32);
        if attrs
            .as_object()
            .unwrap()
            .keys()
            .any(|k| k.starts_with("exception.") || k == "stack_incomplete")
        {
            assert!(row.get("parentSpanId").is_none());
            assert_eq!(row["status"]["code"], 2);
            assert!(attrs["exception.type"].is_string());
            assert!(attrs["exception.message"].is_string());
        }
    }
    rows.clone()
}
pub(super) fn fields(span: &Value) -> Value {
    let mut fields = json!({});
    for a in span["attributes"].as_array().unwrap() {
        let v = &a["value"];
        fields[a["key"].as_str().unwrap()] = v.get("stringValue").unwrap_or(&v["intValue"]).clone();
    }
    fields
}
pub(super) fn check_links(spans: &[Value]) {
    assert!(spans.len() <= 256);
    let mut ids = BTreeSet::new();
    for span in spans {
        assert!(ids.insert(span["spanId"].as_str().unwrap()));
        for (key, len) in [("spanId", 16), ("traceId", 32)] {
            let id = span[key].as_str().unwrap();
            assert_eq!(id.len(), len);
            assert!(
                id.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            );
        }
        assert_eq!(span["flags"], 1);
        let ms = |span: &Value, field: &str| span[field].as_str().unwrap().parse::<u64>().unwrap();
        let start = ms(span, "startTimeUnixNano");
        let end = ms(span, "endTimeUnixNano");
        assert!(end >= start);
        if let Some(id) = span.get("parentSpanId") {
            let parent = spans
                .iter()
                .find(|s| s["spanId"] == *id && s["traceId"] == span["traceId"])
                .unwrap();
            assert!(ms(parent, "startTimeUnixNano") <= start);
            assert!(ms(parent, "endTimeUnixNano") >= end);
        }
    }
}

#[test]
fn sampling_boundary_covers_every_command_even_when_no_labels_are_trusted() {
    let metrics = trace_only();
    let sample = |path: &str, status: Label, micros: u64, wait: u64, roll: f64| {
        let mut cmd = metrics.dequeue(Instant::now());
        cmd.dispatched(path, None, false);
        cmd.wait = Duration::from_micros(wait);
        cmd.outcome = status;
        sample_command(&cmd, Duration::from_micros(micros), false, || roll)
    };
    assert!(!sample("move", "ok", 250000, 100000, 0.005));
    assert!(sample("move", "ok", 250010, 0, 0.99));
    assert!(sample("move", "ok", 0, 100010, 0.99));
    assert!(sample("move", "ok", 0, 0, 0.0049));
    assert!(!sample("invalid", "rejected", 0, 0, 0.01));
    assert!(sample("invalid", "rejected", 0, 0, 0.0099));
    assert!(sample("move", "error", 0, 0, 0.99));
    let names = READ
        .iter()
        .chain(ARCHIVE)
        .chain(WRITE)
        .copied()
        .collect::<BTreeSet<_>>();
    assert!(names.contains("boardDecodeFailure"));
    assert_eq!(names.len(), 69);
    for op in names {
        assert!(sample(op, "rejected", 1000, 1000, 0.99));
        assert!(sample(op, "disconnected", 1000, 1000, 0.99));
        assert_eq!(
            sample(op, "ok", 1000, 1000, 0.99),
            matches!(op, "history" | "log" | "rewind")
        );
    }
    assert!(!sample_http("health", "2xx", 1000., || 0.));
    assert!(sample_http("health", "5xx", 1., || 0.99));
    assert!(sample_http("api", "aborted", 1., || 0.99));
    assert!(!sample_http("api", "2xx", 250., || 0.005));
    assert!(sample_http("api", "2xx", 250.01, || 0.99));
    assert!(!sample_http("api", "4xx", 1., || 0.01));
    assert!(sample_http("api", "4xx", 1., || 0.0099));
}

#[tokio::test]
async fn receipts_and_validation_survive_ordinary_traffic_with_private_inputs_removed() {
    let m = trace_only();
    for _ in 0..256 {
        m.http("GET", "asset", 200, 300., None);
    }
    for (path, reason) in [
        (
            "solo",
            "You have 16 open matches. Finish or concede one to free a slot.",
        ),
        ("postPuzzleComment", "Comment too long"),
    ] {
        let mut cmd = m.dequeue(Instant::now());
        let rejected = observe::operation(Some(&m), Some(&mut cmd), async {
            observe::write_started();
            Err::<(), _>(Error::from(reason))
        })
        .await;
        if path == "solo" {
            cmd.solo(&json!({"puzzle":"private-puzzle","puzzleKey":"private-link"}));
        }
        cmd.dispatched(path, rejected.as_ref().err(), false);
    }
    for replay in [true, false] {
        let mut cmd = m.dequeue(Instant::now());
        observe::operation(Some(&m), Some(&mut cmd), async {
            observe::write_started();
            if replay {
                observe::replayed()
            } else {
                observe::retry();
                observe::commit(observe::start(), false);
            }
            Ok::<(), Error>(())
        })
        .await
        .unwrap();
        cmd.dispatched("move", None, false);
    }
    let rows = spans(&m);
    let roots = rows
        .iter()
        .filter(|r| r["name"] == "ws.command")
        .map(fields)
        .collect::<Vec<_>>();
    assert_eq!(
        roots
            .iter()
            .map(|r| r["operation"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["solo", "postPuzzleComment", "move", "move"]
    );
    assert_eq!(roots[0]["solo_mode"], "puzzle");
    assert_eq!(roots[0]["rejection"], "open_limit");
    assert_eq!(roots[1]["rejection"], "validation");
    assert_eq!(roots[1]["error_type"], "validation");
    assert_eq!(roots[1]["write_result"], "rolled_back");
    assert_eq!(roots[2]["write_result"], "replayed");
    assert_eq!(roots[3]["write_result"], "committed");
    assert_eq!(roots[3]["reconnect"], "retry");
}

#[tokio::test]
async fn opponent_timer_expiry_is_not_a_failed_decision() {
    let m = trace_only();
    for writing in [false, true] {
        let cancelled = observe::operation(Some(&m), None, async {
            observe::Restore::new().success();
            if writing {
                observe::write_started();
            }
            Err::<(), _>(Error::Expired)
        })
        .await;
        assert!(matches!(cancelled, Err(Error::Expired)));
    }
    for error in [
        Error::Unavailable,
        Error::Internal,
        Error::from("private-opponent-error"),
    ] {
        observe::operation(Some(&m), None, async {
            observe::write_started();
            Err::<(), _>(error)
        })
        .await
        .unwrap_err();
    }
    let rows = spans(&m);
    assert_eq!(rows.len(), 3);
    for (root, kind) in rows.iter().zip(["database", "opponent", "opponent"]) {
        assert_eq!(root["name"], "game.job");
        assert_eq!(root["status"]["code"], 2);
        assert_eq!(fields(root)["error_type"], kind);
        assert_eq!(fields(root)["write_result"], "rolled_back");
    }
}

#[tokio::test]
async fn committed_delivery_failure_is_distinct_from_disconnected_dispatch_and_opponent_error() {
    let m = trace_only();
    let mut delivery = m.dequeue(Instant::now());
    observe::operation(Some(&m), Some(&mut delivery), async {
        observe::write_started();
        for _ in 0..35 {
            observe::Restore::new().success();
        }
        observe::commit(observe::start(), false);
        Ok::<(), Error>(())
    })
    .await
    .unwrap();
    delivery.dispatched("move", None, true);
    drop(delivery);
    m.dequeue(Instant::now())
        .dispatched("move", Some(&Error::Expired), true);
    observe::operation(Some(&m), None, async { Ok(()) })
        .await
        .unwrap();
    let failed = observe::operation(Some(&m), None, async {
        Err::<(), _>("private-opponent-error".into())
    })
    .await;
    assert!(matches!(failed, Err(Error::Message(s)) if s == "private-opponent-error"));
    let rows = spans(&m);
    let roots = rows
        .iter()
        .filter(|s| s.get("parentSpanId").is_none())
        .collect::<Vec<_>>();
    assert_eq!(
        roots
            .iter()
            .map(|r| r["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["ws.command", "ws.command", "game.job"]
    );
    let delivery = fields(roots[0]);
    assert_eq!(delivery["outcome"], "ok");
    assert_eq!(delivery["write_result"], "committed");
    assert_eq!(delivery["delivery_failure"], "1");
    assert_eq!(delivery["truncated"], "1");
    assert!(rows.iter().any(|r| r["name"] == "db.commit"));
    assert_eq!(fields(roots[1])["outcome"], "disconnected");
    assert_eq!(fields(roots[1])["operation"], "move");
    assert_eq!(fields(roots[2])["operation"], "bot");
    assert_eq!(fields(roots[2])["error_type"], "opponent");
    check_links(&rows);
}

#[tokio::test]
async fn bulk_failures_keep_every_span_without_exporting_caller_text() {
    for (count, diagnostic) in [
        (140, "Unexpected decision 42\nprivate-stack".repeat(540)),
        (72, "位置 🎲 ".repeat(540)),
    ] {
        let m = trace_only();
        for _ in 0..count {
            let failed = observe::operation(Some(&m), None, async {
                Err::<(), _>(Error::Message(diagnostic.clone()))
            })
            .await;
            assert!(matches!(failed, Err(Error::Message(s)) if s == diagnostic));
        }
        let batch = spans(&m);
        assert_eq!(batch.len(), count);
        for row in &batch {
            assert_eq!(row["status"]["code"], 2);
            let attrs = fields(row);
            assert_eq!(attrs["operation"], "bot");
            assert_eq!(attrs["error_type"], "opponent");
            assert!(attrs["exception.type"].is_string());
        }
    }
}

#[tokio::test]
async fn read_waits_and_timing_remain_local_to_their_request_during_overflow() {
    let m = trace_only();
    m.dequeue(Instant::now()).dispatched("rewind", None, false);
    let mut history = m.dequeue(Instant::now());
    observe::operation(Some(&m), Some(&mut history), async {
        observe::reconstructed(observe::start(), "history", false, 8000);
        for _ in 0..80 {
            observe::Restore::new().success();
        }
        observe::commit(observe::start(), false);
        Ok(())
    })
    .await
    .unwrap();
    history.dispatched("history", None, false);
    drop(history);
    m.dequeue(Instant::now()).dispatched("history", None, false);
    m.dequeue(Instant::now()).dispatched("rewind", None, false);
    m.http("private-trace-value", "private-trace-value", 500, 12., None);
    for _ in 0..300 {
        m.http("GET", "asset", 200, 300., None);
    }
    m.dequeue(Instant::now())
        .dispatched("private-trace-value", Some(&Error::Unavailable), false);
    let rows = spans(&m);
    check_links(&rows);
    let roots = rows
        .iter()
        .filter(|r| r["name"] == "ws.command")
        .collect::<Vec<_>>();
    assert_eq!(roots.len(), 5);
    assert_eq!(roots[4]["status"]["code"], 2);
    assert_eq!(fields(roots[4])["error_type"], "database");
    assert_eq!(fields(roots[1])["truncated"], "1");
    let http = rows
        .iter()
        .find(|r| r["name"] == "http.request" && r["status"]["code"] == 2)
        .unwrap();
    let mut attrs = fields(http);
    assert_eq!(attrs["exception.type"], "SystemError");
    assert_eq!(attrs["exception.message"], "HTTP request failed");
    attrs
        .as_object_mut()
        .unwrap()
        .retain(|k, _| !k.starts_with("exception.") && k != "stack_incomplete");
    assert_eq!(
        attrs,
        json!({"method":"other","route":"other","operation":"other","status_class":"5xx","status_code":"500"})
    );
    let reconstruct = rows
        .iter()
        .find(|r| r["name"] == "game.reconstruct")
        .unwrap();
    assert_eq!(reconstruct["parentSpanId"], roots[1]["spanId"]);
    assert_eq!(fields(reconstruct)["steps"], "8000");
    assert!(rows.iter().any(|r| r["name"] == "db.commit"));
    for (i, lane) in ["game", "archive", "archive", "game", "game"]
        .iter()
        .enumerate()
    {
        let wait = rows
            .iter()
            .find(|r| r["name"] == "ws.queue_wait" && r["traceId"] == roots[i]["traceId"])
            .unwrap();
        assert_eq!(fields(wait)["queue"], *lane);
    }
}

#[tokio::test]
async fn cancellation_freezes_only_its_own_account_timers_before_the_late_commit() {
    let m = trace_only();
    let aborted = capture::Http::new(&m, "POST", "api", Some("login"));
    let active = aborted.capture();
    let (ready, ready_rx) = tokio::sync::oneshot::channel();
    let (done, done_rx) = tokio::sync::oneshot::channel();
    let work = tokio::spawn(active.scope(async move {
        let transaction = capture::step("db.transaction");
        let _lock = transaction.child("db.lock");
        ready.send(()).unwrap();
        done_rx.await.unwrap();
        let _late = capture::step("db.save");
        Err::<(), _>("private-failure")
    }));
    ready_rx.await.unwrap();
    let other = capture::Http::new(&m, "GET", "api", None);
    other
        .capture()
        .scope(async {
            let _step = capture::step("auth.google");
        })
        .await;
    drop(aborted);
    other.finish(503);
    done.send(()).unwrap();
    assert_eq!(work.await.unwrap(), Err("private-failure"));
    let rows = spans(&m);
    check_links(&rows);
    assert_eq!(
        rows.iter()
            .map(|row| row["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "http.request",
            "db.transaction",
            "db.lock",
            "http.request",
            "auth.google"
        ]
    );
    assert_eq!(
        fields(&rows[0]),
        json!({"method":"POST","route":"api","operation":"login","status_class":"aborted"})
    );
    assert_eq!(fields(&rows[3])["operation"], "other");
    assert_ne!(rows[0]["traceId"], rows[3]["traceId"]);
    assert_eq!(rows[4]["parentSpanId"], rows[3]["spanId"]);
    assert_eq!(rows[1]["parentSpanId"], rows[0]["spanId"]);
    assert_eq!(rows[2]["parentSpanId"], rows[1]["spanId"]);
    for child in &rows[1..=2] {
        assert_eq!(child["endTimeUnixNano"], rows[0]["endTimeUnixNano"]);
        assert_eq!(fields(child)["incomplete"], "1");
    }
}

#[tokio::test]
async fn archive_read_preserves_clock_and_failing_parent_across_async_boundaries() {
    let bypass = observe::operation(None, None, async { Ok(observe::start().is_none()) }).await;
    assert!(bypass.unwrap());
    let m = trace_only();
    let mut cmd = m.dequeue(Instant::now());
    let mut elapsed = Duration::ZERO;
    let result = observe::operation(Some(&m), Some(&mut cmd), async {
        let result = observe::read_span("db.transaction", async {
            observe::read_span("ws.dispatch", async {
                let start = observe::start().unwrap();
                tokio::time::sleep(Duration::from_millis(3)).await;
                elapsed = start.elapsed();
                observe::reconstructed(Some(start), "log", false, 47);
                Err::<(), _>("private-error")
            })
            .await
        })
        .await;
        assert_eq!(result, Err("private-error"));
        Ok("private-reply")
    })
    .await;
    assert_eq!(result.unwrap(), "private-reply");
    cmd.dispatched("log", Some(&Error::Unavailable), false);
    drop(cmd);
    let rows = spans(&m);
    check_links(&rows);
    assert_eq!(
        rows.iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "ws.command",
            "ws.queue_wait",
            "db.transaction",
            "ws.dispatch",
            "game.reconstruct"
        ]
    );
    assert!(rows.iter().all(|s| s["traceId"] == rows[0]["traceId"]));
    for (child, parent) in [(2, 0), (3, 2), (4, 3)] {
        assert_eq!(rows[child]["parentSpanId"], rows[parent]["spanId"]);
    }
    assert_eq!(rows[2]["status"]["code"], 2);
    assert_eq!(rows[3]["status"]["code"], 2);
    assert_eq!(fields(&rows[0])["error_type"], "database");
    assert_eq!(fields(&rows[4])["steps"], "47");
    let clock = |key: &str| rows[4][key].as_str().unwrap().parse::<u128>().unwrap();
    assert!(clock("endTimeUnixNano") - clock("startTimeUnixNano") >= elapsed.as_nanos());
}

#[tokio::test]
async fn replay_pages_and_lock_queries_leave_room_for_outcome_and_delivery() {
    use crate::native::spans::Span;
    let m = trace_only();
    let mut command = m.dequeue(Instant::now());
    let mut calls = 0;
    observe::operation(
        Some(&m),
        Some(&mut command),
        Span::TRANSACTION.run(async {
            for _ in 0..80 {
                for stage in [Span::LOCK, Span::REPLAY, Span::EXPAND] {
                    stage
                        .wait(async {
                            calls += 1;
                        })
                        .await;
                }
            }
            observe::reconstructed(observe::start(), "history", false, 8192);
            observe::commit(observe::start(), false);
            Ok::<(), Error>(())
        }),
    )
    .await
    .unwrap();
    command.dispatched("history", None, false);
    drop(command.phase("ws.publish"));
    drop(command.phase("ws.reply"));
    drop(command);
    let rows = spans(&m);
    assert_eq!(calls, 240);
    assert!(rows.len() <= MAX_SPANS);
    assert_eq!(fields(&rows[0])["truncated"], "1");
    for name in ["game.reconstruct", "db.commit", "ws.publish", "ws.reply"] {
        assert_eq!(rows.iter().filter(|s| s["name"] == name).count(), 1);
    }
    check_links(&rows);
}
