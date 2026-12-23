//! In-process application. One FIFO per peer preserves command ordering
//! without blocking other games on a database query or password check.
mod account;
mod admin;
mod admission;
mod archive;
mod audience;
mod cluster;
mod commands;
mod delivery;
mod matches;
#[cfg(feature = "native-metrics")]
pub(crate) mod metrics;
pub(super) use matches::{import::import_cli, preflight::cli as check_saves_cli};
mod opponent;
mod outbound;
mod peer;
mod pointers;
mod pool;
mod portraits;
mod puzzles;
pub(super) use puzzles::puzzle_cli;
mod receipts;
mod registry;
mod releases;
mod reports;
mod rooms;
mod spans;
#[cfg(test)]
mod testdb;

use crate::{
    app::{Account, AccountResponse, Frame, Input, Request},
    ws::Sockets,
};
use pool::Pool;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    env, io,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinSet,
};
use trace7_database::native::{closed, initialize};
use trace7_network::Budget;

struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Value,
    changed: Option<String>,
    changes: Vec<cluster::Change>,
}

use account::Identity;

#[derive(Default)]
struct Update {
    value: Value,
    /// Only a fresh deal consumes a guest start. Resuming a puzzle returns
    /// the same match id without creating another recording.
    new_deal: bool,
    board: Option<delivery::Board>,
    notifications: Vec<delivery::Notice>,
    refresh_lobby: bool,
    private: bool,
    preview: Option<String>,
    waiting: Option<delivery::Waiting>,
    seating: Option<audience::Event>,
}

static KEY: OnceLock<[u8; 32]> = OnceLock::new();
pub(super) async fn install_key(lease: &tokio_postgres::Client) -> io::Result<()> {
    let secret: Vec<u8> = lease
        .query_one(
            "SELECT secret FROM choice_signing WHERE id AND octet_length(secret)=32",
            &[],
        )
        .await
        .and_then(|r| r.try_get(0))
        .map_err(|_| crate::diagnostic::configuration("Missing choice signing key"))?;
    KEY.set(
        secret
            .try_into()
            .map_err(|_| crate::diagnostic::configuration("Invalid choice signing key"))?,
    )
    .map_err(|_| crate::diagnostic::configuration("Already initialized"))
}

fn signing_key() -> &'static [u8; 32] {
    KEY.get()
        .expect("server signing key initialized before admission")
}

fn plain(s: &str, max: usize, multiline: bool) -> bool {
    s.encode_utf16().count() <= max
        && s.chars().all(|c| {
            let bidi = matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
            (multiline && matches!(c, '\n' | '\t')) || (!c.is_control() && !bidi)
        })
}

