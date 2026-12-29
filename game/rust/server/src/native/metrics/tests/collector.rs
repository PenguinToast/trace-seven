use super::*;
use opentelemetry_proto::tonic::{
    common::v1::{KeyValue, any_value},
    metrics::v1::{HistogramDataPoint, NumberDataPoint},
};
use std::collections::{BTreeMap, BTreeSet};
use tokio::{io::AsyncReadExt, net::TcpListener, time::timeout};

fn labels(fields: &[KeyValue]) -> BTreeMap<&str, &str> {
    fields
        .iter()
        .map(|f| {
            let Some(any_value::Value::StringValue(s)) =
                f.value.as_ref().and_then(|v| v.value.as_ref())
            else {
                panic!("expected a string attribute {f:?}")
            };
            (f.key.as_str(), s.as_str())
        })
        .collect()
}

fn decode(data: &Snapshot) -> BTreeMap<String, Data> {
    let pod = "91b6f99f-8fa2-4d9c-aa23-5c834ae93c02";
    let resource = otlp::resource(
        pod,
        "83",
        "private.thing=test-secret,deployment.environment.name=production,service.name=test-secret",
    )
    .unwrap();
    let bytes = otlp::encode(&resource, 1, 2, data);
    assert!(!bytes.windows(11).any(|s| s == b"test-secret"));
    let mut batch = ExportMetricsServiceRequest::decode(bytes.as_slice()).unwrap();
    let r = batch.resource_metrics.pop().unwrap();
    assert_eq!(
        labels(&r.resource.unwrap().attributes),
        BTreeMap::from([
            ("service.name", "trace7"),
            ("service.namespace", "trace7"),
            ("service.instance.id", pod),
            ("service.version", "83"),
            ("deployment.environment.name", "production")
        ])
    );
    r.scope_metrics
        .into_iter()
        .flat_map(|s| s.metrics)
        .map(|m| (m.name, m.data.unwrap()))
        .collect()
}

fn histogram<'a>(metrics: &'a BTreeMap<String, Data>, name: &str) -> &'a [HistogramDataPoint] {
    let Data::Histogram(h) = &metrics[name] else {
        panic!("missing histogram {name}")
    };
    assert_eq!(
        h.aggregation_temporality,
        AggregationTemporality::Cumulative as i32
    );
    &h.data_points
}
fn counts<'a>(metrics: &'a BTreeMap<String, Data>, name: &str) -> &'a [NumberDataPoint] {
    let Data::Sum(s) = &metrics[name] else {
        panic!("missing counter {name}")
    };
    assert!(s.is_monotonic);
    &s.data_points
}
fn gauge<'a>(metrics: &'a BTreeMap<String, Data>, name: &str) -> &'a [NumberDataPoint] {
    let Data::Gauge(g) = &metrics[name] else {
        panic!("missing gauge {name}")
    };
    &g.data_points
}
fn by<'a>(points: &'a [NumberDataPoint], key: &str) -> BTreeMap<&'a str, i64> {
    points
        .iter()
        .map(|p| {
            let Some(Value::AsInt(n)) = p.value else {
                panic!()
            };
            (labels(&p.attributes)[key], n)
        })
        .collect()
}

