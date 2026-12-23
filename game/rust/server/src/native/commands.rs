//! Validate the envelope before dispatch. The account, mutation and receipt
//! live in one transaction. Only committed updates reach subscriptions.
use super::{Identity, State, Update, account, admin, matches, puzzles, receipts, reports, rooms};
use matches::opponent::{Choice, Mode, Offer};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio_postgres::{IsolationLevel, Transaction};

#[derive(Debug)]
pub(super) enum Error {
    Message(String),
    Unavailable,
    Expired,
}
pub(super) type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(super) fn internal() -> Self {
        Self::Message("Could not apply this decision. Reopen the saved board.".into())
    }
}
impl From<account::Unavailable> for Error {
    fn from(_: account::Unavailable) -> Self {
        Self::Unavailable
    }
}
impl From<tokio_postgres::Error> for Error {
    fn from(error: tokio_postgres::Error) -> Self {
        #[cfg(feature = "native-metrics")]
        super::metrics::observe::database_failure(&error);
        if trace7_database::native::connection_lost(&error) {
            Self::Unavailable
        } else {
            Self::internal()
        }
    }
}
impl From<&str> for Error {
    fn from(message: &str) -> Self {
        Self::Message(message.into())
    }
}

pub(super) struct Client<'a> {
    pub hello: &'a Value,
    pub identity: &'a Identity,
    pub connection: &'a str,
    pub network: &'a str,
    pub disconnected: &'a AtomicBool,
    pub in_lobby: bool,
    pub following: Option<&'a Value>,
    pub waiting: Option<&'a str>,
}

pub(super) fn identifier(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| valid_id(s))
}

pub(super) fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn allowed_guest(op: &str) -> bool {
    matches!(
        op,
        "solo"
            | "abandonHeist"
            | "watch"
            | "move"
            | "rewind"
            | "rematch"
            | "playSpeed"
            | "opponentSteps"
            | "opponentNext"
            | "openMatches"
            | "matchHistory"
            | "matchTotals"
            | "chapterAttempt"
            | "replayLink"
            | "setReplayLink"
            | "linkedReplay"
            | "log"
            | "history"
            | "replay"
            | "puzzleSolution"
            | "puzzles"
            | "communityPuzzle"
            | "communityPuzzles"
            | "puzzleStats"
            | "puzzleComments"
            | "visitPlayerCard"
    )
}

fn cost(op: &str, p: &Value) -> u32 {
    match op {
        "puzzleAuthorPlay" if p["mode"] == "record" => {
            let puzzle = &p["puzzle"];
            let line = match p["line"].as_u64() {
                Some(n @ 1..=7) => &puzzle["alternatives"][n as usize - 1],
                _ => puzzle,
            };
            let count = p
                .get("moves")
                .unwrap_or(&line["moves"])
                .as_array()
                .map_or(0, Vec::len);
            2 + (count / 20).min(20) as u32
        }
        "solo" | "rewind" | "rematch" | "swapRematch" | "history" | "replay" | "linkedReplay" => 20,
        "followLobby" | "lobbyChat" | "spectate" | "spectatorChat" | "setPlayerPrivacy" => 5,
        "setJoinPush" | "spectatorLog" | "publishPuzzle" | "puzzleSolution" | "matchTotals" => 20,
        "followSpectators" | "puzzles" | "communityPuzzles" | "puzzleDrafts"
        | "postPuzzleComment" => 5,
        "playerCard" | "previewPlayerCard" | "adminDirectory" | "adminSpectate" => 5,
        "adminReplay" | "adminLog" => 20,
        "visitPlayerCard" | "reportBug" => 10,
        "puzzleStats" | "communityPuzzle" | "matchHistory" | "openMatches" | "chapterAttempt"
        | "savePuzzleDraft" => 3,
        _ => 1,
    }
}

const INVALID: &str = "Invalid request";

