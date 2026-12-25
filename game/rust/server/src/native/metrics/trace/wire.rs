//! OTLP/HTTP JSON. Construct bodies and random correlation IDs only after
//! sampling, on the background exporter. Acknowledgements are size limited.
use super::{Client, Duration, Instant, Label, Pending, Request, Root, Traces, Write, export};
use serde_json::{Value, json};

pub(super) fn id<const N: usize>() -> Option<String> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).ok()?;
    if bytes.iter().all(|&b| b == 0) {
        return None;
    }
    use std::fmt::Write;
    let mut hex = String::with_capacity(2 * N);
    for b in bytes {
        write!(hex, "{b:02x}").ok()?;
    }
    Some(hex)
}
pub(super) fn attr(key: Label, value: &str) -> Value {
    json!({"key":key,"value":{"stringValue":value}})
}
pub(super) fn number(key: Label, value: u64) -> Value {
    json!({"key":key,"value":{"intValue":value.to_string()}})
}
fn ns(time: Duration) -> u64 {
    time.as_nanos() as u64
}

struct Span {
    name: Label,
    start: u64,
    end: u64,
    error: bool,
    fields: Vec<Value>,
}
impl Span {
    fn encode(self, trace: &str, id: &str, parent: Option<&str>) -> Value {
        // A standalone frontend exception is not a failed server request.
        let kind = if parent.is_none() && self.name != "browser.error" {
            2
        } else if self.name.starts_with("db.")
            && !matches!(self.name, "db.transaction" | "db.pool_wait")
            || matches!(self.name, "auth.send_email" | "auth.google_exchange")
        {
            3
        } else {
            1
        };
        let mut span = json!({"traceId":trace,"spanId":id,"name":self.name,"kind":kind,"flags":1,
            "startTimeUnixNano":self.start.to_string(),"endTimeUnixNano":self.end.to_string(),
            "attributes":self.fields});
        if let Some(parent) = parent {
            span["parentSpanId"] = parent.into();
        }
        if self.error {
            span["status"] = json!({"code":2});
        }
        span
    }
}

// Collectors cap each span at 32 attributes. Budget stack chunks separately
// so a burst of faults cannot cause an entire batch to be discarded. Give all
// errors their first frame before giving any of them a continuation.
const STACK: [Label; 8] = [
    "exception.stacktrace",
    "exception.stacktrace.2",
    "exception.stacktrace.3",
    "exception.stacktrace.4",
    "exception.stacktrace.5",
    "exception.stacktrace.6",
    "exception.stacktrace.7",
    "exception.stacktrace.8",
];
fn fit_stacks(batch: &Pending) -> Option<Vec<usize>> {
    let mut budget = 192usize * 1024;
    let mut lengths = vec![0; batch.requests.len()];
    for (index, key) in STACK.into_iter().enumerate() {
        for (request, count) in batch.requests.iter().zip(&mut lengths) {
            if *count == index
                && let Some(part) = request
                    .details
                    .diagnostic
                    .as_ref()
                    .and_then(|d| d.stack().get(index))
            {
                let bytes = serde_json::to_vec(&attr(key, part)).ok()?.len() + 1;
                if bytes <= budget {
                    budget -= bytes;
                    *count += 1;
                }
            }
        }
    }
    Some(lengths)
}