#[test]
fn idle_histograms_and_bounded_traffic_survive_protobuf_export() {
    let metrics = measurements();
    let idle = decode(&metrics.data.lock().unwrap());
    for metric in idle.values() {
        if let Data::Histogram(h) = metric {
            for point in &h.data_points {
                assert_eq!(
                    (point.count, point.sum, point.min, point.max),
                    (0, Some(0.), None, None)
                );
                assert!(point.bucket_counts.iter().all(|c| *c == 0));
            }
        }
    }
    let paths = histogram(&idle, "trace7_websocket_operation_duration_seconds")
        .iter()
        .map(|p| labels(&p.attributes)["path"])
        .collect::<BTreeSet<_>>();
    assert_eq!(
        paths,
        ["hello", "invalid"]
            .iter()
            .chain(READ)
            .chain(WRITE)
            .chain(ARCHIVE)
            .copied()
            .collect()
    );
    assert!(paths.contains("boardDecodeFailure"));
    assert_eq!(paths.len(), 71);
    metrics.http("GET", "api", 200, 15., None);
    metrics.http("test-secret", "/account?token=test-secret", 0, 10., None);
    metrics.http("GET", "health", 200, f64::NAN, None);
    for upgrade in ["origin", "accepted", "accepted", "accepted"] {
        metrics.upgrade(upgrade);
    }
    metrics.closed("capacity");
    metrics.closed("test-secret");
    metrics.browser_error(
        BrowserError {
            kind: "TypeError",
            source: "error",
            route: "home",
            step: None,
            user_id: None,
            match_id: None,
            match_lookup: None,
            frames: vec![BrowserFrame {
                module: 1,
                line: 3,
                column: 42,
            }],
        },
        None,
    );
    let mut data = metrics.data.lock().unwrap().clone();
    data.storage = Some(storage::Usage::sizes(
        9000,
        storage::TABLES
            .iter()
            .map(|&table| match table {
                "native_steps" => Some(8123),
                "receipts" => Some(0),
                _ => None,
            })
            .collect(),
    ));
    // Supply a deterministic clock at the collection boundary. The live
    // command guard records the wall-clock observations on a separate snapshot.
    for (path, ok, ms) in [
        ("move", true, 550),
        ("rewind", true, 150),
        ("history", true, 1250),
        ("history", false, 5),
        ("invalid", false, 10),
    ] {
        let mut command = metrics.dequeue(Instant::now());
        command.dispatched(path, (!ok).then_some(&commands::Error::Expired), false);
        command.wait = Duration::from_millis(if path == "move" { 25 } else { 0 });
        command.measure(
            &mut data,
            if ARCHIVE.contains(&path) {
                "archive"
            } else {
                "game"
            },
            ms as f64 / 1000.,
        );
    }
    let final_batch = decode(&data);
    let browser = counts(&final_batch, "trace7_browser_errors_total");
    assert_eq!(browser.len(), 1);
    assert_eq!(browser[0].value, Some(Value::AsInt(1)));
    assert!(browser[0].attributes.is_empty());
    let finished = counts(&final_batch, "trace7_matches_finished_total");
    assert!(
        finished
            .iter()
            .any(|p| labels(&p.attributes)["difficulty"] == "medium")
    );
    assert!(finished.iter().all(|p| p.value == Some(Value::AsInt(0))));
    assert!(
        histogram(&final_batch, "trace7_match_duration_seconds")
            .iter()
            .all(|p| p.count == 0)
    );
    assert_eq!(
        by(gauge(&final_batch, "trace7_postgres_bytes"), "component"),
        BTreeMap::from([("database", 9000), ("native_steps", 8123), ("receipts", 0)])
    );
    let requests = counts(&final_batch, "trace7_http_requests_total")
        .iter()
        .filter(|p| p.value != Some(Value::AsInt(0)))
        .map(|p| labels(&p.attributes))
        .collect::<Vec<_>>();
    assert_eq!(
        requests,
        [
            BTreeMap::from([("method", "GET"), ("route", "api"), ("status_class", "2xx")]),
            BTreeMap::from([
                ("method", "other"),
                ("route", "other"),
                ("status_class", "aborted")
            ]),
        ]
    );
    let http = histogram(&final_batch, "trace7_http_request_duration_seconds")
        .iter()
        .filter(|p| p.count > 0)
        .collect::<Vec<_>>();
    assert_eq!(http.len(), 2);
    assert_eq!(
        labels(&http[0].attributes),
        BTreeMap::from([("route", "api"), ("status_class", "2xx")])
    );
    assert_eq!(http[0].sum, Some(0.015));
    assert_eq!(
        gauge(&final_batch, "trace7_websocket_connections")[0].value,
        Some(Value::AsInt(1))
    );
    let upgrades = by(
        counts(&final_batch, "trace7_websocket_upgrades_total"),
        "outcome",
    );
    assert_eq!((upgrades["accepted"], upgrades["origin"]), (3, 1));
    let closes = by(
        counts(&final_batch, "trace7_websocket_closes_total"),
        "reason",
    );
    assert_eq!(
        (
            closes["capacity"],
            closes["other"],
            closes["heartbeat_timeout"]
        ),
        (1, 1, 0)
    );
    let wait = histogram(&final_batch, "trace7_websocket_queue_wait_seconds");
    assert_eq!(
        wait.iter()
            .find(|p| labels(&p.attributes)["work"] == "game")
            .unwrap()
            .sum,
        Some(0.025)
    );
    let writes = histogram(&final_batch, "trace7_websocket_command_duration_seconds")
        .iter()
        .find(|p| {
            let l = labels(&p.attributes);
            l["kind"] == "write" && l["outcome"] == "ok"
        })
        .unwrap();
    assert_eq!(writes.count, 2);
    assert!((writes.sum.unwrap() - 0.7).abs() < 1e-12);
    let operations = histogram(&final_batch, "trace7_websocket_operation_duration_seconds")
        .iter()
        .filter(|p| p.count > 0)
        .map(|p| (labels(&p.attributes)["path"], p))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(operations.len(), 4);
    for (name, n, sum) in [
        ("move", 1, 0.55),
        ("rewind", 1, 0.15),
        ("history", 2, 1.255),
        ("invalid", 1, 0.01),
    ] {
        let sample = operations[name];
        assert_eq!((sample.count, sample.sum), (n, Some(sum)));
    }
    let rewind = operations["rewind"];
    assert_eq!((rewind.min, rewind.max), (Some(0.15), Some(0.15)));
    assert_eq!(
        rewind.bucket_counts[rewind
            .explicit_bounds
            .iter()
            .position(|n| *n == 0.15)
            .unwrap()],
        1
    );
    assert_eq!(rewind.bucket_counts.iter().sum::<u64>(), 1);
}

