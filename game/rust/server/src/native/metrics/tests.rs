use super::*;
use opentelemetry_proto::tonic::{
    collector::metrics::v1::ExportMetricsServiceRequest,
    metrics::v1::{AggregationTemporality, metric::Data, number_data_point::Value},
};
use prost::Message;

fn measurements() -> Arc<Metrics> {
    Arc::new(Metrics::new("http://127.0.0.1:4318/v1/metrics").unwrap())
}

#[test]
fn no_endpoint_credentials_or_private_labels_survive_configuration_or_traffic() {
    for bad in [
        "",
        "file:///metrics",
        "https://user:pass@collector/v1/metrics",
        "https://collector/v1/metrics?token=private",
        "https://collector/v1/metrics#private",
    ] {
        assert!(Metrics::new(bad).is_none());
    }
    let m = measurements();
    let baseline = m.data.lock().unwrap().clone();
    for i in 0..100 {
        let private = format!("SECRET-{i}");
        m.http(&private, &private, 999, 2., None);
        m.upgrade(&private);
        m.closed(&private);
        m.dequeue(Instant::now()).dispatched(
            &private,
            Some(&commands::Error::Message(private.clone())),
            false,
        );
        m.dequeue(Instant::now()).dispatched(
            "move",
            Some(&commands::Error::Message(private)),
            false,
        );
    }
    let data = m.data.lock().unwrap();
    assert_eq!(data.sockets, 0);
    assert_eq!(data.requests.len(), baseline.requests.len());
    assert_eq!(data.operation.len(), baseline.operation.len());
    assert_eq!(data.rejections.len(), baseline.rejections.len());
    assert_eq!(data.requests[&["other", "other", "other"]], 100);
    assert_eq!(data.rejections[&["move", "other"]], 100);
    let resource = otlp::resource(
        "SECRET-pod",
        "SECRET-release",
        "host.name=SECRET,private=SECRET,deployment.environment.name=SECRET",
    )
    .unwrap();
    assert_eq!(resource.attributes.len(), 3);
    let bytes = otlp::encode(&resource, 100, 200, &data);
    assert!(!bytes.windows(6).any(|w| w == b"SECRET"));
}

#[test]
fn collector_receives_cumulative_samples_with_exact_boundaries_and_rejections() {
    let m = measurements();
    let resource = otlp::resource(
        "00000000-0000-4000-a000-000000000001",
        "12",
        "owner=private,deployment.environment.name=production",
    )
    .unwrap();
    assert_eq!(resource.attributes.len(), 5);
    m.upgrade("accepted");
    m.dequeue(Instant::now()).hello(true);
    m.dequeue(Instant::now()).dispatched("history", None, false);
    m.dequeue(Instant::now()).dispatched(
        "move",
        Some(&commands::Error::Message(receipts::MISSING.to_owned())),
        false,
    );
    for count in 1..=2 {
        m.http("POST", "api", 403, 25.0, None);
        let data = m.data.lock().unwrap().clone();
        let batch = otlp::encode(&resource, 100, 200 + count, &data);
        let decoded = ExportMetricsServiceRequest::decode(batch.as_slice()).unwrap();
        let scope = &decoded.resource_metrics[0].scope_metrics[0];
        let metric = |name: &str| {
            scope
                .metrics
                .iter()
                .find(|m| m.name == name)
                .unwrap()
                .data
                .as_ref()
                .unwrap()
        };
        let Data::Histogram(http) = metric("trace7_http_request_duration_seconds") else {
            panic!()
        };
        let sample = http.data_points.iter().find(|p| p.count > 0).unwrap();
        assert_eq!(sample.count, count);
        assert_eq!(sample.start_time_unix_nano, 100);
        assert_eq!(sample.attributes.len(), 2);
        assert_eq!(sample.explicit_bounds, LATENCY);
        assert_eq!(sample.bucket_counts.len(), LATENCY.len() + 1);
        assert_eq!(sample.bucket_counts[3], count);
        let Data::Sum(requests) = metric("trace7_http_requests_total") else {
            panic!()
        };
        assert!(requests.is_monotonic);
        assert_eq!(
            requests.aggregation_temporality,
            AggregationTemporality::Cumulative as i32
        );
        assert!(
            requests
                .data_points
                .iter()
                .any(|p| p.value == Some(Value::AsInt(count as i64)) && p.attributes.len() == 3)
        );
        let Data::Gauge(connections) = metric("trace7_websocket_connections") else {
            panic!()
        };
        assert_eq!(connections.data_points[0].value, Some(Value::AsInt(1)));
        assert_eq!(data.rejections[&["move", "missing_receipt"]], 1);
        assert_eq!(data.wait[&["archive"]].buckets.iter().sum::<u64>(), 1);
        assert_eq!(data.wait[&["game"]].buckets.iter().sum::<u64>(), 2);
    }
    m.closed("normal");
    assert_eq!(m.data.lock().unwrap().sockets, 0);
}

