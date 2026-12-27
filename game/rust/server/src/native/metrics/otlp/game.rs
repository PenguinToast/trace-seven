use super::super::{
    LATENCY,
    game::{COMMIT, DURATION, Stats, THINK, TURNS},
};
use super::{
    AggregationTemporality, Batch, Data, Gauge, Metric, Series, Sum, attrs, number_data_point,
};

impl Batch {
    pub(super) fn gameplay(&self, s: &Stats) -> Vec<Metric> {
        let (revision, checked, loads, failures) = crate::native::neural::metrics();
        let timestamp = |name: &str, value| Metric {
            name: name.into(),
            unit: "s".into(),
            data: Some(Data::Gauge(Gauge {
                data_points: vec![self.number(vec![], value)],
            })),
            ..Default::default()
        };
        let mut turns = self.latency("trace7_match_turns", ["mode"], &s.turns, TURNS);
        turns.unit.clear();
        let read = ["path", "outcome"];
        let mut seconds = Vec::with_capacity(s.seconds.len());
        for (labels, n) in &s.seconds {
            let mut point = self.number(attrs(read, labels), 0);
            point.value = Some(number_data_point::Value::AsDouble(*n));
            seconds.push(point);
        }
        vec![
            self.counter("trace7_matches_started_total", ["mode"], &s.started),
            self.counter(
                "trace7_matches_finished_total",
                ["mode", "difficulty", "ai_side", "winner", "finish"],
                &s.finished,
            ),
            self.counter("trace7_match_endings_total", ["mode", "reason"], &s.endings),
            self.counter(
                "trace7_matchups_total",
                ["mode", "corp_faction", "runner_faction", "winner"],
                &s.matchups,
            ),
            self.counter("trace7_moves_total", ["mode", "actor", "side"], &s.moves),
            self.counter(
                "trace7_runs_total",
                ["mode", "actor", "server", "outcome"],
                &s.runs,
            ),
            self.counter("trace7_rewinds_total", ["mode"], &s.rewinds),
            self.counter(
                "trace7_ai_attempts_total",
                ["difficulty", "side"],
                &s.attempts,
            ),
            self.counter("trace7_ai_errors_total", ["difficulty", "side"], &s.errors),
            timestamp("trace7_neural_revision_timestamp_seconds", revision),
            timestamp("trace7_neural_last_success_timestamp_seconds", checked),
            self.counter(
                "trace7_neural_loads_total",
                [],
                &Series::from([([], loads)]),
            ),
            self.counter(
                "trace7_neural_failures_total",
                [],
                &Series::from([([], failures)]),
            ),
            self.counter("trace7_restores_total", ["outcome"], &s.restored),
            self.counter("trace7_reconstruction_requests_total", read, &s.reads),
            self.counter("trace7_reconstruction_steps_total", read, &s.steps),
            Metric {
                name: "trace7_reconstruction_seconds_total".into(),
                unit: "s".into(),
                data: Some(Data::Sum(Sum {
                    data_points: seconds,
                    is_monotonic: true,
                    aggregation_temporality: AggregationTemporality::Cumulative as i32,
                })),
                ..Default::default()
            },
            self.latency(
                "trace7_restore_duration_seconds",
                ["path"],
                &s.recovery,
                LATENCY,
            ),
            self.latency(
                "trace7_postgres_commit_duration_seconds",
                [],
                &s.commit,
                COMMIT,
            ),
            self.latency(
                "trace7_match_duration_seconds",
                ["mode"],
                &s.duration,
                DURATION,
            ),
            turns,
            self.latency(
                "trace7_ai_think_seconds",
                ["difficulty", "side"],
                &s.think,
                THINK,
            ),
        ]
    }
}
