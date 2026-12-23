//! Native positions are already compressed checkpoints and authenticated
//! copy/add deltas. They remain the sole replay source, including branches
//! pinned by reports. When rewind closes only mutable recovery data is retired.
//! The final expiry removes *all* frames and explicitly retains result fields.
use super::{Match, Result, Value, json, now, store::database};
use crate::native::{State, cluster::Change, registry};
use std::{sync::Arc, time::Duration};
use tokio::task::JoinHandle;
use tokio_postgres::{Client, Transaction, types::Json};

#[cfg(test)]
mod tests;

/// A cold read can finish after a rewind. Never let it overwrite a newer
/// result, change the revision or extend any retention deadlines.
pub(in crate::native) async fn backfill_totals(
    db: &Client,
    id: &str,
    branch: i32,
    totals: &Value,
) -> Result<()> {
    let card = json!({"branch":branch,"totals":totals});
    db.execute(
        "UPDATE native_matches SET data=jsonb_set(data,'{scorecard}',$3)
                WHERE id=$1 AND data->>'branch'=($2::int)::text
                  AND data->>'winner' IS NOT NULL
                  AND data#>>'{scorecard,branch}' IS DISTINCT FROM ($2::int)::text",
        &[&id, &branch, &card],
    )
    .await
    .map_err(database)?;
    Ok(())
}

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
            let result = {
                #[cfg(feature = "native-metrics")]
                let mut work = crate::native::metrics::Job::start(
                    state.telemetry.as_ref(),
                    crate::native::metrics::Work::Maintenance,
                );
                let result = run(&state, at, (!full).then_some((boundary, cutoff))).await;
                #[cfg(feature = "native-metrics")]
                if result.is_err() {
                    work.fail();
                }
                result
            };
            if result.is_ok() {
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
        CASE WHEN data->>'winner' IS NULL
            THEN coalesce((data->>'openExpiresAt')::bigint,0)<=$2
            ELSE coalesce((data->>'replayExpiresAt')::bigint,0)<=$2 END
        OR (data ? 'winner' AND NOT (data ? 'playbackOnly')
            AND (data->>'lastActiveAt' IS NULL OR coalesce((data->>'reopenExpiresAt')::bigint,0)<=$2))))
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
    crate::native::rooms::activity::sweep(&mut db, state, at as i64).await?;
    while crate::native::receipts::sweep_transient(&mut db)
        .await
        .map_err(database)?
    {
        tokio::task::yield_now().await;
    }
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
            #[cfg(feature = "native-metrics")]
            if let Some(metrics) = &state.telemetry {
                metrics.sample_storage(&db).await;
            }
            return Ok(());
        }
        cursor = rows[127].get(0);
        tokio::task::yield_now().await;
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Due {
    Initialize,
    Finalize,
    Expire,
    DeleteGuest,
}

impl Match {
    // An undated finish cannot grant a fresh rewind window. An explicit
    // earlier cutoff (including a finalized recording) is always binding.
    pub(super) fn reopen_deadline(&self) -> Option<u64> {
        self.winner.map(|_| {
            let end = self
                .last_active_at
                .map_or(0, |t| t.saturating_add(super::REOPEN));
            self.reopen_expires_at.map_or(end, |t| t.min(end))
        })
    }

    pub(super) fn open_deadline(&self, at: u64) -> u64 {
        let short = self.option("room").is_null()
            && !self.is_heist()
            && ["puzzle", "lesson", "chapter", "campaign", "runId"]
                .iter()
                .any(|key| !self.option(key).is_null());
        at + if short { 7 } else { 30 } * super::DAY
    }

    pub(super) fn open_expired(&self, at: u64) -> bool {
        self.winner.is_none() && self.open_expires_at.is_some_and(|t| t <= at)
    }

    pub(super) fn recording_retired(&self, at: u64) -> bool {
        self.replay_expired || self.replay_expires_at.is_some_and(|t| t <= at)
    }