fn hosted() -> bool {
    #[cfg(test)]
    if let Ok(value) = testdb::HOSTED.try_with(|&hosted| hosted) {
        return value;
    }
    env::var_os("PUBLIC_ORIGIN").is_some_and(|v| !v.is_empty())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

struct State {
    sockets: Arc<Sockets>,
    #[cfg(feature = "native-metrics")]
    telemetry: Option<Arc<metrics::Metrics>>,
    accounts: Pool,
    games: Pool,
    admission: admission::Admission,
    archive_admission: archive::Admission,
    cluster: Option<cluster::Cluster>,
    public: bool,
    public_origins: Vec<String>,
    requests: Mutex<Budget>,
    refreshes: Mutex<Budget>,
    pointers: Mutex<Budget>,
    portraits: portraits::Portraits,
    audience: audience::Presence,
    hello: Value,
}

impl State {
    #[cfg(feature = "native-metrics")]
    fn monitor(mut self, telemetry: Option<Arc<metrics::Metrics>>) -> Self {
        if let Some(metrics) = &telemetry {
            self.bind_metrics(metrics);
        }
        self.telemetry = telemetry;
        self
    }

    #[cfg(feature = "native-metrics")]
    fn bind_metrics(&mut self, telemetry: &Arc<metrics::Metrics>) {
        self.games.monitor(telemetry, metrics::Component::Game);
        self.accounts
            .monitor(telemetry, metrics::Component::Account);
    }

    /// Route one admitted input to its socket FIFO or account job.
    fn dispatch(
        self: &Arc<Self>,
        frame: Input,
        jobs: &mut JoinSet<()>,
        inboxes: &mut HashMap<u32, Inbox>,
    ) -> bool {
        match frame {
            Input::Shutdown => return false,
            Input::Account(job) => {
                let state = self.clone();
                jobs.spawn(async move {
                    state.http(job).await;
                });
            }
            Input::Open(id, request) => {
                // Each command owns an admission ticket until completion.
                let (tx, rx) = mpsc::unbounded_channel();
                let disconnected = Arc::new(AtomicBool::new(false));
                inboxes.insert(
                    id,
                    Inbox {
                        tx,
                        disconnected: disconnected.clone(),
                    },
                );
                jobs.spawn(peer::serve(self.clone(), id, *request, rx, disconnected));
            }
            Input::Command(id, frame) => {
                if !inboxes
                    .get(&id)
                    .is_some_and(|inbox| inbox.tx.send(frame).is_ok())
                {
                    self.sockets.complete(id, false);
                }
            }
            Input::Pointer(id, payload) => registry::pointer(self, id, &payload),
            Input::Closed(id) => {
                if let Some(inbox) = inboxes.remove(&id) {
                    inbox.disconnected.store(true, Ordering::Release);
                }
            }
        }
        true
    }

    fn send(&self, id: u32, value: &impl Serialize) {
        self.sockets
            .send(id, serde_json::to_vec(value).unwrap().into(), false);
    }
    fn close(&self, id: u32, code: u16, reason: &str) {
        self.sockets.close(id, code, reason);
    }

    async fn http(&self, job: Box<Account>) {
        let Ok(db) = self.accounts.acquire().await else {
            let _ = job.reply.send(AccountResponse {
                status: 503,
                headers: Vec::new(),
                body: serde_json::json!({"error":"Account service unavailable."}),
            });
            return;
        };
        let req = &job.request;
        let reply = account::http(db, req, &job.body);
        #[cfg(feature = "native-metrics")]
        let reply = {
            drop(job.queued);
            job.timing.scope(reply)
        };
        let reply = reply.await;
        // A cluster listener handles our own commits as well as remote ones.
        // Without a listener, dispatch here after commit, even if the request
        // was disconnected. Each recipient rechecks grants and its session.
        if self.cluster.is_none() {
            if let Some(owner) = reply.changed {
                let profile = req.client.access.operation.as_deref() == Some("profile");
                registry::account(self, &owner, profile);
            }
            for change in reply.changes {
                registry::remote(self, change).await;
            }
        }
        let _ = job.reply.send(AccountResponse {
            status: reply.status,
            headers: reply.headers,
            body: reply.body,
        });
    }
}

struct Inbox {
    tx: mpsc::UnboundedSender<Frame>,
    disconnected: Arc<AtomicBool>,
}

pub(crate) async fn run(
    #[cfg(feature = "native-metrics")] telemetry: Option<Arc<metrics::Metrics>>,
    sockets: Arc<Sockets>,
    mut frames: mpsc::Receiver<Input>,
    ready: oneshot::Sender<()>,
    public_origins: Vec<String>,
) -> io::Result<()> {
    account::validate_config(&public_origins)?;
    let mut lease = initialize()
        .await
        .map_err(crate::diagnostic::database_setup)?;
    if !public_origins.is_empty() || env::var("GAME_MULTI_ACTIVE").as_deref() == Ok("1") {
        matches::import::require_cutover(&lease).await?;
    }
    install_key(&lease).await?;
    let (cluster, notices) = if env::var("GAME_MULTI_ACTIVE").as_deref() == Ok("1") {
        let (cluster, notices) = cluster::Cluster::open(&lease).await?;
        (Some(cluster), Some(notices))
    } else {
        (None, None)
    };
    #[cfg(feature = "native-push")]
    let push = rooms::push::start(&lease).await?;
    let state = State {
        sockets,
        #[cfg(feature = "native-metrics")]
        telemetry: None,
        hello: releases::greeting(cluster.is_some().then_some(&mut lease)).await?,
        accounts: Pool::new(4),
        games: Pool::new(8),
        admission: Default::default(),
        archive_admission: Default::default(),
        cluster,
        public: !public_origins.is_empty(),
        public_origins,
        requests: Mutex::new(Budget::new(120, 10)),
        refreshes: Mutex::new(Budget::new(12, 1)),
        portraits: portraits::Portraits::default(),
        audience: audience::Presence::default(),
        pointers: Mutex::new(Budget::new(20, 12)),
    };
    #[cfg(feature = "native-metrics")]
    let state = state.monitor(telemetry);
    let state = Arc::new(state);
    #[cfg(feature = "native-metrics")]
    let telemetry = state.telemetry.as_ref().map(metrics::Metrics::start);
    let mail = account::mail::reports::start();
    let _retention = matches::retention::start(state.clone());
    let mut jobs = JoinSet::new();
    let mut inboxes = HashMap::<u32, Inbox>::new();
    let _ = ready.send(());
    let lost = closed(&lease);
    tokio::pin!(lost);
    let notifications = cluster::listen(&state, notices);
    tokio::pin!(notifications);
    loop {
        let next = tokio::select! {
            _ = &mut lost => return Err(crate::diagnostic::configuration("Primary game session lost")),
            result = &mut notifications => return result,
            Some(result) = jobs.join_next() => { result?; continue; }
            next = frames.recv() => next,
        };
        let Some(frame) = next else {
            break;
        };
        if !state.dispatch(frame, &mut jobs, &mut inboxes) {
            break;
        }
    }
    drop(frames);
    drop(inboxes);
    #[cfg(feature = "native-push")]
    if let Some(worker) = push {
        worker.abort();
    }
    while let Some(result) = jobs.join_next().await {
        result?;
    }
    if let Some(worker) = mail {
        worker.close().await;
    }
    #[cfg(feature = "native-metrics")]
    if let Some(worker) = telemetry {
        worker.stop().await;
    }
    Ok(())
}
