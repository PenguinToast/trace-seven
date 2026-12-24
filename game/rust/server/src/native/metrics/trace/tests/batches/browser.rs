use super::*;
use crate::native::metrics::{BrowserError, BrowserFrame, BrowserParent};

fn report() -> BrowserError {
    BrowserError {
        kind: "TypeError",
        source: "reply",
        route: "replay",
        step: Some(5),
        user_id: None,
        match_id: None,
        match_lookup: None,
        frames: vec![BrowserFrame {
            module: 0x001234abcdef,
            line: 3,
            column: 1234,
        }],
    }
}

#[test]
fn a_sampled_reply_links_after_flush_without_resending_the_command() {
    let m = trace_only();
    let mut cmd = m.dequeue(Instant::now());
    cmd.dispatched("history", None, false);
    let parent = cmd.browser_parent().unwrap();
    drop(cmd);
    let previous = spans(&m);
    assert_eq!(previous[0]["name"], "ws.command");
    *m.traces.as_ref().unwrap().pending.lock().unwrap() = Pending::default();
    m.browser_error(report(), Some(&parent));
    let rows = spans(&m);
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row["name"], "browser.error");
    assert_eq!(row["traceId"], previous[0]["traceId"]);
    assert_eq!(row["parentSpanId"], previous[0]["spanId"]);
    assert_ne!(row["spanId"], row["parentSpanId"]);
    assert_eq!(row["status"]["code"], 2);
    assert_eq!(
        fields(row),
        json!({
            "error_type":"TypeError", "source":"reply", "route":"replay", "replay_step":"5",
            "frame1.module":"001234abcdef", "frame1.line":"3", "frame1.column":"1234"
        })
    );
}

#[test]
fn a_deferred_reply_is_promoted_only_once_without_command_diagnostics() {
    let m = trace_only();
    let parent = BrowserParent::default();
    parent.defer(
        Root::Command {
            kind: "write",
            operation: "move",
            outcome: "ok",
            rejection: "other",
            lane: "game",
            queue_depth: 1,
            blocked_by: "read",
            blocked_by_operation: None,
            wait: Duration::from_millis(1),
        },
        Instant::now(),
        Duration::from_millis(20),
        Write::Committed,
    );
    m.browser_error(report(), Some(&parent));
    m.browser_error(report(), Some(&parent));
    let rows = spans(&m);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0]["name"], "ws.command");
    assert_eq!(
        fields(&rows[0]),
        json!({"kind":"write", "operation":"move", "outcome":"ok", "truncated":"1", "write_result":"committed"})
    );
    assert_eq!(rows[1]["name"], "ws.queue_wait");
    for row in &rows[2..] {
        assert_eq!(row["name"], "browser.error");
        assert_eq!(row["traceId"], rows[0]["traceId"]);
        assert_eq!(row["parentSpanId"], rows[0]["spanId"]);
    }
}

#[test]
fn standalone_reports_are_bounded_and_preserve_capacity_for_server_errors() {
    let m = trace_only();
    for _ in 0..BATCH {
        m.browser_error(report(), None);
    }
    let rows = spans(&m);
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| r.get("parentSpanId").is_none()));
    assert!(rows.iter().all(|r| r["kind"] == 1));
    assert_ne!(rows[0]["traceId"], rows[1]["traceId"]);
    let traces = m.traces.as_ref().unwrap();
    assert_eq!(traces.pending.lock().unwrap().dropped, (BATCH - 4) as i64);
    m.http("GET", "api", 500, 1., None);
    assert_eq!(spans(&m)[4]["name"], "http.request");
}
