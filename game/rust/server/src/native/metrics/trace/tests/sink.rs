//! A local collector with explicit wire responses. Never consult OTLP
//! environment variables or send diagnostics to a configured endpoint.
use super::super::super::Snapshot;
use super::*;
use opentelemetry_proto::tonic::collector::metrics::v1::ExportMetricsServiceRequest;
use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use prost::Message;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

pub(in crate::native) async fn sink() -> (TcpListener, Arc<Metrics>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let destination = format!("http://{}", listener.local_addr().unwrap());
    let metrics = Arc::new(Metrics {
        endpoint: Some(format!("{destination}/v1/metrics").parse().unwrap()),
        traces: Traces::new(
            &format!("{destination}/custom/traces"),
            UID,
            "83",
            PRODUCTION,
        ),
        data: Mutex::new(Snapshot::baseline()),
    });
    (listener, metrics)
}

async fn upload(listener: &TcpListener) -> (TcpStream, String, Vec<u8>) {
    timeout(Duration::from_secs(4), next_upload(listener))
        .await
        .expect("export stalled")
}

// The continuous collector may be idle between scheduled exports. Bound
// each transfer once it arrives, independently of that idle time.
pub(in crate::native) async fn next_upload(listener: &TcpListener) -> (TcpStream, String, Vec<u8>) {
    let (mut stream, _) = listener.accept().await.unwrap();
    timeout(Duration::from_secs(4), async {
        let mut bytes = Vec::new();
        let split = loop {
            assert!(bytes.len() < 16384);
            assert_ne!(stream.read_buf(&mut bytes).await.unwrap(), 0);
            if let Some(n) = bytes.windows(4).position(|s| s == b"\r\n\r\n") {
                break n + 4;
            }
        };
        let headers = std::str::from_utf8(&bytes[..split]).unwrap().to_lowercase();
        let len: usize = headers
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .unwrap()
            .parse()
            .unwrap();
        while bytes.len() < split + len {
            assert_ne!(stream.read_buf(&mut bytes).await.unwrap(), 0);
        }
        assert_eq!(bytes.len(), split + len);
        (stream, headers, bytes.split_off(split))
    })
    .await
    .expect("export stalled")
}