#[test]
fn rejected_writes_keep_a_fixed_label_set_without_a_trace_exporter() {
    let metrics = measurements();
    let initial = decode(&metrics.data.lock().unwrap());
    for (path, error) in [
        (
            "move",
            Some("The board changed. Select the action again.".into()),
        ),
        (
            "solo",
            Some("You have 16 open matches. Finish or concede one to free a slot.".into()),
        ),
        ("solo", Some(commands::Error::Expired)),
        (
            "abandonHeist",
            Some("This is no longer your current heist.".into()),
        ),
        ("postPuzzleComment", Some("test-secret".into())),
        ("move", None),
        ("watch", Some(commands::Error::Expired)),
    ] {
        metrics
            .dequeue(Instant::now())
            .dispatched(path, error.as_ref(), false);
    }
    let after = decode(&metrics.data.lock().unwrap());
    let series = |m: &BTreeMap<String, Data>| {
        counts(m, "trace7_websocket_write_rejections_total")
            .iter()
            .map(|p| {
                let labels = labels(&p.attributes);
                let Some(Value::AsInt(n)) = p.value else {
                    panic!()
                };
                (format!("{}/{}", labels["path"], labels["reason"]), n)
            })
            .collect::<BTreeMap<_, _>>()
    };
    assert_eq!(
        series(&initial),
        series(&after).into_keys().map(|k| (k, 0)).collect()
    );
    assert_eq!(
        series(&after)
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .collect::<BTreeMap<_, _>>(),
        BTreeMap::from([
            ("abandonHeist/heist_changed".into(), 1),
            ("move/stale_board".into(), 1),
            ("other/other".into(), 1),
            ("solo/open_limit".into(), 1),
            ("solo/session".into(), 1)
        ])
    );
}

