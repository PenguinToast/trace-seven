//! OTLP/HTTP export. Use maintained protobuf message types without a second
//! network stack or SDK defaults that could add host and process attributes.
use super::{Histogram as Samples, LATENCY, Label, OPERATION, Series, Snapshot};
use opentelemetry_proto::tonic::{
    collector::metrics::v1::ExportMetricsServiceRequest,
    common::v1::{AnyValue, InstrumentationScope, KeyValue, any_value},
    metrics::v1::{
        AggregationTemporality, Gauge, Histogram, HistogramDataPoint, Metric, NumberDataPoint,
        ResourceMetrics, ScopeMetrics, Sum, metric::Data, number_data_point,
    },
    resource::v1::Resource,
};
use prost::Message;
mod game;

fn attr(key: &str, value: &str) -> KeyValue {
    KeyValue {
        key: key.into(),
        value: Some(AnyValue {
            value: Some(any_value::Value::StringValue(value.into())),
        }),
        ..Default::default()
    }
}

pub(super) fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

pub(super) fn resource(uid: &str, release: &str, attrs: &str) -> Option<Resource> {
    let fallback;
    let instance = if uuid(uid) {
        uid
    } else {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).ok()?;
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        let hex = format!("{:032x}", u128::from_be_bytes(bytes));
        fallback = format!(
            "{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..]
        );
        &fallback
    };
    let mut attributes = vec![
        attr("service.name", "trace7"),
        attr("service.namespace", "trace7"),
        attr("service.instance.id", instance),
    ];
    if (1..=12).contains(&release.len()) && release.bytes().all(|b| b.is_ascii_digit()) {
        attributes.push(attr("service.version", release));
    }
    if let Some(environment) = attrs.split(',').rev().find_map(|entry| {
        entry
            .trim()
            .strip_prefix("deployment.environment.name=")
            .filter(|value| matches!(*value, "production" | "staging" | "development" | "test"))
    }) {
        attributes.push(attr("deployment.environment.name", environment));
    }
    Some(Resource {
        attributes,
        ..Default::default()
    })
}

fn attrs<const N: usize>(keys: [Label; N], values: &[Label; N]) -> Vec<KeyValue> {
    keys.into_iter()
        .zip(values)
        .map(|(k, v)| attr(k, v))
        .collect()
}

struct Batch {
    start: u64,
    end: u64,
}
impl Batch {
    fn number(&self, attributes: Vec<KeyValue>, n: i64) -> NumberDataPoint {
        NumberDataPoint {
            attributes,
            start_time_unix_nano: self.start,
            time_unix_nano: self.end,
            value: Some(number_data_point::Value::AsInt(n)),
            ..Default::default()
        }
    }

    fn counter<const N: usize>(
        &self,
        name: &str,
        keys: [Label; N],
        values: &Series<N, i64>,
    ) -> Metric {
        let data_points = values
            .iter()
            .map(|(labels, n)| self.number(attrs(keys, labels), *n))
            .collect();
        Metric {
            name: name.into(),
            data: Some(Data::Sum(Sum {
                data_points,
                aggregation_temporality: AggregationTemporality::Cumulative as i32,
                is_monotonic: true,
            })),
            ..Default::default()
        }
    }

    fn latency<const N: usize>(
        &self,
        name: &str,
        keys: [Label; N],
        values: &Series<N, Samples>,
        bounds: &[f64],
    ) -> Metric {
        let data_points = values
            .iter()
            .map(|(labels, h)| {
                let bucket_counts = h.buckets[..=bounds.len()].to_vec();
                HistogramDataPoint {
                    attributes: attrs(keys, labels),
                    start_time_unix_nano: self.start,
                    time_unix_nano: self.end,
                    count: bucket_counts.iter().sum(),
                    sum: Some(h.sum),
                    min: h.min,
                    max: h.max,
                    bucket_counts,
                    explicit_bounds: bounds.to_vec(),
                    ..Default::default()
                }
            })
            .collect();
        Metric {
            name: name.into(),
            unit: "s".into(),
            data: Some(Data::Histogram(Histogram {
                data_points,
                aggregation_temporality: AggregationTemporality::Cumulative as i32,
            })),
            ..Default::default()
        }
    }
}

