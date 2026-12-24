//! The socket keeps a bounded set of reply handles. No request IDs, boards,
//! client strings or diagnostics are retained in these handles. A report
//! without an exact match is a standalone error, never a guess at causality.
use super::{
    BATCH, Command, Details, Duration, Instant, Label, MAX_SPANS, Metrics, Pending, Request, Root,
    Write,
    wire::{attr, number},
};
use serde_json::Value;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug)]
pub(crate) struct BrowserError {
    pub kind: Label,
    pub source: Label,
    pub frames: Vec<BrowserFrame>,
    pub route: Label,
    pub step: Option<u32>,
    pub user_id: Option<String>,
    pub match_id: Option<String>,
    pub match_lookup: Option<String>,
}

#[derive(Debug)]
pub(crate) struct BrowserFrame {
    pub module: u64,
    pub line: u32,
    pub column: u32,
}

impl BrowserError {
    pub(super) fn fields(&self) -> Vec<Value> {
        let mut fields = vec![
            attr("error_type", self.kind),
            attr("source", self.source),
            attr("route", self.route),
        ];
        for (key, value) in [
            ("user_id", &self.user_id),
            ("match_id", &self.match_id),
            ("match_lookup", &self.match_lookup),
        ] {
            if let Some(id) = value {
                fields.push(attr(key, id));
            }
        }
        if let Some(step) = self.step {
            fields.push(number("replay_step", step.into()));
        }
        let keys = [
            ("frame1.module", "frame1.line", "frame1.column"),
            ("frame2.module", "frame2.line", "frame2.column"),
            ("frame3.module", "frame3.line", "frame3.column"),
            ("frame4.module", "frame4.line", "frame4.column"),
            ("frame5.module", "frame5.line", "frame5.column"),
        ];
        for ((module, line, column), frame) in keys.into_iter().zip(&self.frames) {
            fields.push(attr(module, &format!("{:012x}", frame.module)));
            fields.push(number(line, u64::from(frame.line)));
            fields.push(number(column, u64::from(frame.column)));
        }
        fields
    }
}

#[derive(Default, Clone)]
pub(crate) struct BrowserParent(Arc<Context>);

#[derive(Default)]
struct Context {
    // The exporter generates IDs, even when parent and child go out in
    // different batches. Unsampled, successful commands need no randomness.
    ids: OnceLock<Option<(String, String)>>,
    state: Mutex<State>,
}

#[derive(Default)]
enum State {
    #[default]
    Unlinked,
    Queued,
    Deferred {
        root: Root,
        ended: Instant,
        duration: Duration,
        write: Write,
    },
}

impl BrowserParent {
    pub(super) fn ids(
        &self,
        generate: impl FnOnce() -> Option<(String, String)>,
    ) -> Option<(String, String)> {
        self.0.ids.get_or_init(generate).clone()
    }

    pub(super) fn queued(&self) {
        *self.0.state.lock().unwrap() = State::Queued;
    }

    pub(super) fn defer(&self, root: Root, ended: Instant, duration: Duration, write: Write) {
        *self.0.state.lock().unwrap() = State::Deferred {
            root,
            ended,
            duration,
            write,
        };
    }
}

impl Command {
    pub(in crate::native) fn browser_parent(&mut self) -> Option<BrowserParent> {
        self.metrics.traces.as_ref()?;
        Some(self.browser.get_or_insert_with(Default::default).clone())
    }
}

impl Metrics {
    pub(crate) fn browser_reports_enabled(&self) -> bool {
        self.traces.is_some()
    }

    pub(crate) fn browser_error(&self, report: BrowserError, parent: Option<&BrowserParent>) {
        if self.endpoint.is_some() {
            self.data.lock().unwrap().browser_errors += 1;
        }
        if let Some(traces) = &self.traces {
            traces.pending.lock().unwrap().browser(report, parent);
        }
    }
}

impl Pending {
    fn browser(&mut self, report: BrowserError, parent: Option<&BrowserParent>) {
        // Limit untrusted traffic to four reports per flush and preserve
        // the normal reserves for rejected writes and server failures.
        // A deferred command needs its root, queue wait and browser error.
        if self.browser_reports >= 4 || self.spans + 3 > BATCH - 2 * MAX_SPANS {
            self.dropped += 1;
            return;
        }
        let link = parent.and_then(|parent| {
            let mut state = parent.0.state.lock().unwrap();
            let accepted = match std::mem::take(&mut *state) {
                State::Unlinked => false,
                State::Queued => true,
                State::Deferred {
                    root,
                    ended,
                    duration,
                    write,
                } => self.offer(
                    Request {
                        root,
                        link: Some(parent.clone()),
                        ended,
                        duration,
                        error: false,
                        details: Details {
                            write,
                            truncated: true,
                            ..Default::default()
                        },
                    },
                    false,
                ),
            };
            if !accepted {
                return None;
            }
            *state = State::Queued;
            Some(parent.clone())
        });
        self.browser_reports += 1;
        self.offer(
            Request {
                root: Root::Browser(report),
                link,
                ended: Instant::now(),
                duration: Duration::ZERO,
                error: true,
                details: Default::default(),
            },
            false,
        );
    }
}