#[tokio::test]
async fn disabled_export_is_inert_and_a_stalled_receiver_cannot_hold_shutdown() {
    assert!(Metrics::new("").is_none());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let metrics = Arc::new(
        Metrics::new(&format!(
            "http://{}/v1/metrics",
            listener.local_addr().unwrap()
        ))
        .unwrap(),
    );
    let worker = metrics.start();
    let mut stream = timeout(Duration::from_secs(2), listener.accept())
        .await
        .unwrap()
        .unwrap()
        .0;
    let mut bytes = Vec::new();
    timeout(Duration::from_secs(2), async {
        while !bytes
            .windows(b"trace7_websocket_connections".len())
            .any(|slice| slice == b"trace7_websocket_connections")
        {
            assert_ne!(stream.read_buf(&mut bytes).await.unwrap(), 0);
        }
    })
    .await
    .unwrap();
    let request = String::from_utf8_lossy(&bytes).to_lowercase();
    assert!(request.starts_with("post /v1/metrics "));
    assert!(request.contains("content-type: application/x-protobuf"));
    timeout(Duration::from_millis(1500), worker.stop())
        .await
        .unwrap();
}

pub(super) fn gameplay_wire(snapshot: &Snapshot) {
    let wire = decode(snapshot);
    assert_eq!(
        histogram(&wire, "trace7_postgres_commit_duration_seconds")[0].count,
        5
    );
    assert!(
        histogram(&wire, "trace7_restore_duration_seconds")
            .iter()
            .any(|p| p.count > 0)
    );
    for metric in [
        "restores",
        "reconstruction_requests",
        "reconstruction_steps",
        "matches_started",
        "rewinds",
        "matches_finished",
        "match_endings",
        "matchups",
        "runs",
        "moves",
    ] {
        assert!(
            counts(&wire, &format!("trace7_{metric}_total"))
                .iter()
                .any(|p| matches!(p.value,Some(Value::AsInt(n)) if n>0)),
            "{metric}"
        );
    }
}

#[test]
fn dropped_frames_and_failed_jobs_release_the_correct_queue_without_exposing_operations() {
    let metrics = measurements();
    let archive = Operation::new("history");
    let command = Operation::new("move");
    let mut maintenance = Job::start(Some(&metrics), Work::Maintenance);
    let mut active = metrics.enqueue(archive, None).dequeue();
    active.dispatched("history", None, false);
    let delayed = metrics.enqueue(command, Some(archive));
    let cancelled = metrics.enqueue(command, Some(command));
    let unknown = metrics.enqueue(archive, Some(Operation::new("test-secret")));
    fn waiting(m: &BTreeMap<String, Data>) -> BTreeMap<&str, i64> {
        by(gauge(m, "trace7_queue_waiting"), "work")
    }
    let wire = decode(&metrics.snapshot());
    assert_eq!(
        waiting(&wire),
        BTreeMap::from([("game", 2), ("archive", 1)])
    );
    drop(cancelled);
    drop(active);
    let mut resumed = delayed.dequeue();
    assert_eq!(
        (
            resumed.queue_depth,
            resumed.blocked_by,
            resumed.blocked_by_operation
        ),
        (0, "socket", Some("history"))
    );
    resumed.dispatched("move", Some(&commands::Error::Expired), false);
    let mut private = unknown.dequeue();
    assert_eq!(private.blocked_by_operation, Some("invalid"));
    private.dispatched("history", None, false);
    drop((private, resumed));
    maintenance.fail();
    drop(maintenance);
    let wire = decode(&metrics.snapshot());
    assert_eq!(
        waiting(&wire),
        BTreeMap::from([("game", 0), ("archive", 0)])
    );
    let errors = by(counts(&wire, "trace7_queue_errors_total"), "work");
    assert_eq!(errors["maintenance"], 1);
    assert_eq!(errors.values().sum::<i64>(), 1);
    let busy = counts(&wire, "trace7_queue_busy_seconds_total");
    assert_eq!(busy.len(), 6);
    let elapsed = |work: &str| {
        let point = busy
            .iter()
            .find(|p| labels(&p.attributes)["work"] == work)
            .unwrap();
        let Some(Value::AsDouble(t)) = point.value else {
            panic!("invalid busy period")
        };
        t
    };
    assert!(elapsed("archive") > 0.);
    assert!(elapsed("maintenance") > 0.);
    assert_eq!(elapsed("bot"), 0.);
}