#[tokio::test]
async fn rollback_and_receipt_replay_never_count_a_second_game_or_finished_result() {
    use crate::native::matches::{Match, fixed_game};
    use trace7_live::manual::Side;
    let metrics = measurements();
    let mut game = fixed_game("counts", "starter");
    let mut table: Match = serde_json::from_value(serde_json::json!({
        "id":"table","seed":"test","title":"sample","at":1,
        "seats":{"corp":{"owner":"AI","name":"AI","account":false},
                 "runner":{"owner":"owner","name":"Player","account":true}},
        "level":1,"revision":0,"head":0,"branch":0,"score":{}
    }))
    .unwrap();
    let result = observe::operation(Some(&metrics), None, async {
        game::started(&table, &game, 1);
        let _ = game::thought(&table, Side::Corp, || Err::<(), _>("bad decision"));
        observe::commit(observe::start(), true);
        Err::<(), _>("rolled back")
    })
    .await;
    assert!(result.is_err());
    observe::operation(Some(&metrics), None, async {
        game::started(&table, &game, 1);
        observe::commit(observe::start(), false);
        Ok::<_, ()>(())
    })
    .await
    .unwrap();
    game.concede(Side::Runner).unwrap();
    table.winner = Some(Side::Corp.into());
    observe::operation(Some(&metrics), None, async {
        game::moved(&table, &game, 1, Side::Runner, false);
        Ok::<_, ()>(())
    })
    .await
    .unwrap();
    observe::operation(Some(&metrics), None, async {
        observe::replayed();
        Ok::<_, ()>(())
    })
    .await
    .unwrap();
    table.settings.insert("reopened".into(), true.into());
    observe::operation(Some(&metrics), None, async {
        game::rewound(&table);
        game::moved(&table, &game, 1, Side::Runner, true);
        let restore = observe::Restore::new();
        restore.success();
        observe::reconstructed(observe::start(), "log", true, 5);
        Ok::<_, ()>(())
    })
    .await
    .unwrap();
    let data = metrics.data.lock().unwrap();
    let stats = &data.games;
    assert_eq!(stats.started[&["skirmish"]], 1);
    assert_eq!(
        stats.finished[&["skirmish", "medium", "corp", "corp", "conceded"]],
        1
    );
    assert_eq!(stats.endings.values().sum::<i64>(), 1);
    assert_eq!(stats.moves[&["skirmish", "human", "runner"]], 1);
    assert_eq!(stats.rewinds[&["skirmish"]], 1);
    assert_eq!(stats.attempts[&["medium", "corp"]], 1);
    assert_eq!(stats.errors[&["medium", "corp"]], 1);
    assert_eq!(stats.commit[&[]].buckets.iter().sum::<u64>(), 2);
    assert_eq!(stats.restored[&["cold"]], 1);
    assert_eq!(stats.steps[&["log_page", "cold"]], 5);
}
mod collector;

impl Metrics {
    pub(in crate::native) fn for_game_test() -> Arc<Metrics> {
        measurements()
    }
    pub(in crate::native) fn verify_scoring_branch(&self, final_head: i32) {
        let snapshot = self.data.lock().unwrap();
        let stats = &snapshot.games;
        assert_eq!(stats.commit[&[]].buckets.iter().sum::<u64>(), 5);
        assert!(stats.restored[&["cached"]] > 0 && stats.restored[&["cold"]] > 0);
        assert_eq!(
            stats.restored[&["error"]],
            1,
            "the authenticated wrong deal must fail closed"
        );
        assert_eq!(stats.restored[&["incremental"]], 0);
        let paths = stats
            .recovery
            .iter()
            .filter(|(_, h)| h.buckets.iter().any(|n| *n > 0))
            .map(|(key, _)| key[0])
            .collect::<Vec<_>>();
        assert_eq!(paths, ["cached", "cold"]);
        fn active<const N: usize>(series: &Series<N, i64>) -> Series<N, i64> {
            series
                .iter()
                .filter(|(_, n)| **n > 0)
                .map(|(k, v)| (*k, *v))
                .collect()
        }
        let mode = "skirmish";
        assert_eq!(
            active(&stats.reads),
            Series::from([(["history", "cold"], 2), (["log", "cold"], 1)])
        );
        assert_eq!(
            active(&stats.steps),
            Series::from([
                (["history", "cold"], i64::from(final_head) + 2),
                (["log", "cold"], 1)
            ])
        );
        assert_eq!(active(&stats.started), Series::from([([mode], 1)]));
        assert_eq!(active(&stats.rewinds), Series::from([([mode], 1)]));
        assert_eq!(
            active(&stats.finished),
            Series::from([([mode, "medium", "corp", "runner", "played"], 1)])
        );
        assert_eq!(
            active(&stats.endings),
            Series::from([([mode, "points"], 1)])
        );
        assert_eq!(
            active(&stats.matchups),
            Series::from([([mode, "neutral_corp", "neutral_runner", "runner"], 1)])
        );
        assert_eq!(
            active(&stats.runs),
            Series::from([([mode, "human", "rd", "success"], 3)])
        );
        assert_eq!(
            active(&stats.moves),
            Series::from([([mode, "ai", "corp"], 6), ([mode, "human", "runner"], 10)])
        );
        collector::gameplay_wire(&snapshot);
    }
}