pub(super) async fn read_snapshot(
    state: &State,
    client: &Client<'_>,
    op: &str,
    p: &Value,
) -> Result<Update> {
    let mut db = state
        .games
        .acquire()
        .await
        .map_err(|_| Error::Unavailable)?;
    let read = async {
        let tx = db
            .build_transaction()
            .read_only(true)
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await?;
        if !account::valid(&tx, client.identity).await? {
            return Err(Error::Expired);
        }
        let dispatch = handle(&tx, client, op, p, false);
        #[cfg(feature = "native-metrics")]
        let dispatch = super::metrics::observe::read_span("ws.dispatch", dispatch);
        let update = dispatch.await?;
        tx.commit().await?;
        Ok(update)
    };
    #[cfg(feature = "native-metrics")]
    let read = super::metrics::observe::read_span("db.transaction", read);
    let mut update = read.await?;
    // A profile edit may have committed after the repeatable-read snapshot.
    state.portraits.attach(&*db, &mut update).await?;
    if !account::valid(&*db, client.identity).await? {
        return Err(Error::Expired);
    }
    if op == "matchTotals" {
        // A repeatable-read snapshot protects the scan. Backfill the complete
        // aggregate outside it using a branch-guarded update.
        let id = p["match"].as_str().ok_or_else(Error::internal)?;
        let branch = p["branch"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(Error::internal)?;
        matches::retention::backfill_totals(&db, id, branch, &update.value)
            .await
            .map_err(Error::Message)?;
    }
    if op == "adminDirectory" || admin::reads_board(op) || op == "adminUpdate" {
        reports::require_admin(&*db, client.identity).await?;
    }
    Ok(update)
}

// A live match command can hold two reconstructed positions and a pending
// database read across an await. Keep that future out of every idle peer,
// event handler and retry arm. Only the active command needs its storage.
fn handle(
    tx: &Transaction<'_>,
    client: &Client<'_>,
    op: &str,
    p: &Value,
    recovering: bool,
) -> impl Future<Output = Result<Update>> {
    Box::pin(execute(tx, client, op, p, recovering))
}

async fn execute(
    tx: &Transaction<'_>,
    client: &Client<'_>,
    op: &str,
    p: &Value,
    recovering: bool,
) -> Result<Update> {
    if op == "lobbyChat" && !client.in_lobby {
        return Err("Open Multiplayer to chat in the lobby.".into());
    }
    if puzzles::handles(op) {
        return puzzles::handle(tx, client.identity, op, p)
            .await
            .map_err(Error::Message);
    }
    if admin::reads_board(op) || op == "adminUpdate" {
        return admin::board(tx, client.identity, client.following, op, p).await;
    }
    if reports::handles(op) {
        return reports::handle(tx, client.identity, op, p, client.hello).await;
    }
    if rooms::handles(op) {
        return rooms::handle(tx, client.identity, op, p, recovering)
            .await
            .map_err(Error::Message);
    }
    if matches::handles(op) {
        return matches::handle(tx, client.identity, op, p)
            .await
            .map_err(Error::Message);
    }
    match op {
        "followSpectators" => rooms::follow::read(tx, client.identity, p)
            .await
            .map_err(Error::Message),
        "spectatorChat" if p.get("room").is_some() => {
            let address = client
                .waiting
                .filter(|address| p["room"] == **address && p.get("match").is_none())
                .ok_or("Open spectator chat first.")?;
            rooms::follow::post(tx, client.identity, address, p)
                .await
                .map_err(Error::Message)
        }
        "spectatorLog" => {
            let subscription = client
                .following
                .filter(|s| s["admin"] != true && s["match"] == p["match"])
                .ok_or("Open the live board first")?;
            matches::spectator::log(tx, client.identity, p, subscription)
                .await
                .map(|value| Update {
                    value,
                    ..Default::default()
                })
                .map_err(Error::Message)
        }
        "followLobby" if !p["watch"].is_boolean() => Err(INVALID.into()),
        "unfollow" | "followLobby" | "playSpeed" => Ok(Update::default()),
        "spectate" => matches::spectator::watch(tx, client.identity, p)
            .await
            .map_err(Error::Message),
        "closeViewing" => matches::spectator::close(tx, client.identity, p)
            .await
            .map_err(Error::Message),
        "spectatorChat" => {
            let subscription = client
                .following
                .filter(|s| s["admin"] != true && s["match"] == p["match"])
                .ok_or("Spectator chat is unavailable.")?;
            matches::spectator::chat(tx, client.identity, p, subscription)
                .await
                .map_err(Error::Message)
        }
        _ => Err("Unknown request".into()),
    }
}

async fn authorize_write(tx: &Transaction<'_>, who: &Identity) -> Result<()> {
    tx.query_one("SELECT pg_advisory_xact_lock_shared(hashtextextended(current_schema() || ':account:' || $1,0))",&[&who.owner]).await?;
    if !account::valid(tx, who).await? {
        return Err(Error::Expired);
    }
    Ok(())
}

async fn commit(tx: Transaction<'_>) -> Result<()> {
    #[cfg(feature = "native-metrics")]
    let started = super::metrics::observe::start();
    let result = tx.commit().await;
    #[cfg(feature = "native-metrics")]
    super::metrics::observe::commit(started, result.is_err());
    result.map_err(Error::from)
}

/// Bound both concurrent snapshots and active planners independently of
/// the PostgreSQL pool. Thinking may take much longer than the snapshot.
async fn prepare_opponent(
    state: &State,
    client: &Client<'_>,
    id: &str,
    revision: Option<i32>,
    mode: Mode,
) -> Result<Option<Choice>> {
    static PLANNERS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let _slot = PLANNERS.acquire().await.map_err(|_| Error::internal())?;
    if client.disconnected.load(Ordering::Acquire) {
        return Err(Error::Expired);
    }
    let offer = {
        let mut db = state
            .games
            .acquire()
            .await
            .map_err(|_| Error::Unavailable)?;
        let tx = db
            .build_transaction()
            .read_only(true)
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await?;
        if !account::valid(&tx, client.identity).await? {
            return Err(Error::Expired);
        }
        let offer = Offer::read(&tx, client.identity, id, revision, mode)
            .await
            .map_err(Error::Message)?;
        tx.commit().await?;
        offer
    };
    let Some(offer) = offer else { return Ok(None) };
    if client.disconnected.load(Ordering::Acquire) {
        return Err(Error::Expired);
    }
    // Keep the task-local metrics context while handing off the executor's
    // other work. Single-threaded test runtimes have no worker to hand off.
    let choice = match tokio::runtime::Handle::current().runtime_flavor() {
        tokio::runtime::RuntimeFlavor::MultiThread => tokio::task::block_in_place(|| offer.plan()),
        _ => offer.plan(),
    };
    Ok(Some(choice))
}

pub(super) async fn opponent(
    state: &State,
    client: Client<'_>,
    id: &str,
    revision: i32,
) -> Result<Option<Update>> {
    // A same-revision settings update may leave the bot to move. Replan
    // once on the new offer. A different revision has its own delivery.
    for _ in 0..2 {
        let Some(choice) =
            prepare_opponent(state, &client, id, Some(revision), Mode::Timer).await?
        else {
            return Ok(None);
        };
        let mut db = state
            .games
            .acquire()
            .await
            .map_err(|_| Error::Unavailable)?;
        let tx = db.transaction().await?;
        authorize_write(&tx, client.identity).await?;
        if client.disconnected.load(Ordering::Acquire) {
            return Err(Error::Expired);
        }
        let Some(update) = choice
            .apply(&tx, client.identity)
            .await
            .map_err(Error::Message)?
        else {
            tx.rollback().await?;
            continue;
        };
        if client.disconnected.load(Ordering::Acquire)
            || !account::valid(&tx, client.identity).await?
        {
            return Err(Error::Expired);
        }
        if let Some(cluster) = &state.cluster {
            cluster.publish(&tx, &update).await?;
        }
        commit(tx).await?;
        return Ok(Some(update));
    }
    Ok(None)
}

pub(super) async fn dispatch(
    state: &State,
    client: Client<'_>,
    id: &str,
    op: &str,
    p: &Value,
    data: &[u8],
) -> Result<Update> {
    let who = client.identity;
    let owner = &who.owner;
    if !rooms::handles(op)
        && !matches::handles(op)
        && !reports::handles(op)
        && !admin::reads_board(op)
        && !puzzles::handles(op)
        && !matches!(
            op,
            "followLobby"
                | "unfollow"
                | "playSpeed"
                | "spectate"
                | "closeViewing"
                | "spectatorChat"
                | "followSpectators"
                | "spectatorLog"
        )
    {
        return Err("Unknown request".into());
    }
    if who.user.is_none() && !allowed_guest(op) {
        return Err("Sign in to use this feature.".into());
    }
    if state.public && !state.requests.lock().unwrap().take(owner, cost(op, p)) {
        return Err("Too many requests. Please wait.".into());
    }
    if p.get("name")
        .is_some_and(|v| !v.as_str().is_some_and(|s| super::plain(s, 24, false)))
    {
        return Err(INVALID.into());
    }
    if admin::reads_board(op)
        || matches!(
            op,
            "watch"
                | "history"
                | "log"
                | "replay"
                | "linkedReplay"
                | "replayLink"
                | "chapterAttempt"
                | "puzzleSolution"
                | "openMatches"
                | "matchHistory"
                | "matchTotals"
                | "roomDefaults"
                | "joinPushStatus"
                | "adminDirectory"
                | "puzzles"
                | "communityPuzzles"
                | "communityPuzzle"
                | "puzzleComments"
                | "puzzleStats"
                | "puzzleAuthorPlay"
                | "puzzleDrafts"
                | "puzzleDraft"
                | "playerCard"
                | "previewPlayerCard"
                | "visitPlayerCard"
                | "spectate"
                | "followSpectators"
                | "spectatorLog"
                | "inspect"
                | "followLobby"
                | "unfollow"
                | "playSpeed"
        )
    {
        return read_snapshot(state, &client, op, p).await;
    }
    // Prepare before any write lock. A previous receipt below still wins
    // over every planning outcome, including stale boards and failed plans.
    let planned = if op == "opponentNext" {
        Some(match identifier(&p["match"]) {
            Some(board) => {
                let revision = p["revision"].as_i64().and_then(|n| i32::try_from(n).ok());
                prepare_opponent(state, &client, board, revision, Mode::Next).await
            }
            None => Err("Table unavailable".into()),
        })
    } else {
        None
    };
    let mut db = state
        .games
        .acquire()
        .await
        .map_err(|_| Error::Unavailable)?;
    let tx = db.transaction().await?;
    #[cfg(feature = "native-metrics")]
    super::metrics::observe::write_started();
    authorize_write(&tx, who).await?;
    if op == "adminCloseReport" {
        reports::require_admin(&tx, who).await?;
    }
    let hash = format!("{:x}", Sha256::digest(data));
    let draft = matches!(op, "savePuzzleDraft" | "publishPuzzle");
    if let Some(value) = receipts::previous(&tx, who, id, &hash).await? {
        let value = if op == "setJoinPush" {
            handle(&tx, &client, "joinPushStatus", p, false)
                .await?
                .value
        } else if op == "setReplayLink" {
            let current = handle(&tx, &client, "replayLink", p, false).await?.value;
            if matches::links::receipt(&current) != value {
                return Err(matches::links::CHANGED.into());
            }
            current
        } else if draft {
            puzzles::confirmed(&tx, who, &value)
                .await
                .map_err(Error::Message)?
        } else {
            value
        };
        if !account::valid(&tx, who).await? {
            return Err(Error::Expired);
        }
        tx.commit().await?;
        #[cfg(feature = "native-metrics")]
        super::metrics::observe::replayed();
        return Ok(Update {
            value,
            ..Default::default()
        });
    }
    let start = matches!(op, "solo" | "room" | "rematch");
    let recovering = p
        .get("connectionId")
        .is_some_and(|value| value != client.connection);
    if recovering
        && (!receipts::retry(&p["connectionId"], who, start)
            || !(start || matches!(op, "move" | "opponentNext" | "rewind" | "answer")))
    {
        return Err(receipts::MISSING.into());
    }
    #[cfg(feature = "native-metrics")]
    if recovering {
        super::metrics::observe::retry();
    }
    if !start && client.disconnected.load(Ordering::Acquire) {
        return Err(Error::Expired);
    }
    if state.public
        && matches!(
            op,
            "room"
                | "join"
                | "leave"
                | "deck"
                | "ready"
                | "switch"
                | "roomActive"
                | "roomChat"
                | "rematch"
                | "swapRematch"
                | "setPlayerPrivacy"
        )
        && !state.refreshes.lock().unwrap().take(owner, 1)
    {
        return Err("Too many table changes. Please wait.".into());
    }
    if start {
        receipts::claim(&tx, owner, id).await?;
    }
    let mut result = match planned {
        Some(plan) => Choice::step(plan?, &tx, who)
            .await
            .map_err(Error::Message)?,
        None => handle(&tx, &client, op, p, recovering).await?,
    };
    if recovering && !start {
        let board = identifier(&p["match"]).ok_or(receipts::MISSING)?;
        let rev = p["revision"].as_i64().ok_or(receipts::MISSING)?;
        if tx
            .query_opt(
                "SELECT 1 FROM native_matches WHERE id=$1 AND (data->>'revision')::bigint > $2",
                &[&board, &rev],
            )
            .await?
            .is_none()
        {
            return Err(receipts::MISSING.into());
        }
    }
    let guest = if who.user.is_none() {
        if result.new_deal && state.public {
            account::guest_start(&tx, client.network)
                .await
                .map_err(Error::Message)?;
        }
        Some(
            identifier(&result.value)
                .filter(|_| start)
                .or_else(|| identifier(&p["match"]))
                .ok_or(INVALID)?,
        )
    } else {
        None
    };
    if op != "roomActive" || result.refresh_lobby {
        // Never store a sharing key in the retry table. Resolve it again
        // under current permissions, and require the same version or grant.
        let saved;
        let value = if op == "setReplayLink" {
            saved = matches::links::receipt(&result.value);
            &saved
        } else if draft {
            saved =
                serde_json::json!({"id":result.value["id"],"revision":result.value["revision"]});
            &saved
        } else {
            &result.value
        };
        receipts::save(&tx, owner, id, &hash, value, guest).await?;
    }
    state.portraits.attach(&tx, &mut result).await?;
    if (!start && op != "move" && client.disconnected.load(Ordering::Acquire))
        || !account::valid(&tx, who).await?
    {
        return Err(Error::Expired);
    }
    // The mutation, receipt and routing hint either all commit or none do.
    // A replayed receipt returns earlier and cannot publish a second event.
    if let Some(cluster) = &state.cluster {
        cluster.publish(&tx, &result).await?;
    }
    commit(tx).await?;
    if op == "reportBug" {
        account::mail::reports::committed();
    }
    Ok(result)
}
