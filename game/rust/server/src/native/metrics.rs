//! Only allowlisted dimensions reach the exporter. No request bodies, URLs,
//! error text, identifiers or raw operation names are retained in a sample.
mod contention;
pub(super) use contention::{Active, Component, Waiting};
mod export;
pub(crate) use export::Worker;
pub(super) mod game;
pub(super) mod observe;
mod otlp;
mod queue;
pub(super) use queue::{Job, Work};
pub(crate) use queue::{Operation, Queued};
mod storage;
#[cfg(test)]
mod tests;
mod trace;
pub(crate) use trace::browser::{BrowserError, BrowserFrame, BrowserParent};
pub(crate) use trace::capture;
pub(super) use trace::position::match_lookup;
pub(crate) use trace::socket::SocketTrace;
#[cfg(test)]
pub(in crate::native) use trace::tests::sink;

use super::{commands, receipts};
use crate::app::ARCHIVE;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

type Label = &'static str;
type Series<const N: usize, T> = BTreeMap<[Label; N], T>;

const METHODS: &[Label] = &["GET", "HEAD", "POST", "other"];
const ROUTES: &[Label] = &["health", "api", "asset", "other"];
const STATUS: &[Label] = &["aborted", "1xx", "2xx", "3xx", "4xx", "5xx", "other"];
/// Both exporters classify a response from the same status code. Code
/// zero denotes a request that ended without an HTTP response.
#[derive(Clone, Copy)]
struct HttpStatus(u16);

impl HttpStatus {
    fn class(self) -> Label {
        match self.0 {
            0 => "aborted",
            100..=599 => STATUS[usize::from(self.0 / 100)],
            _ => "other",
        }
    }
}

const OUTCOMES: &[Label] = &["ok", "rejected", "error", "disconnected"];
const UPGRADES: &[Label] = &[
    "accepted",
    "unavailable",
    "origin",
    "capacity",
    "rate_limit",
    "protocol",
];
const CLOSES: &[Label] = &[
    "normal",
    "restart",
    "session",
    "policy",
    "retry",
    "abnormal",
    "other",
    "hello_timeout",
    "heartbeat_timeout",
    "rate_limit",
    "capacity",
    "backpressure",
    "protocol",
];
// Mirrors the finite public command vocabulary. Adding a route to the server
// never implicitly authorizes exporting its name.
const READ: &[Label] = &[
    "adminSpectate",
    "playSpeed",
    commands::DECODE_FAILURE,
    "puzzles",
    "puzzleAuthorPlay",
    "puzzleDrafts",
    "puzzleDraft",
    "puzzleStats",
    "puzzleComments",
    "communityPuzzles",
    "communityPuzzle",
    "matchHistory",
    "openMatches",
    "chapterAttempt",
    "inspect",
    "roomDefaults",
    "joinPushStatus",
    "followLobby",
    "followSpectators",
    "watch",
    "replayLink",
    "puzzleSolution",
    "spectate",
    "unfollow",
];
const WRITE: &[Label] = &[
    "adminCloseReport",
    "setPlayerPrivacy",
    "savePuzzleDraft",
    "publishPuzzle",
    "deletePuzzleDraft",
    "postPuzzleComment",
    "deletePuzzleComment",
    "reportBug",
    "solo",
    "abandonHeist",
    "opponentSteps",
    "opponentNext",
    "room",
    "join",
    "leave",
    "deck",
    "ready",
    "switch",
    "roomActive",
    "setJoinPush",
    "setReplayLink",
    "lobbyChat",
    "roomChat",
    "spectatorChat",
    "closeViewing",
    "chat",
    "move",
    "rewind",
    "answer",
    "share",
    "rematch",
    "swapRematch",
    "dismissOffer",
];
const REJECTIONS: &[(Label, &[Label])] = &[
    (
        "move",
        &[
            "stale_board",
            "match_over",
            "unavailable_action",
            "session",
            "missing_receipt",
            "rate_limit",
            "receipt_conflict",
        ],
    ),
    (
        "solo",
        &["open_limit", "missing_receipt", "rate_limit", "session"],
    ),
    ("rewind", &["stale_board", "open_limit", "missing_receipt"]),
    (
        "abandonHeist",
        &[
            "stale_board",
            "heist_changed",
            "heist_ended",
            "missing_receipt",
        ],
    ),
    (
        "other",
        &["open_limit", "session", "missing_receipt", "rate_limit"],
    ),
];

