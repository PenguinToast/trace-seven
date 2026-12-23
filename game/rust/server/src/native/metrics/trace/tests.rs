use super::*;
use crate::native::{commands::Error, metrics::observe};
use serde_json::Value;
use std::sync::Arc;

const URL: &str = "https://collector.example.org/v1/traces";
const PRODUCTION: &str = "deployment.environment.name=production";
const UID: &str = "91b6f99f-8fa2-4d9c-aa23-5c834ae93c02";
fn trace_only() -> Arc<Metrics> {
    Arc::new(Metrics {
        endpoint: None,
        traces: Traces::new(
            URL,
            UID,
            "7",
            "host.name=SECRET,deployment.environment.name=production",
        ),
        data: Default::default(),
    })
}

#[tokio::test]
async fn tracing_is_independent_and_never_includes_client_or_failure_text() {
    assert!(Traces::new(URL, UID, "0", PRODUCTION).is_none());
    assert!(Traces::new(URL, UID, "7", "deployment.environment.name=staging").is_none());
    assert!(Traces::new(URL, "SECRET", "7", PRODUCTION).is_none());
    assert!(
        Traces::new(
            "https://user:secret@collector/v1/traces",
            UID,
            "7",
            PRODUCTION
        )
        .is_none()
    );
    let m = trace_only();
    let mut command = m.dequeue(Instant::now());
    let failed = observe::operation(Some(&m), Some(&mut command), async {
        let at = observe::start();
        observe::commit(at, true);
        Err::<(), _>(Error::Message("SECRET profile and save content".into()))
    })
    .await;
    command.dispatched("move", failed.as_ref().err(), false);
    drop(command);
    m.http("SECRET", "/api/SECRET", 500, 22., None);
    let traces = m.traces.as_ref().unwrap();
    let pending = traces.pending.lock().unwrap();
    assert_eq!(pending.spans, 4);
    let bytes = traces.batch(&pending).unwrap();
    assert!(!bytes.windows(6).any(|s| s == b"SECRET"));
    let encoded: Value = serde_json::from_slice(&bytes).unwrap();
    let spans = encoded["resourceSpans"][0]["scopeSpans"][0]["spans"]
        .as_array()
        .unwrap();
    assert_eq!(spans[0]["name"], "ws.command");
    assert_eq!(spans[1]["name"], "ws.queue_wait");
    assert_eq!(spans[2]["name"], "db.commit");
    for child in &spans[1..3] {
        assert_eq!(child["traceId"], spans[0]["traceId"]);
        assert_eq!(child["parentSpanId"], spans[0]["spanId"]);
    }
    assert_eq!(spans[3]["name"], "http.request");
    assert_eq!(spans[3]["status"]["code"], 2);
    assert!(m.data.lock().unwrap().command.is_empty());
}

#[test]
fn ordinary_traffic_leaves_capacity_for_rejected_writes_and_server_errors() {
    let m = trace_only();
    let traces = m.traces.as_ref().unwrap();
    for _ in 0..BATCH {
        m.dequeue(Instant::now()).dispatched("history", None, false);
    }
    assert_eq!(traces.pending.lock().unwrap().spans, BATCH - 2 * MAX_SPANS);
    for _ in 0..MAX_SPANS {
        m.dequeue(Instant::now())
            .dispatched("move", Some(&Error::Expired), false);
    }
    assert_eq!(traces.pending.lock().unwrap().spans, BATCH - MAX_SPANS);
    for _ in 0..MAX_SPANS {
        m.http("GET", "api", 503, 1., Some("account"));
    }
    let pending = traces.pending.lock().unwrap();
    assert_eq!(pending.spans, BATCH);
    assert!(pending.dropped > 0);
    assert!(traces.batch(&pending).is_some());
}
mod batches;
pub(in crate::native) mod sink;