impl Request {
    fn encode(
        &self,
        spans: &mut Vec<Value>,
        clock: Instant,
        epoch: u64,
        stack_parts: usize,
    ) -> Option<()> {
        let generate = || Some((id::<16>()?, id::<8>()?));
        let (trace, mut root) = match &self.link {
            Some(link) => link.ids(generate)?,
            None => generate()?,
        };
        let parent = if self.link.is_some() && matches!(self.root, Root::Browser(_)) {
            Some(std::mem::replace(&mut root, id::<8>()?))
        } else {
            None
        };
        let end = epoch.saturating_sub(ns(clock.saturating_duration_since(self.ended)));
        let start = end.saturating_sub(ns(self.duration));
        let (name, mut fields) = match &self.root {
            Root::Http {
                method,
                route,
                operation,
                status,
                code,
            } => {
                let mut fields = vec![
                    attr("method", method),
                    attr("route", route),
                    attr("status_class", status),
                    attr("operation", operation),
                ];
                if (100..600).contains(code) {
                    fields.push(number("status_code", u64::from(*code)))
                }
                ("http.request", fields)
            }
            Root::Command {
                kind,
                operation,
                outcome,
                rejection,
                ..
            } => {
                let mut fields = vec![
                    attr("kind", kind),
                    attr("outcome", outcome),
                    attr("operation", operation),
                ];
                if *outcome == "rejected" && (*kind == "write" || *rejection != "other") {
                    fields.push(attr(
                        "rejection",
                        if *rejection == "other" {
                            "validation"
                        } else {
                            rejection
                        },
                    ));
                }
                if let Some(mode) = self.details.solo {
                    fields.push(attr("solo_mode", mode));
                }
                if *outcome == "rejected" {
                    fields.push(attr("error_type", "validation"));
                } else if *outcome == "error" {
                    fields.push(attr(
                        "error_type",
                        if self.details.database_failure {
                            "database"
                        } else {
                            "internal"
                        },
                    ));
                }
                if (*outcome != "ok"
                    || (self.details.delivery_failure && self.details.write == Write::Committed))
                    && let Some(failure) = &self.details.failure
                {
                    failure.fields(&self.details.position, &mut fields);
                }
                ("ws.command", fields)
            }
            Root::Browser(report) => ("browser.error", report.fields()),
            Root::Socket(event) => event.fields(),
            Root::Opponent => {
                let mut fields = vec![attr("operation", "bot")];
                if self.error {
                    fields.push(attr(
                        "error_type",
                        if self.details.database_failure {
                            "database"
                        } else {
                            "opponent"
                        },
                    ));
                }
                ("game.job", fields)
            }
        };
        if self.details.slow_commit {
            fields.push(number("slow_commit", 1));
        }
        if let Some(result) = match self.details.write {
            Write::Committed => Some("committed"),
            Write::Replayed => Some("replayed"),
            Write::RolledBack => Some("rolled_back"),
            Write::Unconfirmed => Some("unconfirmed"),
            Write::Pending | Write::None => None,
        } {
            fields.push(attr("write_result", result));
        }
        if let Some(code) = self.details.sql_state {
            fields.push(attr("exception.code", code));
        }
        if self.details.retry {
            fields.push(attr("reconnect", "retry"));
        }
        if self.details.delivery_failure {
            fields.push(number("delivery_failure", 1));
        }
        if self.details.truncated {
            fields.push(number("truncated", 1));
        }
        if self.error
            && let Some(diagnostic) = &self.details.diagnostic
        {
            fields.push(attr("exception.type", diagnostic.kind()));
            fields.push(attr("exception.message", diagnostic.message()));
            let count = stack_parts.min(31usize.saturating_sub(fields.len()));
            for (&key, chunk) in STACK.iter().zip(diagnostic.stack()).take(count) {
                fields.push(attr(key, chunk));
            }
            if diagnostic.incomplete() || count < diagnostic.stack().len() {
                fields.push(number("stack_incomplete", 1));
            }
        }
        spans.push(
            Span {
                name,
                start,
                end,
                error: self.error,
                fields,
            }
            .encode(&trace, &root, parent.as_deref()),
        );
        if let Root::Command {
            kind,
            outcome,
            lane,
            wait,
            queue_depth,
            blocked_by,
            blocked_by_operation,
            ..
        } = &self.root
        {
            let mut queue = vec![
                attr("queue", lane),
                attr("kind", kind),
                attr("outcome", outcome),
                number("queue_depth", *queue_depth as u64),
                attr("blocked_by", blocked_by),
            ];
            if let Some(operation) = blocked_by_operation {
                queue.push(attr("blocked_by_operation", operation));
            }
            spans.push(
                Span {
                    name: "ws.queue_wait",
                    start,
                    end: (start + ns(*wait)).min(end),
                    error: false,
                    fields: queue,
                }
                .encode(&trace, &id::<8>()?, Some(&root)),
            );
        }
        let mut parents = Vec::<(String, u64, u64)>::with_capacity(self.details.steps.len());
        for step in &self.details.steps {
            let child = id::<8>()?;
            let (parent, first, last) = step
                .parent
                .and_then(|index| parents.get(index))
                .map_or((&root, start, end), |(id, start, end)| (id, *start, *end));
            let mut labels = Vec::new();
            if step.name == "auth.queue_wait"
                && let Some(depth) = self.details.auth_queue_depth
            {
                labels.push(number("queue_depth", depth as u64));
            }
            if step.name == "db.commit"
                && step.duration >= super::probe::SLOW
                && let Some(sample) = &self.details.probe
            {
                labels.push(attr("commit_probe", sample.status));
                for (key, value) in [
                    ("probe_lag_us", sample.lag_us),
                    ("probe_elapsed_us", sample.elapsed_us),
                    ("server_us", sample.server_us),
                ] {
                    if let Some(value) = value {
                        labels.push(number(key, value));
                    }
                }
                if let Some(category) = sample.category {
                    labels.push(attr("wait_event_type", category));
                }
                if let Some(event) = sample.event {
                    labels.push(attr("wait_event", event));
                }
            }
            if step.incomplete {
                labels.push(number("incomplete", 1));
            }
            if let Some((path, count)) = step.reader {
                labels.extend([
                    attr("reader", path),
                    attr("outcome", "cold"),
                    number("steps", count as u64),
                ]);
            }

            let at = end
                .saturating_sub(ns(self.ended.saturating_duration_since(step.start)))
                .clamp(first, last);
            let until = if step.incomplete {
                last
            } else {
                at.saturating_add(ns(step.duration)).min(last)
            };
            spans.push(
                Span {
                    name: step.name,
                    start: at,
                    end: until,
                    error: step.error,
                    fields: labels,
                }
                .encode(&trace, &child, Some(parent)),
            );
            parents.push((child, at, until));
        }
        Some(())
    }
}

