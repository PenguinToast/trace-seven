//! Native positions are already compressed checkpoints and authenticated
//! copy/add deltas. They remain the sole replay source, including branches
//! pinned by reports. When rewind closes only mutable recovery data is retired.
//! The final expiry removes *all* frames and explicitly retains result fields.
use super::{Match, Result, SIDES, Value, json, now, store::database};
use crate::native::{State, cluster::Change, registry};
use std::{sync::Arc, time::Duration};
use tokio::task::JoinHandle;
use tokio_postgres::{Client, Transaction, types::Json};

#[cfg(test)]
mod tests;

pub(in crate::native) struct Worker(JoinHandle<()>);

impl Drop for Worker {
    fn drop(&mut self) {
        self.0.abort();
    }
}

// Daily expiry scan, plus a narrow look back through the activity index
// each minute for newly final results. A second replica may take over if
// a worker disconnects. Changes to one game never roll back another.
pub(in crate::native) fn start(state: Arc<State>) -> Worker {
    Worker(tokio::spawn(async move {
        let mut sweep_at = 0;
        let mut boundary = 0;
        loop {
            let at = now();
            let full = at >= sweep_at;
            let cutoff = at.saturating_sub(super::REOPEN);
            if run(&state, at, (!full).then_some((boundary, cutoff)))
                .await
                .is_ok()
            {
                boundary = cutoff.saturating_sub(60_000);
                if full {
                    sweep_at = at + super::DAY;
                }
            } else {
                eprintln!("Recording maintenance interrupted. Retrying later.");
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    }))
}

const RECENT: &str = "SELECT id, true FROM native_matches
    WHERE updated BETWEEN $1 AND $2 AND id>$3
      AND data ? 'winner' AND NOT (data ? 'playbackOnly') AND NOT (data ? 'replayExpired')
    ORDER BY id LIMIT 128";
const DAILY: &str = "SELECT id,
    coalesce((data->>'guestExpiresAt')::bigint<=$2,false) OR
    (NOT (data ? 'replayExpired') AND (
        coalesce((data->>'openExpiresAt')::bigint<=$2,false)
        OR coalesce((data->>'replayExpiresAt')::bigint<=$2,false)
        OR (NOT (data ? 'playbackOnly')
            AND coalesce((data->>'reopenExpiresAt')::bigint<=$2,false))))
    FROM native_matches WHERE id>$1 ORDER BY id LIMIT 128";
const CANDIDATE: &str = "SELECT data,owners,xmin::text FROM native_matches WHERE id=$1
    AND pg_try_advisory_xact_lock(hashtext(current_schema() || ':native-retention'), hashtext(id))";
const FORGET_GUEST: &str = "DELETE FROM receipts WHERE owner=$1
    AND result::json->>'guestMatch'=$2 AND result::json->>'native'='true'";

async fn run(state: &State, at: u64, window: Option<(u64, u64)>) -> Result<()> {
    let mut db = trace7_database::native::connect().await?;
    db.batch_execute(
        "SET application_name='trace7-retention'; SET lock_timeout='100ms';
         SET statement_timeout='15s'; SET idle_in_transaction_session_timeout='15s'",
    )
    .await
    .map_err(database)?;
    let mut cursor = String::new();
    loop {
        let rows = if let Some((from, to)) = window {
            db.query(RECENT, &[&(from as i64), &(to as i64), &cursor])
                .await
        } else {
            db.query(DAILY, &[&cursor, &(at as i64)]).await
        }
        .map_err(database)?;
        for row in &rows {
            if row.get::<_, bool>(1)
                && maintain(&mut db, Some(state), row.get(0), at)
                    .await
                    .is_err()
            {
                if db.is_closed() {
                    return Err(super::ARCHIVE.into());
                }
                eprintln!("Skipped one recording during maintenance.");
            }
        }
        if rows.len() < 128 {
            return Ok(());
        }
        cursor = rows[127].get(0);
        tokio::task::yield_now().await;
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Due {
    Finalize,
    Expire,
    DeleteGuest,
}

impl Match {
    pub(super) fn open_expired(&self, at: u64) -> bool {
        self.winner.is_none() && self.open_expires_at.is_some_and(|t| t <= at)
    }

    pub(super) fn replay_expired(&self, at: u64) -> bool {
        self.winner.is_some()
            && (self.option("replayExpired") == true
                || self
                    .option("replayExpiresAt")
                    .as_u64()
                    .is_some_and(|t| t <= at))
    }

    fn due(&self, at: u64) -> Option<Due> {
        if self.guest_expires_at.is_some_and(|t| t <= at) {
            return Some(Due::DeleteGuest);
        }
        if self.option("replayExpired") == true {
            return None;
        }
        if self.open_expired(at) || self.replay_expired(at) {
            return Some(Due::Expire);
        }
        (self.winner.is_some()
            && self.option("playbackOnly") != true
            && self.reopen_expires_at.is_some_and(|t| t <= at))
        .then_some(Due::Finalize)
    }

    // Expired votes stop blocking rematches and shares before the sweep.
    pub(super) fn close_vote(&mut self, at: u64) {
        if self.winner.is_some() && self.reopen_expires_at.is_some_and(|t| t <= at) {
            self.rewind = None;
            self.settings.remove("rewindPrivate");
        }
    }

    pub(super) fn scorecard(&self) -> Option<&Value> {
        let card = self.option("scorecard");
        (self.winner.is_some() && card["branch"] == self.branch && card["totals"].is_object())
            .then_some(&card["totals"])
    }

    // The authenticated journal contains the same anonymous counts for
    // both seats. Save one copy, bound to this now irreversible branch.
    async fn result_totals(&mut self, tx: &Transaction<'_>) {
        if self.winner.is_some()
            && self.scorecard().is_none()
            && let Ok(totals) = self.match_totals(tx).await
        {
            self.settings.insert(
                "scorecard".into(),
                json!({"branch":self.branch,"totals":totals}),
            );
        }
    }

    fn finalize(&mut self, at: u64) -> Result<()> {
        self.close_vote(at);
        self.compact_plan()?;
        self.pending_timing = None;
        self.reopen_expires_at = Some(0);
        self.settings.remove("freeRewind");
        self.settings.insert("playbackOnly".into(), true.into());
        Ok(())
    }

    fn history_only(&mut self) {
        if self.option("listed") == true {
            self.settings.insert("publicSeats".into(), true.into());
        }
        let totals = self.scorecard().is_some();
        self.settings.retain(|k, _| {
            matches!(
                k.as_str(),
                "room"
                    | "level"
                    | "runId"
                    | "chapter"
                    | "campaign"
                    | "storyFlags"
                    | "mission"
                    | "fullGame"
                    | "lesson"
                    | "olderLessonDeal"
                    | "version"
                    | "publicSeats"
                    | "puzzle"
                    | "solved"
                    | "puzzleSolvedAt"
                    | "puzzleRewinds"
                    | "puzzleRestarts"
                    | "replayExpiresAt"
                    | "heistResult"
                    | "heistAbandoned"
            ) || (k == "scorecard" && totals)
        });
        self.settings.insert("replayExpired".into(), true.into());
        self.seed.clear();
        self.rewind = None;
        self.pending_timing = None;
        self.reopen_expires_at = self.winner.map(|_| 0);
        self.head = -1;
        if self.winner.is_none() {
            self.last_active_at = None;
        }
        let mut seats = json!({});
        for side in SIDES {
            let s = &self.seats[side.name()];
            let mut player = json!({"owner":s["owner"],"name":s["name"],"account":s["account"],"ready":false,
                  "deck":{"identity":s["deck"]["identity"],"format":s["deck"]["format"]}});
            for key in ["cardBack", "cardAnimations"] {
                if let Some(v) = s.get(key) {
                    player[key] = v.clone();
                }
            }
            seats[side.name()] = player;
        }
        self.seats = seats;
    }

    fn guest(&self, owners: &[String]) -> Result<Option<&str>> {
        if self.guest_expires_at.is_none() {
            return Ok(None);
        }
        let [owner] = owners else {
            return Err(super::ARCHIVE.into());
        };
        let side = self.seat(owner)?;
        if !self.option("room").is_null()
            || self.owner(side.other()) != "AI"
            || self.seats[side.name()]["account"] != false
        {
            return Err(super::ARCHIVE.into());
        }
        Ok(Some(self.owner(side)))
    }
}

async fn maintain(db: &mut Client, state: Option<&State>, id: &str, at: u64) -> Result<()> {
    let tx = db.transaction().await.map_err(database)?;
    let Some(row) = tx.query_opt(CANDIDATE, &[&id]).await.map_err(database)? else {
        return Ok(());
    };
    let Json(mut m): Json<Match> = row.try_get(0).map_err(database)?;
    if m.id != id {
        return Err(super::ARCHIVE.into());
    }
    let Some(due) = m.due(at) else {
        return Ok(());
    };
    let owners = row.try_get::<_, Vec<String>>(1).map_err(database)?;
    let xmin: &str = row.get(2);
    if due != Due::DeleteGuest {
        m.result_totals(&tx).await;
        if due == Due::Expire && m.is_heist() {
            m.retain_heist(&tx).await?;
        }
    }
    // Computing totals never locks a live match. A move, claim, rewind,
    // report or room reuse can win this race without a stale overwrite.
    let locked = tx
        .query_opt(
            "SELECT 1 FROM native_matches WHERE id=$1 AND xmin::text=$2 FOR UPDATE SKIP LOCKED",
            &[&id, &xmin],
        )
        .await
        .map_err(database)?;
    if locked.is_none() {
        return Ok(());
    }
    let mut removed = false;
    match due {
        Due::Finalize => m.finalize(at)?,
        Due::DeleteGuest | Due::Expire => {
            if let Some(owner) = m.guest(&owners)? {
                tx.execute(FORGET_GUEST, &[&owner, &id])
                    .await
                    .map_err(database)?;
            }
            if let Some(room) = m.option("room").as_str() {
                removed = tx
                    .execute(
                        "DELETE FROM native_rooms WHERE id=$1 AND data->>'match'=$2",
                        &[&room, &id],
                    )
                    .await
                    .map_err(database)?
                    == 1;
            }
            if due == Due::DeleteGuest {
                // native_steps cascades. Aggregate puzzle counts remain.
                tx.execute("DELETE FROM native_matches WHERE id=$1", &[&id])
                    .await
                    .map_err(database)?;
                return tx.commit().await.map_err(database);
            }
            tx.execute("DELETE FROM native_steps WHERE id=$1", &[&id])
                .await
                .map_err(database)?;
            m.history_only();
        }
    }
    tx.execute(
        "UPDATE native_matches SET data=$2 WHERE id=$1",
        &[&id, &Json(&m)],
    )
    .await
    .map_err(database)?;
    if removed && let Some(cluster) = state.and_then(|s| s.cluster.as_ref()) {
        cluster.expire(&tx, id).await.map_err(database)?;
    }
    tx.commit().await.map_err(database)?;
    if removed && let Some(state) = state {
        registry::remote(state, Change::expired(id));
    }
    Ok(())
}