const LATENCY: &[f64] = &[
    0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1., 2.5, 5., 15.,
];
const OPERATION: &[f64] = &[
    0.01, 0.025, 0.05, 0.075, 0.1, 0.15, 0.2, 0.25, 0.35, 0.5, 1., 1.5, 2.5, 5.,
];

fn known(labels: &[Label], value: &str) -> Option<Label> {
    labels.iter().copied().find(|s| *s == value)
}

#[derive(Clone, Default)]
struct Histogram {
    sum: f64,
    min: Option<f64>,
    max: Option<f64>,
    buckets: [u64; OPERATION.len() + 1],
}
impl Histogram {
    fn record(&mut self, bounds: &[f64], seconds: f64) {
        let index = bounds.partition_point(|limit| *limit < seconds);
        self.buckets[index] += 1;
        self.sum += seconds;
        self.min = Some(self.min.map_or(seconds, |min| min.min(seconds)));
        self.max = Some(self.max.map_or(seconds, |max| max.max(seconds)));
    }
}

#[derive(Clone, Default)]
struct Snapshot {
    queue: queue::Stats,
    contention: contention::Stats,
    games: game::Stats,
    exports: Series<1, i64>,
    browser_errors: i64,
    sockets: i64,
    storage: Option<storage::Usage>,
    storage_attempt: Option<Instant>,
    requests: Series<3, i64>,
    upgrades: Series<1, i64>,
    closes: Series<1, i64>,
    rejections: Series<2, i64>,
    http: Series<2, Histogram>,
    command: Series<2, Histogram>,
    operation: Series<1, Histogram>,
    wait: Series<1, Histogram>,
}
impl Snapshot {
    // Export zeroes before traffic to establish cumulative baselines. Keep
    // method off latency and outcome off per-path buckets for the scrape budget.
    fn baseline() -> Self {
        let mut data = Self {
            games: game::Stats::baseline(),
            ..Default::default()
        };
        for outcome in ["sent", "failed", "dropped"] {
            data.exports.insert([outcome], 0);
        }
        for &route in ROUTES {
            for &status in STATUS {
                data.http.entry([route, status]).or_default();
                for &method in METHODS {
                    data.requests.insert([route, status, method], 0);
                }
            }
        }
        for &outcome in UPGRADES {
            data.upgrades.insert([outcome], 0);
        }
        for &reason in CLOSES {
            data.closes.insert([reason], 0);
        }
        for &(path, reasons) in REJECTIONS {
            for &reason in reasons.iter().chain(["other"].iter()) {
                data.rejections.insert([path, reason], 0);
            }
        }
        for kind in ["hello", "invalid", "read", "write"] {
            for &outcome in OUTCOMES {
                data.command.entry([kind, outcome]).or_default();
            }
        }
        for &path in ["hello", "invalid"]
            .iter()
            .chain(READ)
            .chain(ARCHIVE)
            .chain(WRITE)
        {
            data.operation.entry([path]).or_default();
        }
        for work in queue::LANES {
            data.wait.entry([work]).or_default();
        }
        data
    }
}

pub(crate) struct Metrics {
    endpoint: Option<reqwest::Url>,
    traces: Option<trace::Traces>,
    data: Mutex<Snapshot>,
}

