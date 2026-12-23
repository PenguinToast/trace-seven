//! Traces are independently opt-in. The queue contains only coarse static
//! categories, aggregate timings and booleans, including on failure. Nothing
//! here accepts raw errors, credential values, query text or match identifiers.
pub(crate) mod capture;
#[cfg(test)]
pub(in crate::native) mod tests;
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
    reader: Option<(Label, usize)>,
    parent: Option<usize>,
    incomplete: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Write {
    #[default]
    None,
    Pending,
    Committed,
    Replayed,
    RolledBack,
    Unconfirmed,
}

#[derive(Default)]
pub(super) struct Details {
    steps: Vec<Step>,
    slow_commit: bool,
    truncated: bool,
    pub write: Write,
    pub retry: bool,
    pub delivery_failure: bool,
    pub database_failure: bool,
    pub sql_state: Option<Label>,
    pub solo: Option<Label>,
}
impl Details {
    pub(super) fn begin(&mut self, name: Label, parent: Option<usize>) -> Option<usize> {
        let index = self.steps.len();
        if index >= MAX_SPANS - 2 {
            self.truncated = true;
            return None;
        }
        self.steps.push(Step {
            name,
            start: Instant::now(),
            duration: Default::default(),
            error: false,
            reader: None,
            parent,
            incomplete: true,
        });
        Some(index)
    }

    pub(super) fn finish(&mut self, index: usize, error: bool) {
        let step = &mut self.steps[index];
        // A bounded batch may have replaced the last child with COMMIT.
        if step.incomplete {
            step.duration = step.start.elapsed();
            step.error = error;
            step.incomplete = false;
        }
    }

    pub fn step(&mut self, name: Label, start: Instant, duration: Duration, error: bool) {
        self.slow_commit |= name == "db.commit" && duration >= Duration::from_millis(100);
        if self.steps.len() >= MAX_SPANS - 2 {
            self.truncated = true;
            // A long reconstruction cannot crowd out the COMMIT that
            // explains why the request was retained in the first place.
            if name != "db.commit" {
                return;
            }
            self.steps.pop();
        }
        self.steps.push(Step {
            name,
            start,
            duration,
            error,
            reader: None,
            parent: None,
            incomplete: false,
        });
    }

    pub fn reconstruction(
        &mut self,
        at: Instant,
        path: Label,
        steps: usize,
        parent: Option<usize>,
    ) {
        let len = self.steps.len();
        self.step("game.reconstruct", at, at.elapsed(), false);
        if let Some(step) = self.steps.get_mut(len) {
            step.reader = Some((path, steps));
            step.parent = parent;
        }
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

fn roll() -> f64 {
    getrandom::u32().map_or(1., |n| f64::from(n) / (f64::from(u32::MAX) + 1.))
}

fn sample_http(route: Label, status: Label, ms: f64, roll: impl FnOnce() -> f64) -> bool {
    matches!(status, "5xx" | "aborted")
        || route != "health" && (ms > 250. || roll() < if status == "4xx" { 0.01 } else { 0.005 })
}

fn sample_command(
    command: &Command,
    duration: Duration,
    important: bool,
    roll: impl FnOnce() -> f64,
) -> bool {
    command.outcome == "error"
        || important
        || duration > Duration::from_millis(250)
        || command.wait > Duration::from_millis(100)
        || matches!(command.path, "history" | "log" | "rewind")
        || command.outcome != "ok" && matches!(command.kind, "read" | "write")
        || roll()
            < if command.outcome == "rejected" {
                0.01
            } else {
                0.005
            }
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
        response: super::HttpStatus,
        ms: f64,
        operation: Option<Label>,
        details: Details,
    ) {
        let status = response.class();
        let error = matches!(status, "5xx" | "aborted");
        if !sample_http(route, status, ms, roll) {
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
                    code: response.0,
                },
                ended: Instant::now(),
                duration,
                error,
                details,
            },
            false,
        );
    }
    pub(super) fn command(&self, command: &Command, lane: Label, details: Details) {
        let ended = Instant::now();
        let duration = ended.duration_since(command.started);
        let error = command.outcome == "error";
        let important = details.slow_commit
            || details.retry
            || details.delivery_failure
            || details.write == Write::Replayed
            || command.kind == "write" && command.outcome != "ok";
        if !sample_command(command, duration, important, roll) {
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
