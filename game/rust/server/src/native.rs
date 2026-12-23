//! In-process application. One FIFO per peer preserves command ordering
//! without blocking other games on a database query or password check.
mod account;
mod admin;
mod audience;
mod cluster;
mod commands;
mod matches;
pub(super) use matches::import::import_cli;
mod opponent;
mod peer;
mod pointers;
mod pool;
mod puzzles;
mod receipts;
mod registry;
mod reports;
mod rooms;
#[cfg(test)]
mod testdb;

use crate::{
    bridge::{ACCOUNT, App, Frame, SHUTDOWN},
    ws::Sockets,
};
use bytes::Bytes;
use pool::Pool;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs, io,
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

#[derive(Deserialize)]
struct Request {
    url: String,
    method: String,
    headers: HashMap<String, String>,
    client: ClientInfo,
}
#[derive(Deserialize)]
struct ClientInfo {
    origin: String,
    network: String,
    access: Access,
}
#[derive(Deserialize)]
struct Access {
    session: Option<String>,
    guest: Option<String>,
    operation: Option<String>,
}
struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Value,
    changed: Option<String>,
}

// Keep the socket identity out of all serializable response types.
#[derive(Clone)]
struct Identity {
    owner: String,
    user: Option<String>,
    session: Option<String>,
}

#[derive(Default)]
struct Update {
    value: Value,
    notifications: Vec<(String, Value)>,
    refresh_lobby: bool,
    private: bool,
    waiting: Option<audience::Table>,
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
        .map_err(|_| io::Error::other("Missing choice signing key"))?;
    KEY.set(
        secret
            .try_into()
            .map_err(|_| io::Error::other("Invalid choice signing key"))?,
    )
    .map_err(|_| io::Error::other("Already initialized"))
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

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

struct State {
    sockets: Arc<Sockets>,
    app: App,
    accounts: Pool,
    games: Pool,
    cluster: Option<cluster::Cluster>,
    public: bool,
    requests: Mutex<Budget>,
    refreshes: Mutex<Budget>,
    pointers: Mutex<Budget>,
    hello: Value,
}

fn greeting() -> io::Result<Value> {
    let manifest: Value = serde_json::from_slice(&fs::read("public/manifest.json")?)?;
    let version = manifest["version"]
        .as_str()
        .ok_or_else(|| io::Error::other("Missing browser version"))?;
    let release = env::var("GAME_RELEASE_NUMBER").unwrap_or_default();
    let release = if release.trim().is_empty() {
        0
    } else {
        release
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|n| *n <= 9_007_199_254_740_991)
            .ok_or_else(|| io::Error::other("Invalid GAME_RELEASE_NUMBER"))?
    };
    let commit = env::var("GAME_COMMIT_SHA").unwrap_or_default();
    if !commit.is_empty()
        && (commit.len() != 40
            || !commit
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    {
        return Err(io::Error::other("Invalid GAME_COMMIT_SHA"));
    }
    let version = if commit.is_empty() {
        version.to_owned()
    } else {
        let schema = manifest["replaySchema"]
            .as_u64()
            .ok_or_else(|| io::Error::other("Missing replay schema"))?;
        format!("last-address/{schema}-{commit}")
    };
    let catalog: Vec<Value> = serde_json::from_slice(&fs::read("server/releaseNotes.json")?)?;
    let notes = catalog
        .last()
        .ok_or_else(|| io::Error::other("Missing release notes"))?;
    Ok(json!({
        "hello": version, "heistEdition":trace7_heist::EDITION, "role":"player", "livePointers":true,
        "release": {
            "live":{"number":release, "commit":commit,"notes":{"title":notes["title"],"changes":notes["changes"]}},
            "earlier":[], "started":now(), "browser":manifest["browser"]
        }
    }))
}

// The trusted listener length-delimits its own metadata separately from
// client-controlled bytes. A body can never overwrite credential fields.
fn decode(bytes: &[u8]) -> Option<(Request, &[u8])> {
    let (size, rest) = bytes.split_first_chunk::<4>()?;
    let (meta, body) = rest.split_at_checked(u32::from_le_bytes(*size) as usize)?;
    Some((serde_json::from_slice(meta).ok()?, body))
}

impl State {
    fn send(&self, id: u32, value: &impl Serialize) {
        self.sockets
            .event(20, id, serde_json::to_vec(value).unwrap().into());
    }
    fn close(&self, id: u32, code: u16, reason: &str) {
        let mut data = code.to_le_bytes().to_vec();
        data.extend_from_slice(reason.as_bytes());
        self.sockets.event(22, id, data.into());
    }