impl Metrics {
    pub(crate) fn upgrade(&self, outcome: &str) {
        if self.endpoint.is_none() {
            return;
        }
        let mut data = self.data.lock().unwrap();
        if outcome == "accepted" {
            data.sockets += 1;
        }
        *data
            .upgrades
            .entry([known(UPGRADES, outcome).unwrap_or("protocol")])
            .or_default() += 1;
    }
    pub(crate) fn closed(&self, reason: &str) {
        if self.endpoint.is_none() {
            return;
        }
        let mut data = self.data.lock().unwrap();
        data.sockets = (data.sockets - 1).max(0);
        *data
            .closes
            .entry([known(CLOSES, reason).unwrap_or("other")])
            .or_default() += 1;
    }
    #[cfg(test)]
    pub(crate) fn http(
        &self,
        method: &str,
        route: &str,
        status: u16,
        ms: f64,
        operation: Option<Label>,
    ) {
        self.http_observation(
            method,
            route,
            status,
            ms,
            operation,
            trace::Details::default(),
        )
    }

    fn http_observation(
        &self,
        method: &str,
        route: &str,
        status: u16,
        ms: f64,
        operation: Option<Label>,
        details: trace::Details,
    ) {
        if !ms.is_finite() || ms < 0. {
            return;
        }
        let method = known(METHODS, method).unwrap_or("other");
        let route = known(ROUTES, route).unwrap_or("other");
        let status = HttpStatus(status);
        if let Some(traces) = &self.traces {
            traces.http(method, route, status, ms, operation, details);
        }
        if self.endpoint.is_none() {
            return;
        }
        let status = status.class();
        let mut data = self.data.lock().unwrap();
        data.http
            .entry([route, status])
            .or_default()
            .record(LATENCY, ms / 1000.);
        *data.requests.entry([route, status, method]).or_default() += 1;
    }
    pub(super) fn dequeue(self: &Arc<Self>, received: Instant) -> Command {
        let started = Instant::now();
        Command {
            metrics: self.clone(),
            started,
            wait: started.saturating_duration_since(received),
            work: None,
            queue_depth: 0,
            blocked_by: "idle",
            blocked_by_operation: None,
            kind: "invalid",
            path: "invalid",
            outcome: "rejected",
            rejection: "other",
            details: Default::default(),
            browser: None,
        }
    }
}

// The guard covers the entire command, including subscriptions, acknowledgement
// and early failures. Verified position details are for failure traces only.
pub(super) struct Command {
    metrics: Arc<Metrics>,
    started: Instant,
    wait: Duration,
    work: Option<Work>,
    queue_depth: usize,
    blocked_by: Label,
    blocked_by_operation: Option<Label>,
    kind: Label,
    path: Label,
    outcome: Label,
    rejection: Label,
    details: trace::Details,
    browser: Option<BrowserParent>,
}

impl Command {
    pub(super) fn solo(&mut self, request: &serde_json::Value) {
        self.details.solo = Some(if request.get("heist").is_some() {
            "heist"
        } else if request.get("puzzle").is_some() {
            "puzzle"
        } else if request["runId"] == "lessons" {
            "lesson"
        } else if request.get("chapter").is_some() {
            "campaign"
        } else {
            "skirmish"
        });
    }

    pub(super) fn delivery_failed(&mut self) {
        self.details.delivery_failure = true;
    }

    pub(super) fn committed(&self) -> bool {
        self.details.write == trace::Write::Committed
    }

    pub(super) fn board_rejected(&mut self, owner: &str, id: &str, frame: &serde_json::Value) {
        // The client rejected a delivery. The original move may have committed.
        self.dispatched(commands::DECODE_FAILURE, None, false);
        self.delivery_failed();
        self.outcome = "rejected";
        self.rejection = "client_decode";
        self.identify(
            owner,
            Some(id),
            &serde_json::json!({"match":id,"revision":frame["revision"]}),
        );
    }