pub(in crate::native) async fn reply(stream: &mut TcpStream, code: u16, body: &str) {
    stream.write_all(format!("HTTP/1.1 {code} Response\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
}

#[tokio::test]
async fn unavailable_oversized_partial_and_refused_acknowledgements_fail_only_their_batch() {
    let (listener, m) = sink().await;
    let client = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let traces = m.traces.as_ref().unwrap();
    for (i, response) in [
        None,
        Some((503, "".into())),
        Some((200, " ".repeat(5000) + "{}")),
        Some((200, r#"{"partialSuccess":{"rejectedSpans":"1"}}"#.into())),
        Some((200, r#"{"partialSuccess":"bad"}"#.into())),
        Some((200, "{}".into())),
    ]
    .into_iter()
    .enumerate()
    {
        m.http("GET", "api", 500, 2., None);
        let ((), ()) = tokio::join!(traces.flush(&m, &client), async {
            let (mut stream, headers, body) = upload(&listener).await;
            assert!(headers.starts_with("post /custom/traces "));
            assert!(headers.contains("content-type: application/json"));
            let root: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(
                root["resourceSpans"][0]["scopeSpans"][0]["spans"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            if let Some((code, body)) = response {
                reply(&mut stream, code, &body).await;
            }
        });
        let data = m.data.lock().unwrap();
        assert_eq!(data.exports[&["failed"]], (i + 1).min(5) as i64);
        assert_eq!(data.exports[&["sent"]], i64::from(i == 5));
    }
}

#[tokio::test]
async fn stalled_trace_collector_does_not_block_commands_metrics_or_shutdown() {
    let (listener, m) = sink().await;
    m.http("GET", "api", 500, 15., None);
    let worker = m.start();
    let mut held = None;
    let mut batches = 0;
    for _ in 0..2 {
        let (mut stream, headers, _) = upload(&listener).await;
        if headers.starts_with("post /custom/traces ") {
            assert!(held.replace(stream).is_none());
        } else {
            assert!(headers.starts_with("post /v1/metrics "));
            batches += 1;
            reply(&mut stream, 200, "").await;
        }
    }
    assert!(held.is_some());
    assert_eq!(batches, 1);
    timeout(Duration::from_millis(1500), async {
        m.dequeue(Instant::now()).dispatched("log", None, false);
        let ((), ()) = tokio::join!(worker.stop(), async {
            let (mut stream, headers, body) = upload(&listener).await;
            assert!(headers.starts_with("post /v1/metrics "));
            let decoded = ExportMetricsServiceRequest::decode(body.as_slice()).unwrap();
            let metric = decoded.resource_metrics[0].scope_metrics[0]
                .metrics
                .iter()
                .find(|m| m.name == "trace7_websocket_command_duration_seconds")
                .unwrap();
            let Some(Data::Histogram(h)) = &metric.data else {
                panic!()
            };
            assert!(h.data_points.iter().any(|p| p.count == 1));
            reply(&mut stream, 200, "").await;
        });
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn failed_move_and_recovered_read_export_distinct_safe_diagnostics() {
    use super::batches::{check_links, fields};
    use crate::native::spans::Span;

    let (listener, m) = sink().await;
    let traces = m.traces.as_ref().unwrap();
    let client = Client::builder().no_proxy().build().unwrap();
    let mut failed = m.dequeue(Instant::now());
    let fault = observe::operation(
        Some(&m),
        Some(&mut failed),
        Span::TRANSACTION.run(async {
            Span::APPLY.sync(|| {});
            Err::<(), _>(Error::internal())
        }),
    )
    .await
    .unwrap_err();
    assert!(failed.details.diagnostic.is_some());
    failed.dispatched("move", Some(&fault), false);
    failed.queue_depth = 2;
    failed.blocked_by = "socket";
    failed.blocked_by_operation = Some("hello");
    drop(failed);
    let mut recovered = m.dequeue(Instant::now());
    observe::operation(Some(&m), Some(&mut recovered), async {
        observe::failure(Fault::Database);
        Ok::<(), Error>(())
    })
    .await
    .unwrap();
    recovered.dispatched("history", None, false);
    drop(recovered);

    let ((), ()) = tokio::join!(traces.flush(&m, &client), async {
        let (mut stream, headers, body) = upload(&listener).await;
        assert!(headers.starts_with("post /custom/traces "));
        let root: Value = serde_json::from_slice(&body).unwrap();
        let rows = root["resourceSpans"][0]["scopeSpans"][0]["spans"]
            .as_array()
            .unwrap();
        check_links(rows);
        let command = rows
            .iter()
            .find(|s| fields(s)["operation"] == "move")
            .unwrap();
        let attrs = fields(command);
        assert_eq!(attrs["outcome"], "error");
        assert_eq!(attrs["exception.type"], "Error");
        assert_eq!(attrs["exception.message"], "Command execution failed");
        let read = rows
            .iter()
            .find(|s| fields(s)["operation"] == "history")
            .unwrap();
        assert_ne!(read["traceId"], command["traceId"]);
        for row in rows.iter().filter(|s| s["spanId"] != command["spanId"]) {
            assert!(
                !fields(row)
                    .as_object()
                    .unwrap()
                    .keys()
                    .any(|k| k.starts_with("exception."))
            );
        }
        let child = |name: &str| {
            rows.iter()
                .find(|s| s["name"] == name && s["traceId"] == command["traceId"])
                .unwrap()
        };
        let tx = child("db.transaction");
        assert_eq!(tx["parentSpanId"], command["spanId"]);
        assert_eq!(child("game.apply")["parentSpanId"], tx["spanId"]);
        let queue = fields(child("ws.queue_wait"));
        assert_eq!(queue["queue_depth"], "2");
        assert_eq!(queue["blocked_by"], "socket");
        assert_eq!(queue["blocked_by_operation"], "hello");
        reply(&mut stream, 200, "{}").await;
    });
}