async fn accepted(response: reqwest::Response) -> Option<bool> {
    let body = export::acknowledgement(response).await?;
    let reply: Value = serde_json::from_slice(&body).ok()?;
    let Some(partial) = reply.as_object()?.get("partialSuccess") else {
        return Some(true);
    };
    Some(match partial.as_object()?.get("rejectedSpans") {
        None => true,
        Some(n) => n == 0 || n == "0",
    })
}

impl Traces {
    pub(super) fn batch(&self, batch: &Pending) -> Option<Vec<u8>> {
        let mut spans = Vec::with_capacity(batch.spans);
        let clock = Instant::now();
        let epoch = export::nanos();
        for (request, count) in batch.requests.iter().zip(fit_stacks(batch)?) {
            request.encode(&mut spans, clock, epoch, count)?;
        }
        let resource = json!({"attributes":[
            attr("service.name","trace7"),attr("service.namespace","trace7"),
            attr("deployment.environment.name","production"),
            attr("service.instance.id",&self.pod),attr("service.version",&self.release),
        ]});
        let body = serde_json::to_vec(
            &json!({"resourceSpans":[{"resource":resource,"scopeSpans":[{"spans":spans}]}]}),
        )
        .ok()?;
        (body.len() <= 512 * 1024).then_some(body)
    }

    pub(super) async fn send(&self, client: &Client, batch: &Pending) -> Label {
        let Some(body) = self.batch(batch) else {
            return "dropped";
        };
        let response = client
            .post(self.endpoint.clone())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .timeout(Duration::from_millis(1800))
            .body(body)
            .send()
            .await;
        if let Ok(response) = response
            && accepted(response).await == Some(true)
        {
            "sent"
        } else {
            "failed"
        }
    }
}