    pub(super) fn hello(&mut self, failure: Option<super::peer::HelloFailure>) {
        use super::{account::HelloError, peer::HelloFailure::*};
        self.kind = "hello";
        self.path = "hello";
        (self.outcome, self.rejection) = match failure {
            None => ("ok", "other"),
            Some(Pool | Account(HelloError::Database)) => {
                self.details.database_failure = true;
                ("error", "other")
            }
            Some(Connection) => ("error", "other"),
            Some(Protocol) => ("rejected", "protocol"),
            Some(RateLimit) => ("rejected", "rate_limit"),
            Some(Account(HelloError::Origin)) => ("rejected", "origin"),
            Some(Account(HelloError::Session)) => ("rejected", "session"),
            Some(Account(HelloError::MissingGuest)) => ("rejected", "missing_guest"),
            Some(Account(HelloError::InvalidGuest)) => ("rejected", "invalid_guest"),
            Some(Account(HelloError::Claimed)) => ("rejected", "claimed"),
        };
    }
    pub(super) fn dispatched(
        &mut self,
        op: &str,
        error: Option<&commands::Error>,
        disconnected: bool,
    ) {
        (self.kind, self.path) = Operation::classify(op);
        self.outcome = match error {
            None if disconnected
                && matches!(
                    self.details.write,
                    trace::Write::Committed | trace::Write::Replayed
                ) =>
            {
                self.delivery_failed();
                "ok"
            }
            _ if disconnected => "disconnected",
            None => "ok",
            Some(commands::Error::Unavailable) => {
                self.details.database_failure = true;
                "error"
            }
            Some(commands::Error::Internal) => "error",
            Some(commands::Error::Expired) => {
                self.rejection = "session";
                "rejected"
            }
            Some(commands::Error::Message(_)) if self.details.database_failure => "error",
            Some(commands::Error::Message(message)) => {
                self.rejection = match message.as_str() {
                    "The board changed. Select the action again." => "stale_board",
                    "The match was rewound. Reopen the log." => "stale_log",
                    "Table unavailable" => "table_unavailable",
                    "The match is over" => "match_over",
                    "That action is unavailable" => "unavailable_action",
                    receipts::MISSING => "missing_receipt",
                    "Request ID already used" => "receipt_conflict",
                    "Too many requests. Please wait." => "rate_limit",
                    "This is no longer your current heist." => "heist_changed",
                    "This heist has already ended." => "heist_ended",
                    "You have 16 open matches. Finish or concede one to free a slot."
                    | "Your opponent has 16 open matches. Ask them to finish or concede one, then try again." => {
                        "open_limit"
                    }
                    _ => "other",
                };
                "rejected"
            }
        };
    }
}

impl Drop for Command {
    fn drop(&mut self) {
        let seconds = self.started.elapsed().as_secs_f64();
        self.stop_work();
        let lane = if ARCHIVE.contains(&self.path) {
            "archive"
        } else {
            "game"
        };
        if let Some(traces) = &self.metrics.traces {
            let details = std::mem::take(&mut self.details);
            traces.command(self, lane, details);
        }
        if self.metrics.endpoint.is_none() {
            return;
        }
        self.measure(&mut self.metrics.data.lock().unwrap(), lane, seconds);
    }
}

impl Command {
    fn measure(&self, data: &mut Snapshot, lane: Label, seconds: f64) {
        data.wait
            .entry([lane])
            .or_default()
            .record(LATENCY, self.wait.as_secs_f64());
        data.command
            .entry([self.kind, self.outcome])
            .or_default()
            .record(LATENCY, seconds);
        data.operation
            .entry([self.path])
            .or_default()
            .record(OPERATION, seconds);
        if self.kind == "write" && self.outcome == "rejected" {
            let &(path, reasons) = REJECTIONS
                .iter()
                .find(|(path, _)| *path == self.path)
                .unwrap_or_else(|| REJECTIONS.last().unwrap());
            let reason = known(reasons, self.rejection).unwrap_or("other");
            *data.rejections.entry([path, reason]).or_default() += 1;
        }
    }
}