#[tokio::test]
async fn neural_attempts_and_loads_are_bounded_and_independent_of_match_commits() {
    use crate::native::matches::Match;
    use trace7_live::manual::Side;

    let metrics = measurements();
    let table: Match = serde_json::from_value(serde_json::json!({
        "id":"table","seed":"test","title":"sample","at":1,
        "seats":{"corp":{"owner":"AI","name":"AI","account":false},
                 "runner":{"owner":"owner","name":"Player","account":true}},
        "level":crate::native::neural::LEVEL,"revision":0,"head":0,"branch":0,"score":{}
    }))
    .unwrap();
    let result = observe::operation(Some(&metrics), None, async {
        game::thought(&table, Side::Corp, || Ok::<_, commands::Error>(()))?;
        Err::<(), _>(commands::Error::Expired)
    })
    .await;
    assert!(result.is_err());
    let wire = decode(&metrics.snapshot());
    assert!(counts(&wire, "trace7_ai_attempts_total").iter().any(
        |p| labels(&p.attributes)["difficulty"] == "neural" && p.value == Some(Value::AsInt(1))
    ));
    let finishes = counts(&wire, "trace7_matches_finished_total")
        .iter()
        .filter(|p| labels(&p.attributes)["difficulty"] == "neural")
        .collect::<Vec<_>>();
    assert_eq!(finishes.len(), 12);
    assert!(
        finishes
            .iter()
            .all(|p| labels(&p.attributes)["mode"] == "skirmish")
    );
    for points in [
        gauge(&wire, "trace7_neural_revision_timestamp_seconds"),
        gauge(&wire, "trace7_neural_last_success_timestamp_seconds"),
        counts(&wire, "trace7_neural_loads_total"),
        counts(&wire, "trace7_neural_failures_total"),
    ] {
        assert_eq!(points.len(), 1);
        assert!(points[0].attributes.is_empty());
    }
}

#[test]
fn two_native_replicas_fit_the_prometheus_rollout_limit() {
    let metrics = measurements();
    metrics.capacity(Component::Game, 8);
    metrics.capacity(Component::Account, 4);
    let mut data = metrics.snapshot();
    data.storage = Some(storage::Usage::sizes(
        1,
        vec![Some(1); storage::TABLES.len()],
    ));
    let wire = decode(&data);
    let allocations = by(gauge(&wire, "trace7_postgres_bytes"), "component");
    for table in ["matches", "steps", "decisions", "rooms", "puzzle_snapshots"] {
        assert!(!allocations.contains_key(table), "{table}");
    }
    for table in [
        "native_matches",
        "native_steps",
        "native_rooms",
        "native_bootstrap",
        "native_archives",
    ] {
        assert_eq!(allocations.get(table), Some(&1), "{table}");
    }
    let samples: usize = wire
        .values()
        .map(|metric| match metric {
            Data::Gauge(g) => g.data_points.len(),
            Data::Sum(s) => s.data_points.len(),
            Data::Histogram(h) => h
                .data_points
                .iter()
                .map(|p| p.bucket_counts.len() + 2)
                .sum(),
            _ => panic!("account for new metric type before release"),
        })
        .sum();
    // Include both old and new process baselines. Reserve space for the
    // collector's own series and a rollout with additional labels.
    eprintln!("{samples} raw Prometheus samples per replica including optional storage");
    assert!(
        2 * samples + 200 <= 7000,
        "{samples} raw series per process"
    );
}

