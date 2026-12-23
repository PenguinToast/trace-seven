//! Traces are independently opt-in. The queue contains only coarse static
//! categories, aggregate timings and booleans, including on failure. Nothing
//! here accepts raw errors, credential values, query text or match identifiers.
#[cfg(test)]
mod tests;
mod wire;
use super::{Command, Label, Metrics, export};
use reqwest::{Client, Url};
use std::{
    env,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::{sync::watch, time};

const MAX_SPANS: usize = 32;
const BATCH: usize = 256;

pub(super) struct Traces {
    endpoint: Url,
    pod: String,
    release: String,
    pending: Mutex<Pending>,
}

#[derive(Default)]
struct Pending {
    requests: Vec<Request>,
    spans: usize,
    dropped: i64,
}

struct Step {
    name: Label,
    start: Instant,
    duration: Duration,
    error: bool,
}

#[derive(Default)]
pub(super) struct Details {
    steps: Vec<Step>,
    slow_commit: bool,
    truncated: bool,
    pub replayed: bool,
}
impl Details {
    pub fn step(&mut self, name: Label, start: Instant, duration: Duration, error: bool) {
        self.slow_commit |= name == "db.commit" && duration >= Duration::from_millis(100);
        if self.steps.len() >= MAX_SPANS - 2 {
            self.truncated = true;
            return;
        }
        self.steps.push(Step {
            name,
            start,
            duration,
            error,
        });
    }
}

enum Root {
    Http {
        method: Label,
        route: Label,
        operation: Label,
        status: Label,
        code: u16,
    },
    Command {
        kind: Label,
        operation: Label,
        outcome: Label,
        rejection: Label,
        lane: Label,
        wait: Duration,
    },
    Opponent,
}

struct Request {
    root: Root,
    error: bool,
    ended: Instant,
    duration: Duration,
    details: Details,
}

fn roll(rejection: bool) -> bool {
    getrandom::u32().is_ok_and(|n| n < u32::MAX / if rejection { 100 } else { 200 })
}

impl Pending {
    fn offer(&mut self, request: Request, priority: bool) {
        // Keep space for one important write, and for a server failure.
        // Never split a trace, even under sustained backpressure.
        let reserve = if request.error {
            0
        } else if priority {
            MAX_SPANS
        } else {
            2 * MAX_SPANS
        };
        let count = 1
            + usize::from(matches!(request.root, Root::Command { .. }))
            + request.details.steps.len();
        if self.spans + count > BATCH - reserve {
            self.dropped += 1;
        } else {
            self.spans += count;
            self.requests.push(request);
        }
    }
}

impl Traces {
    fn new(destination: &str, pod: &str, release: &str, resource: &str) -> Option<Self> {
        let endpoint = export::endpoint(destination)?;
        if !super::otlp::uuid(pod)
            || pod.bytes().any(|b| b.is_ascii_uppercase())
            || !(1..=18).contains(&release.len())
            || release.starts_with('0')
            || !release.bytes().all(|b| b.is_ascii_digit())
            || !resource
                .split(',')
                .any(|s| s.trim() == "deployment.environment.name=production")
        {
            return None;
        }
        Some(Self {
            endpoint,
            pod: pod.into(),
            release: release.into(),
            pending: Mutex::default(),
        })
    }
    pub(super) fn configured() -> Option<Self> {
        let destination = env::var("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT").ok()?;
        if destination.is_empty() {
            return None;
        }
        let result = Self::new(
            &destination,
            &env::var("POD_UID").unwrap_or_default(),
            &env::var("GAME_RELEASE_NUMBER").unwrap_or_default(),
            &env::var("OTEL_RESOURCE_ATTRIBUTES").unwrap_or_default(),
        );
        if result.is_none() {
            eprintln!("Game tracing disabled: invalid OTLP traces endpoint or production identity.")
        }
        result
    }
    pub(super) fn http(
        &self,
        method: Label,
        route: Label,
        status: Label,
        code: u16,
        ms: f64,
        operation: Option<Label>,
    ) {
        let error = matches!(status, "5xx" | "aborted");
        if !error && (route == "health" || ms <= 250. && !roll(status == "4xx")) {
            return;
        }
        let operation = if route == "api" {
            operation.unwrap_or("other")
        } else {
            route
        };
        let Ok(duration) = Duration::try_from_secs_f64(ms / 1000.) else {
            return;
        };
        self.pending.lock().unwrap().offer(
            Request {
                root: Root::Http {
                    method,
                    route,
                    operation,
                    status,
                    code,
                },
                ended: Instant::now(),
                duration,
                error,
                details: Details::default(),
            },
            false,
        );
    }
    pub(super) fn command(&self, command: &Command, lane: Label, details: Details) {
        let ended = Instant::now();
        let duration = ended.duration_since(command.started);
        let error = command.outcome == "error";
        let failed = command.outcome != "ok";
        let important =
            details.slow_commit || details.replayed || command.kind == "write" && failed;
        let sample = error
            || important
            || duration > Duration::from_millis(250)
            || command.wait > Duration::from_millis(100)
            || matches!(command.path, "history" | "log" | "rewind")
            || failed && matches!(command.kind, "read" | "write")
            || roll(command.outcome == "rejected");
        if !sample {
            return;
        }
        self.pending.lock().unwrap().offer(
            Request {
                root: Root::Command {
                    kind: command.kind,
                    operation: command.path,
                    outcome: command.outcome,
                    rejection: command.rejection,
                    lane,
                    wait: command.wait,
                },
                ended,
                duration: duration + command.wait,
                error,
                details,
            },
            important,
        );
    }
    pub(super) fn background(&self, start: Instant, error: bool, details: Details) {
        if error || details.slow_commit {
            let ended = Instant::now();
            self.pending.lock().unwrap().offer(
                Request {
                    root: Root::Opponent,
                    ended,
                    duration: ended.duration_since(start),
                    error,
                    details,
                },
                true,
            );
        }
    }
    async fn flush(&self, metrics: &Metrics, client: &Client) {
        let batch = std::mem::take(&mut *self.pending.lock().unwrap());
        let count = batch.requests.len() as i64;
        let outcome = if batch.requests.is_empty() {
            "sent"
        } else {
            self.send(client, &batch).await
        };
        if metrics.endpoint.is_some() {
            let mut snapshot = metrics.data.lock().unwrap();
            *snapshot.exports.entry([outcome]).or_default() += count;
            *snapshot.exports.entry(["dropped"]).or_default() += batch.dropped;
        }
    }
    pub(super) async fn run(
        &self,
        metrics: &Metrics,
        client: &Client,
        mut stop: watch::Receiver<bool>,
    ) {
        let mut timer = time::interval(Duration::from_secs(5));
        timer.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        loop {
            let final_batch = tokio::select! {
                _=timer.tick()=>false,
                requested=stop.changed()=>if requested.is_ok(){true}else{return},
            };
            self.flush(metrics, client).await;
            if final_batch {
                return;
            }
        }
    }
}