pub(super) fn encode(resource: &Resource, start: u64, end: u64, s: &Snapshot) -> Vec<u8> {
    let b = Batch { start, end };
    let mut metrics = vec![
        b.counter(
            "trace7_http_requests_total",
            ["route", "status_class", "method"],
            &s.requests,
        ),
        b.latency(
            "trace7_http_request_duration_seconds",
            ["route", "status_class"],
            &s.http,
            LATENCY,
        ),
        b.counter("trace7_websocket_upgrades_total", ["outcome"], &s.upgrades),
        b.counter("trace7_websocket_closes_total", ["reason"], &s.closes),
        b.counter(
            "trace7_browser_errors_total",
            [],
            &Series::from([([], s.browser_errors)]),
        ),
        b.counter(
            "trace7_websocket_write_rejections_total",
            ["path", "reason"],
            &s.rejections,
        ),
        b.latency(
            "trace7_websocket_queue_wait_seconds",
            ["work"],
            &s.wait,
            LATENCY,
        ),
        b.latency(
            "trace7_websocket_command_duration_seconds",
            ["kind", "outcome"],
            &s.command,
            LATENCY,
        ),
        b.latency(
            "trace7_websocket_operation_duration_seconds",
            ["path"],
            &s.operation,
            OPERATION,
        ),
        Metric {
            name: "trace7_websocket_connections".into(),
            data: Some(Data::Gauge(Gauge {
                data_points: vec![b.number(Vec::new(), s.sockets)],
            })),
            ..Default::default()
        },
    ];
    let contention = &s.contention;
    // The fleet collector preserves component, but removes arbitrary pool
    // labels. A finite vocabulary keeps series distinct after that filter.
    for (name, series) in [
        ("trace7_pool_capacity", &contention.capacity),
        ("trace7_pool_in_use", &contention.active),
        ("trace7_pool_waiting", &contention.waiting),
    ] {
        let data_points = series
            .iter()
            .map(|([component], &n)| b.number(vec![attr("component", component)], n))
            .collect();
        metrics.push(Metric {
            name: name.into(),
            data: Some(Data::Gauge(Gauge { data_points })),
            ..Default::default()
        });
    }
    metrics.extend([
        b.latency(
            "trace7_pool_wait_seconds",
            ["component"],
            &contention.wait,
            LATENCY,
        ),
        b.latency(
            "trace7_pool_acquire_seconds",
            ["component"],
            &contention.acquire,
            LATENCY,
        ),
        b.latency(
            "trace7_database_connect_seconds",
            ["component"],
            &contention.connect,
            LATENCY,
        ),
        b.latency(
            "trace7_admission_wait_seconds",
            ["component"],
            &contention.admission,
            LATENCY,
        ),
        b.latency(
            "trace7_database_lock_seconds",
            [],
            &contention.locks,
            LATENCY,
        ),
        b.counter(
            "trace7_pool_acquire_errors_total",
            ["component"],
            &contention.failures,
        ),
    ]);
    let queue = s.queue.totals();
    let waiting = super::queue::LANES
        .into_iter()
        .zip(s.queue.waiting)
        .map(|(lane, count)| b.number(vec![attr("work", lane)], count as i64))
        .collect();
    metrics.push(Metric {
        name: "trace7_queue_waiting".into(),
        data: Some(Data::Gauge(Gauge {
            data_points: waiting,
        })),
        ..Default::default()
    });
    let busy = queue
        .iter()
        .map(|(work, seconds, _)| NumberDataPoint {
            value: Some(number_data_point::Value::AsDouble(*seconds)),
            ..b.number(vec![attr("work", work)], 0)
        })
        .collect();
    metrics.push(Metric {
        name: "trace7_queue_busy_seconds_total".into(),
        unit: "s".into(),
        data: Some(Data::Sum(Sum {
            data_points: busy,
            aggregation_temporality: AggregationTemporality::Cumulative as i32,
            is_monotonic: true,
        })),
        ..Default::default()
    });
    metrics.push(
        b.counter(
            "trace7_queue_errors_total",
            ["work"],
            &queue
                .into_iter()
                .map(|(work, _, errors)| ([work], errors))
                .collect(),
        ),
    );
    metrics.extend(b.gameplay(&s.games));
    metrics.push(b.counter("trace7_trace_export_traces_total", ["outcome"], &s.exports));
    if let Some(usage) = s.storage.as_ref().filter(|u| u.fresh()) {
        let data_points = usage
            .bytes
            .iter()
            .map(|&(component, bytes)| b.number(vec![attr("component", component)], bytes))
            .collect();
        metrics.push(Metric {
            name: "trace7_postgres_bytes".into(),
            unit: "By".into(),
            data: Some(Data::Gauge(Gauge { data_points })),
            ..Default::default()
        });
    }
    let scope = InstrumentationScope {
        name: "trace7.game".into(),
        ..Default::default()
    };
    ExportMetricsServiceRequest {
        resource_metrics: vec![ResourceMetrics {
            resource: Some(resource.clone()),
            scope_metrics: vec![ScopeMetrics {
                scope: Some(scope),
                metrics,
                ..Default::default()
            }],
            ..Default::default()
        }],
    }
    .encode_to_vec()
}