#[tokio::test]
async fn metrics_acknowledgements_must_be_bounded_and_accept_the_complete_batch() {
    use opentelemetry_proto::tonic::collector::metrics::v1::{
        ExportMetricsPartialSuccess, ExportMetricsServiceResponse,
    };
    let partial = |rejected_data_points, error_message| {
        ExportMetricsServiceResponse {
            partial_success: Some(ExportMetricsPartialSuccess {
                rejected_data_points,
                error_message,
            }),
        }
        .encode_to_vec()
    };
    for (code, body, accepted) in [
        (503, vec![], false),
        (200, partial(0, "x".repeat(5000)), false),
        (200, b"invalid".to_vec(), false),
        (200, partial(1, "test-secret".into()), false),
        (200, partial(0, "warning".into()), true),
        (200, vec![], true),
    ] {
        let response = http::Response::builder().status(code).body(body).unwrap();
        assert_eq!(export::accepted(response.into()).await, accepted);
    }
}

#[tokio::test]
async fn pool_and_admission_contention_have_independent_permit_lifetimes_and_latencies() {
    use crate::native::spans::Span;
    let metrics = measurements();
    metrics.capacity(Component::Account, 4);
    metrics.capacity(Component::Game, 8);
    let game = Waiting::start(Some(&metrics), Component::Game).acquired();
    let cancelled = Waiting::start(Some(&metrics), Component::Game);
    let archive = Waiting::archive(Some(&metrics)).acquired();
    let write = Waiting::admission(Some(&metrics));
    let account = Waiting::start(Some(&metrics), Component::Account).acquired();
    let midway = decode(&metrics.snapshot());
    let gauges = |name: &str| by(gauge(&midway, name), "component");
    assert_eq!(
        gauges("trace7_pool_waiting"),
        BTreeMap::from([("account", 0), ("game", 1), ("archive", 0), ("write", 1)])
    );
    assert_eq!(
        gauges("trace7_pool_in_use"),
        BTreeMap::from([("account", 1), ("game", 1), ("archive", 1), ("write", 0)])
    );
    assert_eq!(
        gauges("trace7_pool_capacity"),
        BTreeMap::from([
            ("account", 4),
            ("game", 8),
            ("archive", crate::native::archive::CAPACITY as i64)
        ])
    );
    drop(cancelled);
    let admitted = write.acquired();
    game.pool_ready(None, true);
    account.pool_ready(Some(Instant::now()), false);
    drop((game, account, archive, admitted));
    // Lock timing is available without sampling traces, including on
    // rollback. Its query happens after successful pool admission.
    let result = observe::operation(
        Some(&metrics),
        None,
        Span::LOCK.run(async { Err::<(), _>("test-secret".into()) }),
    )
    .await;
    assert!(result.is_err());
    let wire = decode(&metrics.snapshot());
    for name in ["trace7_pool_waiting", "trace7_pool_in_use"] {
        assert_eq!(by(gauge(&wire, name), "component").values().sum::<i64>(), 0);
    }
    let durations = |name: &str| {
        histogram(&wire, name)
            .iter()
            .map(|p| (labels(&p.attributes)["component"], p.count))
            .collect::<BTreeMap<_, _>>()
    };
    assert_eq!(
        durations("trace7_pool_wait_seconds"),
        BTreeMap::from([("account", 1), ("game", 1)])
    );
    assert_eq!(
        durations("trace7_pool_acquire_seconds"),
        BTreeMap::from([("account", 0), ("game", 1)])
    );
    assert_eq!(
        durations("trace7_database_connect_seconds"),
        BTreeMap::from([("account", 1), ("game", 0)])
    );
    assert_eq!(
        durations("trace7_admission_wait_seconds"),
        BTreeMap::from([("write", 1), ("archive", 1)])
    );
    assert_eq!(
        by(
            counts(&wire, "trace7_pool_acquire_errors_total"),
            "component"
        )["account"],
        1
    );
    assert_eq!(histogram(&wire, "trace7_database_lock_seconds")[0].count, 1);
}
