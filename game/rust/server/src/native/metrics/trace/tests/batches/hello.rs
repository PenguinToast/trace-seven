use super::*;
use crate::native::{account::HelloError, peer::HelloFailure};

fn hello(failure: Option<HelloFailure>) -> Value {
    let metrics = trace_only();
    let mut cmd = metrics.dequeue(Instant::now());
    // Only successful handshakes need an artificial wait to force sampling.
    if failure.is_none() {
        cmd.wait = Duration::from_millis(101);
    }
    cmd.hello(failure);
    drop(cmd);
    let rows = spans(&metrics);
    check_links(&rows);
    let root = rows.iter().find(|row| row["name"] == "ws.command").unwrap();
    fields(root)
}

#[test]
fn hello_distinguishes_auth_rejections_from_service_errors() {
    use HelloFailure::*;
    assert_eq!(
        hello(None),
        json!({"kind":"hello","operation":"hello","outcome":"ok"})
    );
    for (failure, reason) in [
        (Protocol, "protocol"),
        (RateLimit, "rate_limit"),
        (Account(HelloError::Origin), "origin"),
        (Account(HelloError::Session), "session"),
        (Account(HelloError::MissingGuest), "missing_guest"),
        (Account(HelloError::InvalidGuest), "invalid_guest"),
        (Account(HelloError::Claimed), "claimed"),
    ] {
        assert_eq!(
            hello(Some(failure)),
            json!({
                "kind":"hello","operation":"hello","outcome":"rejected",
                "error_type":"validation","rejection":reason
            })
        );
    }
    assert_eq!(
        HelloError::Session.message(),
        HelloError::Database.message()
    );
    for (failure, cause, exception) in [
        (Pool, "database", "DatabaseError"),
        (Account(HelloError::Database), "database", "DatabaseError"),
        (Connection, "internal", "Error"),
    ] {
        let attrs = hello(Some(failure));
        assert_eq!(attrs["kind"], "hello");
        assert_eq!(attrs["operation"], "hello");
        assert_eq!(attrs["outcome"], "error");
        assert_eq!(attrs["error_type"], cause);
        assert_eq!(attrs["exception.type"], exception);
        assert!(attrs.get("rejection").is_none());
    }
}

#[test]
fn a_reconnect_loop_keeps_one_fast_example_per_reason_per_batch() {
    let m = trace_only();
    for _ in 0..150 {
        let mut cmd = m.dequeue(Instant::now());
        cmd.started = Instant::now();
        cmd.hello(Some(HelloFailure::Account(HelloError::MissingGuest)));
    }
    m.dequeue(Instant::now())
        .hello(Some(HelloFailure::RateLimit));
    let rows = spans(&m);
    let reasons: Vec<_> = rows
        .iter()
        .filter(|row| row["name"] == "ws.command")
        .map(|row| fields(row)["rejection"].clone())
        .collect();
    assert_eq!(reasons, ["missing_guest", "rate_limit"]);
    assert_eq!(
        m.traces.as_ref().unwrap().pending.lock().unwrap().dropped,
        0
    );
}
