//! Test-only reader for checkContention.mjs. Two concatenated OTLP requests
//! append their repeated resource_metrics fields, giving one before/after pair.
//! Emit only interval statistics for the series used by the dashboard.

#[cfg(not(feature = "native-metrics"))]
fn main() -> Result<(), &'static str> {
    Err("Build the reader with --features native-metrics")
}

#[cfg(feature = "native-metrics")]
fn main() {
    use opentelemetry_proto::tonic::{
        collector::metrics::v1::ExportMetricsServiceRequest,
        common::v1::any_value::Value,
        metrics::v1::{AggregationTemporality, HistogramDataPoint, ResourceMetrics, metric::Data},
    };
    use prost::Message;
    use serde_json::json;
    use std::io::{self, Read};

    fn point<'a>(
        batch: &'a ResourceMetrics,
        metric: &str,
        filter: Option<(&str, &str)>,
    ) -> &'a HistogramDataPoint {
        let mut points = batch
            .scope_metrics
            .iter()
            .flat_map(|scope| &scope.metrics)
            .filter(|m| m.name == metric)
            .flat_map(|m| {
                let Some(Data::Histogram(h)) = &m.data else {
                    panic!("Expected histogram for {metric}")
                };
                assert_eq!(
                    h.aggregation_temporality(),
                    AggregationTemporality::Cumulative
                );
                &h.data_points
            })
            .filter(|p| match filter {
                None => p.attributes.is_empty(),
                Some((key, expected)) => p.attributes.iter().any(|a| {
                    a.key == key
                        && matches!(
                            a.value.as_ref().and_then(|v| v.value.as_ref()),
                            Some(Value::StringValue(s)) if s == expected
                        )
                }),
            });
        let value = points
            .next()
            .unwrap_or_else(|| panic!("Missing series for {metric}"));
        assert!(points.next().is_none(), "Ambiguous series for {metric}");
        value
    }

    let mut bytes = vec![];
    let limit = 4 * 1024 * 1024;
    io::stdin().take(limit + 1).read_to_end(&mut bytes).unwrap();
    assert!(bytes.len() as u64 <= limit);
    let batch = ExportMetricsServiceRequest::decode(bytes.as_slice()).expect("Invalid OTLP export");
    let [before, after] = &batch.resource_metrics[..] else {
        panic!("Expected two samples")
    };
    assert!(
        before.resource == after.resource,
        "Server changed during sample"
    );
    let game = Some(("component", "game"));
    let mut result = serde_json::Map::new();
    for (stage, metric, filter) in [
        (
            "queue",
            "trace7_websocket_queue_wait_seconds",
            Some(("work", "game")),
        ),
        (
            "admission",
            "trace7_admission_wait_seconds",
            Some(("component", "write")),
        ),
        ("slot", "trace7_pool_wait_seconds", game),
        ("checkout", "trace7_pool_acquire_seconds", game),
        ("lock", "trace7_database_lock_seconds", None),
        ("commit", "trace7_postgres_commit_duration_seconds", None),
        (
            "move",
            "trace7_websocket_operation_duration_seconds",
            Some(("path", "move")),
        ),
    ] {
        let a = point(before, metric, filter);
        let b = point(after, metric, filter);
        assert!(
            a.start_time_unix_nano == b.start_time_unix_nano && a.time_unix_nano < b.time_unix_nano
        );
        assert_eq!(a.explicit_bounds, b.explicit_bounds);
        let count = b.count.checked_sub(a.count).expect("Counter reset");
        let ms = (b.sum.unwrap() - a.sum.unwrap()) * 1000.;
        assert!(count > 0 && ms >= 0., "No completed {stage} observations");
        let over = |seconds| {
            let n = b
                .explicit_bounds
                .iter()
                .position(|&t| t == seconds)
                .unwrap();
            let tail = |p: &HistogramDataPoint| p.bucket_counts[n + 1..].iter().sum::<u64>();
            tail(b).checked_sub(tail(a)).expect("Histogram reset")
        };
        result.insert(
            stage.into(),
            json!({
                "count": count, "sumMs": (ms * 1000.).round() / 1000.,
                "over10ms": over(0.01), "over100ms": over(0.1),
            }),
        );
    }
    println!("{}", serde_json::Value::Object(result));
}
