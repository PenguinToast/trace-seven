//! OTLP/HTTP JSON. Construct bodies and random correlation IDs only after
//! sampling, on the background exporter. Acknowledgements are size limited.
use super::{Client, Duration, Instant, Label, Pending, Request, Root, Traces, Write, export};
use serde_json::{Value, json};

fn id<const N: usize>() -> Option<String> {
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
fn attr(key: Label, value: &str) -> Value {
    json!({"key":key,"value":{"stringValue":value}})
}
fn number(key: Label, value: u64) -> Value {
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
        let kind = if parent.is_none() {
            2
        } else if self.name.starts_with("db.") {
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

impl Request {
    fn encode(&self, spans: &mut Vec<Value>, clock: Instant, epoch: u64) -> Option<()> {
        let trace = id::<16>()?;
        let root = id::<8>()?;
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
                ("ws.command", fields)
            }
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
        spans.push(
            Span {
                name,
                start,
                end,
                error: self.error,
                fields,
            }
            .encode(&trace, &root, None),
        );
        if let Root::Command {
            kind,
            outcome,
            lane,
            wait,
            ..
        } = &self.root
        {
            spans.push(
                Span {
                    name: "ws.queue_wait",
                    start,
                    end: (start + ns(*wait)).min(end),
                    error: false,
                    fields: vec![
                        attr("queue", lane),
                        attr("kind", kind),
                        attr("outcome", outcome),
                    ],
                }
                .encode(&trace, &id::<8>()?, Some(&root)),
            );
        }
        let mut parents = Vec::<String>::with_capacity(self.details.steps.len());
        for step in &self.details.steps {
            let child = id::<8>()?;
            let parent = step
                .parent
                .and_then(|index| parents.get(index))
                .unwrap_or(&root);
            let mut labels = Vec::new();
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
                .max(start);
            spans.push(
                Span {
                    name: step.name,
                    start: at,
                    end: if step.incomplete {
                        end
                    } else {
                        at.saturating_add(ns(step.duration)).min(end)
                    },
                    error: step.error,
                    fields: labels,
                }
                .encode(&trace, &child, Some(parent)),
            );
            parents.push(child);
        }
        Some(())
    }
}

async fn accepted(mut response: reqwest::Response) -> Option<bool> {
    if response.status() != reqwest::StatusCode::OK {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if body.len() + chunk.len() > 4096 {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    let reply: Value = serde_json::from_slice(&body).ok()?;
    reply.as_object()?;
    Some(match reply["partialSuccess"].get("rejectedSpans") {
        None => true,
        Some(n) => n == 0 || n == "0",
    })
}

impl Traces {
    pub(super) fn batch(&self, batch: &Pending) -> Option<Vec<u8>> {
        let mut spans = Vec::with_capacity(batch.spans);
        let clock = Instant::now();
        let epoch = export::nanos();
        for request in &batch.requests {
            request.encode(&mut spans, clock, epoch)?;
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