    pub(super) fn replay_expired(&self, at: u64) -> bool {
        self.winner.is_some() && self.recording_retired(at)
    }

    fn due(&self, at: u64) -> Option<Due> {
        if self.guest_expires_at.is_some_and(|t| t <= at) {
            return Some(Due::DeleteGuest);
        }
        if self.replay_expired {
            return None;
        }
        if (self.winner.is_none() && self.open_expires_at.is_none())
            || (self.winner.is_some() && self.replay_expires_at.is_none())
        {
            return Some(Due::Initialize);
        }
        if self.open_expired(at) || self.replay_expired(at) {
            return Some(Due::Expire);
        }
        (self.winner.is_some()
            && self.option("playbackOnly") != true
            && self.reopen_deadline().is_some_and(|t| t <= at))
        .then_some(Due::Finalize)
    }

    // Expired votes stop blocking rematches and shares before the sweep.
    pub(in crate::native) fn close_vote(&mut self, at: u64) {
        if self.winner.is_some() && self.reopen_deadline().is_some_and(|t| t <= at) {
            self.rewind = None;
        }
    }

    pub(super) fn scorecard(&self) -> Option<&Value> {
        let card = self.option("scorecard");
        (self.winner.is_some() && card["branch"] == self.branch && card["totals"].is_object())
            .then_some(&card["totals"])
    }

    pub(super) fn record_totals(&mut self, totals: Value) {
        self.settings.insert(
            "scorecard".into(),
            json!({"branch":self.branch,"totals":totals}),
        );
    }

    // The authenticated journal contains the same anonymous counts for
    // both seats. Fill any missing scorecard before removing the recording.
    async fn result_totals(&mut self, tx: &Transaction<'_>) {
        if self.winner.is_some()
            && self.scorecard().is_none()
            && let Ok(totals) = self.match_totals(tx).await
        {
            self.record_totals(totals);
        }
    }

    fn finalize(&mut self, at: u64) -> Result<()> {
        self.close_vote(at);
        self.compact_plan();
        self.reward_progress.finalize();
        self.pending_timing = None;
        self.reopen_expires_at = Some(0);
        self.free_rewind = None;
        self.settings.insert("playbackOnly".into(), true.into());
        Ok(())
    }

    fn history_only(&mut self) {
        self.puzzle_plan = None;
        self.next_action = None;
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
                    | "heistResult"
                    | "heistAbandoned"
            ) || (k == "scorecard" && totals)
        });
        self.replay_expired = true;
        self.replay_revealed = false;
        self.granted_view = None;
        self.shares = Default::default();
        self.votes = Default::default();
        self.swap_sides = None;
        self.last_rewind = None;
        self.free_rewind = None;
        self.seed.clear();
        self.reward_progress = Default::default();
        self.rewind = None;
        self.pending_timing = None;
        self.reopen_expires_at = self.winner.map(|_| 0);
        self.head = -1;
        if self.winner.is_none() {
            self.last_active_at = None;
        }
        self.seats.history_only();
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
            || self.seats[side].account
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
    if due == Due::Finalize {
        // Authenticate the complete branch before retiring its recovery data.
        // A cached scorecard cannot establish the integrity of today's bytes.
        let totals = m.match_totals(&tx).await?;
        m.record_totals(totals);
    } else if due == Due::Expire {
        m.result_totals(&tx).await;
        if m.is_heist() {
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
        // An earlier record may lack a reliable last move. Give it one
        // full window from discovery, without revising its activity date.
        Due::Initialize if m.winner.is_none() => m.open_expires_at = Some(m.open_deadline(at)),
        Due::Initialize => m.replay_expires_at = Some(at + 90 * super::DAY),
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
        registry::remote(state, Change::expired(id)).await;
    }
    Ok(())
}

#[cfg(test)]
pub(in crate::native) async fn maintain_at(db: &mut Client, id: &str, at: u64) -> Result<()> {
    maintain(db, None, id, at).await
}