    async fn http(&self, id: u32, bytes: &[u8]) {
        let (Some((req, body)), Ok(mut db)) = (decode(bytes), self.accounts.acquire().await) else {
            self.app.finish_account(
                id,
                Bytes::from_static(b"[503,[]]\n{\"error\":\"Account service unavailable.\"}"),
            );
            return;
        };
        let reply = account::http(&mut db, &req, body).await;
        // In replicated games the account listener also receives this
        // process's account commits, even if the HTTP caller disconnected.
        if let Some(owner) = reply.changed
            && self.cluster.is_none()
        {
            if req.client.access.operation.as_deref() == Some("profile") {
                // Tip claims return only {claimed:true}. Other devices still
                // need the new save revision, never the original tip data.
                let version = match reply.body.get("version").and_then(Value::as_i64) {
                    Some(version) => Some(version),
                    None => db
                        .query_one("SELECT version FROM accounts WHERE owner=$1", &[&owner])
                        .await
                        .and_then(|row| row.try_get::<_, i32>(0))
                        .ok()
                        .map(i64::from),
                };
                if let Some(version) = version {
                    registry::profile(self, &owner, version);
                }
            } else {
                registry::changed(self, &owner);
            }
        }
        let mut data = serde_json::to_vec(&(reply.status, reply.headers)).unwrap();
        data.push(b'\n');
        serde_json::to_writer(&mut data, &reply.body).unwrap();
        self.app.finish_account(id, data.into());
    }
}

struct Inbox {
    tx: mpsc::UnboundedSender<Bytes>,
    disconnected: Arc<AtomicBool>,
}

pub(crate) async fn run(
    app: App,
    sockets: Arc<Sockets>,
    mut frames: mpsc::Receiver<Frame>,
    ready: oneshot::Sender<()>,
) -> io::Result<()> {
    account::validate_config()?;
    if env::var_os("PUBLIC_ORIGIN").is_some_and(|v| !v.is_empty()) {
        return Err(io::Error::other(
            "The native backend currently supports local play only",
        ));
    }
    let lease = initialize().await.map_err(io::Error::other)?;
    install_key(&lease).await?;
    let (cluster, notices) = if env::var("GAME_MULTI_ACTIVE").as_deref() == Ok("1") {
        let (cluster, notices) = cluster::Cluster::open(&lease).await?;
        (Some(cluster), Some(notices))
    } else {
        (None, None)
    };
    #[cfg(feature = "native-push")]
    let push = rooms::push::start(&lease).await?;
    sockets.set_archive(
        [
            "history",
            "log",
            "replay",
            "matchTotals",
            "spectatorLog",
            "linkedReplay",
            "playerCard",
            "visitPlayerCard",
            "previewPlayerCard",
            "adminLog",
            "adminDirectory",
            "adminReplay",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
    );
    let state = Arc::new(State {
        sockets,
        app,
        hello: greeting()?,
        accounts: Pool::new(4),
        games: Pool::new(8),
        cluster,
        public: env::var_os("PUBLIC_ORIGIN").is_some_and(|v| !v.is_empty()),
        requests: Mutex::new(Budget::new(120, 10)),
        refreshes: Mutex::new(Budget::new(12, 1)),
        pointers: Mutex::new(Budget::new(20, 12)),
    });
    let mut jobs = JoinSet::new();
    let mut inboxes = HashMap::<u32, Inbox>::new();
    let _ = ready.send(());
    let lost = closed(&lease);
    tokio::pin!(lost);
    let notifications = cluster::listen(&state, notices);
    tokio::pin!(notifications);
    loop {
        let next = tokio::select! {
            _ = &mut lost => return Err(io::Error::other("Primary game session lost")),
            result = &mut notifications => return result,
            Some(result) = jobs.join_next() => { result?; continue; }
            next = frames.recv() => next,
        };
        let Some(Frame { kind, id, payload }) = next else {
            break;
        };
        match kind {
            SHUTDOWN => break,
            ACCOUNT => {
                let state = state.clone();
                jobs.spawn(async move {
                    state.http(id, &payload).await;
                });
            }
            10 => {
                let Some((request, _)) = decode(&payload) else {
                    state.close(id, 1008, "Invalid request");
                    continue;
                };
                // Sockets::input has already reserved at most 12 outstanding
                // commands per peer and 128 in total, until event 24.
                let (tx, rx) = mpsc::unbounded_channel();
                let disconnected = Arc::new(AtomicBool::new(false));
                inboxes.insert(
                    id,
                    Inbox {
                        tx,
                        disconnected: disconnected.clone(),
                    },
                );
                jobs.spawn(peer::serve(state.clone(), id, request, rx, disconnected));
            }
            11 => {
                if !inboxes
                    .get(&id)
                    .is_some_and(|inbox| inbox.tx.send(payload).is_ok())
                {
                    state.sockets.event(24, id, Bytes::new());
                }
            }
            12 => registry::pointer(&state, id, &payload),
            13 => {
                if let Some(inbox) = inboxes.remove(&id) {
                    inbox.disconnected.store(true, Ordering::Release);
                }
            }
            _ => return Err(io::Error::other("Unknown application frame")),
        }
    }
    drop(inboxes);
    #[cfg(feature = "native-push")]
    if let Some(worker) = push {
        worker.abort();
    }
    while let Some(result) = jobs.join_next().await {
        result?;
    }
    Ok(())
}
