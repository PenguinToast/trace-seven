//! PostgreSQL owns serialization across concurrent writers. A player must
//! match both the indexed owners list and a seat in the locked document.
mod lobby;
mod search;
use super::{ARCHIVE, INVALID, Match, Result, SIDES, UNAVAILABLE, now, playback};
use crate::native::spans::Span;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_postgres::{GenericClient, Transaction, types::Json};
pub(super) const PAGE: usize = 30;

#[track_caller]
pub(super) fn database(error: tokio_postgres::Error) -> String {
    crate::native::spans::database_failure(&error);
    "Could not access this game. Please try again.".into()
}

#[derive(Default, PartialEq)]
pub(super) struct PuzzleProgress {
    solved: bool,
    rewinds: i64,
    restarts: i64,
}

impl Match {
    pub(super) fn puzzle_progress(&self) -> Option<PuzzleProgress> {
        // A transfer rotates action credentials without playing a move.
        // A real rewind to the opening is still play on a new branch.
        if !self.option("puzzle").is_string() || (self.head == 0 && self.branch == 0) {
            return None;
        }
        Some(PuzzleProgress {
            solved: self.option("solved") == true,
            rewinds: self.option("puzzleRewinds").as_i64().unwrap_or(0),
            restarts: self.option("puzzleRestarts").as_i64().unwrap_or(0),
        })
    }

    // Match the existing puzzle_stats digest and count each solver only once
    // across recordings. Save only counter changes in this move's transaction,
    // so a retried command cannot double count a restart or rewind.
    pub(super) async fn save_puzzle_progress(
        &self,
        tx: &Transaction<'_>,
        before: Option<PuzzleProgress>,
    ) -> Result<()> {
        let Some(next) = self.puzzle_progress() else {
            return Ok(());
        };
        if before.as_ref() == Some(&next) {
            return Ok(());
        }
        let old = before.unwrap_or_default();
        let puzzle = self.option("puzzle").as_str().ok_or(ARCHIVE)?;
        let owner = SIDES
            .into_iter()
            .map(|side| self.owner(side))
            .find(|owner| *owner != "AI")
            .ok_or(ARCHIVE)?;
        tx.execute(
            "INSERT INTO puzzle_stats (puzzle,player,solved,rewinds,restarts)
             VALUES ($1, sha256(convert_to($1 || ':' || $2, 'UTF8')), $3, $4, $5)
             ON CONFLICT (puzzle,player) DO UPDATE SET
                 solved = puzzle_stats.solved OR excluded.solved,
                 rewinds = puzzle_stats.rewinds + excluded.rewinds,
                 restarts = puzzle_stats.restarts + excluded.restarts",
            &[
                &puzzle,
                &owner,
                &next.solved,
                &(next.rewinds - old.rewinds),
                &(next.restarts - old.restarts),
            ],
        )
        .await
        .map_err(database)?;
        Ok(())
    }

    // Freeze replay permissions in the same transaction as the final move.
    // Later profile changes cannot reveal a finished game, and a guest with
    // an old account id cannot opt in on someone else's behalf.
    pub(super) async fn snapshot_sharing(&mut self, tx: &Transaction<'_>) -> Result<()> {
        // A verified owner can resume an early table whose seat did not
        // record account status. That verification never grants permission
        // to publish the player's private view, even after a rewind.
        let explicit = self
            .settings
            .get("legacyExplicitReplay")
            .map(super::Votes::deserialize)
            .transpose()
            .map_err(|_| ARCHIVE)?
            .unwrap_or_default();
        let owners = SIDES.map(|s| self.owner(s));
        let rows = tx.query("SELECT owner FROM accounts WHERE owner=ANY($1) AND auto_share_replay IS DISTINCT FROM false", &[&&owners[..]])
            .await.map_err(database)?;
        let shares: Vec<_> = SIDES
            .into_iter()
            .filter(|&s| {
                self.seats[s].account
                    && !explicit.has(s)
                    && rows.iter().any(|r| r.get::<_, &str>(0) == self.owner(s))
            })
            .collect();
        self.granted_view = match shares.as_slice() {
            [side] => Some(*side),
            _ => None,
        };
        self.shares = super::Votes::try_from(
            shares
                .into_iter()
                .map(super::lifecycle::room_side)
                .collect::<Vec<_>>(),
        )?;
        Ok(())
    }

    pub(super) async fn load(
        tx: &Transaction<'_>,
        id: &str,
        owner: &str,
        write: bool,
    ) -> Result<Self> {
        Self::find(tx, id, owner, write)
            .await?
            .ok_or_else(|| UNAVAILABLE.into())
    }
    pub(super) async fn find(
        tx: &Transaction<'_>,
        id: &str,
        owner: &str,
        write: bool,
    ) -> Result<Option<Self>> {
        let select = "SELECT data FROM native_matches WHERE id=$1 AND owners @> ARRAY[$2::text]";
        let sql = if write {
            format!("{select} FOR UPDATE")
        } else {
            select.to_owned()
        };
        let operation = if write { Span::LOCK } else { Span::GET };
        let Some(row) = operation
            .run(tx.query_opt(&sql, &[&id, &owner]))
            .await
            .map_err(database)?
        else {
            return Ok(None);
        };
        Self::owned(&row, id, owner).map(Some)
    }

    pub(super) fn owned(row: &tokio_postgres::Row, id: &str, owner: &str) -> Result<Self> {
        let Json(mut m): Json<Self> = row.try_get(0).map_err(database)?;
        m.close_vote(now());
        if m.id != id {
            return Err(UNAVAILABLE.into());
        }
        m.seat(owner)?;
        #[cfg(feature = "native-metrics")]
        m.trace_position();
        m.check_recording()?;
        m.resume_solo_level(now());
        Ok(m)
    }

    /// The retained result may outlive the signed game. Its two outcome
    /// fields must still describe the same result for stats and rematches.
    pub(in crate::native) fn check_result(&self) -> Result<()> {
        if (self.winner == Some(super::GameResult::Draw))
            != (self.win_condition.as_deref() == Some("simultaneousPoints"))
        {
            return Err(ARCHIVE.into());
        }
        Ok(())
    }

    // A finished result remains visible in matchHistory after recording
    // access expires. Only report that distinction to an authorized seat.
    pub(in crate::native) fn check_recording(&self) -> Result<()> {
        self.check_result()?;
        let time = now();
        if self.open_expired(time) && self.guest_expires_at.is_none_or(|end| end > time) {
            return Err("This unfinished match expired. Start a new match to play again.".into());
        }
        if !self.active(time) {
            return Err(UNAVAILABLE.into());
        }
        if self.winner.is_some() {
            playback::check_deadline(self.replay_expired, self.replay_expires_at, time)?;
        }
        Ok(())
    }

    pub(super) async fn insert(&self, tx: &Transaction<'_>) -> Result<()> {
        let owners = self.owners()?;
        Span::SAVE
            .run(tx.execute(
                "INSERT INTO native_matches (id,data,owners,updated) VALUES($1,$2,$3,$4)",
                &[&self.id, &Json(self), &owners, &(self.activity() as i64)],
            ))
            .await
            .map_err(database)?;
        Ok(())
    }

    pub(super) async fn persist(&self, tx: &Transaction<'_>) -> Result<()> {
        let n = Span::SAVE
            .run(tx.execute(
                "UPDATE native_matches SET data=$2,updated=$3 WHERE id=$1",
                &[&self.id, &Json(self), &(self.activity() as i64)],
            ))
            .await
            .map_err(database)?;
        if n != 1 {
            return Err(ARCHIVE.into());
        }
        Ok(())
    }
}

/// Never serialize this row. The opponent id is a lookup key only.
pub(super) struct Entry {
    pub brief: Value,
    opponent: String,
    pending_raid: Option<Box<Match>>,
}

impl Entry {
    pub(super) fn projected(brief: Value, opponent: String) -> Self {
        Self {
            brief,
            opponent,
            pending_raid: None,
        }
    }

    fn is_heist(&self) -> bool {
        self.pending_raid.is_some() || self.brief["heist"].is_object()
    }

    // A job's public details require its signed result or a restored position.
    // Page boundaries and lobby milestones only need to know it is a job.
    async fn project(&mut self, db: &(impl GenericClient + Sync)) -> Result<()> {
        if let Some(m) = self.pending_raid.take() {
            let route = m.attempt(db).await?;
            m.project_heist(&mut self.brief, &route);
        }
        Ok(())
    }
}

async fn briefs(
    db: &(impl GenericClient + Sync),
    entries: impl IntoIterator<Item = Entry>,
) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for mut entry in entries {
        entry.project(db).await?;
        out.push(entry.brief);
    }
    Ok(out)
}

async fn games(
    db: &(impl GenericClient + Sync),
    owner: &str,
    through: u64,
    completed: bool,
) -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    let time = now();
    for row in db
        .query(
            "SELECT data - 'puzzleDefinition' - 'puzzlePlan' FROM native_matches WHERE owners @> ARRAY[$1::text]
           AND (data->>'room' IS NULL OR EXISTS (SELECT 1 FROM accounts WHERE owner=$1))
           AND (data->>'at')::bigint<=$2 AND COALESCE((data->>'guestExpiresAt')::bigint > $3, true)
           ORDER BY (data->>'at')::bigint DESC,id COLLATE \"C\" DESC",
            &[&owner, &(through as i64), &(time as i64)],
        )
        .await
        .map_err(database)?
    {
        let Json(mut m): Json<Match> = row.try_get(0).map_err(database)?;
        let side = m.seat(owner)?;
        m.check_result()?;
        m.resume_solo_level(time);
        let mut b = m.brief(side);
        if !m.active(time) {
            b["openExpired"] = true.into();
        }
        out.push(Entry {
            brief: b,
            opponent: m.owner(side.other()).into(),
            pending_raid: (m.is_heist() && side == super::Side::Runner).then(|| Box::new(m)),
        });
    }
    for mut entry in super::legacy::games(db, owner, through, completed).await? {
        if entry.brief["heist"].is_object() && entry.brief["openExpired"] == true {
            entry.brief["heistAbandoned"] = true.into();
        }
        out.push(entry);
    }
    if out
        .iter()
        .any(|g| g.brief["level"] == crate::native::neural::LEVEL)
        && !crate::native::reports::is_admin(db, owner)
            .await
            .map_err(database)?
    {
        out.retain(|g| g.brief["level"] != crate::native::neural::LEVEL);
    }
    out.sort_by(|a, b| {
        b.brief["at"]
            .as_u64()
            .cmp(&a.brief["at"].as_u64())
            .then_with(|| b.brief["id"].as_str().cmp(&a.brief["id"].as_str()))
    });
    Ok(out)
}

pub(in crate::native) async fn lobby(
    db: &(impl GenericClient + Sync),
    owner: &str,
) -> Result<Vec<Value>> {
    let at = now();
    let selected = lobby::select(games(db, owner, at, true).await?, at);
    briefs(db, selected).await
}

pub(super) async fn listing(
    tx: &Transaction<'_>,
    owner: &str,
    op: &str,
    p: &Value,
) -> Result<Value> {
    if op == "chapterAttempt" {
        let run = crate::native::commands::identifier(&p["runId"]).ok_or(INVALID)?;
        let chapter = p["chapter"].as_u64().ok_or(INVALID)?;
        crate::native::rooms::campaign::chapter(chapter, &Value::Null).ok_or(INVALID)?;
        let attempt = games(tx, owner, now(), true).await?.into_iter().find(|e| {
            let b = &e.brief;
            b["room"].is_null()
                && b["openExpired"] != true
                && b["campaign"] == "second-shift"
                && b["runId"] == run
                && b["chapter"] == chapter
        });
        let Some(mut entry) = attempt else {
            return Ok(Value::Null);
        };
        entry.project(tx).await?;
        return Ok(entry.brief);
    }
    if op == "openMatches" {
        let open = games(tx, owner, now(), false)
            .await?
            .into_iter()
            .filter(|e| e.brief["winner"].is_null() && e.brief["openExpired"] != true);
        return Ok(Value::Array(briefs(tx, open).await?));
    }
    let query = search::normalize(
        p["query"]
            .as_str()
            .filter(|s| s.encode_utf16().count() <= 120)
            .ok_or(INVALID)?,
    );
    let status = p["status"].as_u64().filter(|&n| n <= 3).ok_or(INVALID)? as usize;
    let page = p["page"].as_u64().ok_or(INVALID)? as usize;
    let as_of = match p.get("asOf") {
        Some(v) => v
            .as_u64()
            .filter(|&n| n <= 9_007_199_254_740_991)
            .ok_or(INVALID)?,
        None => now(),
    };
    let as_of = as_of.min(now());
    let mut counts = [0usize; 4];
    let mut hits = Vec::new();
    for mut entry in games(tx, owner, as_of, true).await? {
        // Text search includes the visible job name and abandonment status.
        // Exact result counts need those labels even outside the requested page.
        if !query.is_empty() {
            entry.project(tx).await?;
        }
        let b = &entry.brief;
        // Current puzzle attempts belong to their puzzle, not the archive.
        // Expired attempts remain accessible under the expired filter.
        if b["puzzle"].is_string() && b["openExpired"] != true {
            continue;
        }
        if !search::matches(b, &query) {
            continue;
        }
        let group = if b["openExpired"] == true {
            3
        } else if b["winner"].is_null() {
            1
        } else {
            2
        };
        counts[0] += 1;
        counts[group] += 1;
        if status == 0 || status == group {
            hits.push(entry);
        }
    }
    let page = page.min(hits.len().saturating_sub(1) / PAGE);
    let mut results = hits
        .into_iter()
        .skip(page * PAGE)
        .take(PAGE)
        .collect::<Vec<_>>();
    let seats = results
        .iter_mut()
        .filter(|e| e.brief["opponent"]["account"] == true)
        .map(|e| (e.opponent.as_str(), &mut e.brief["opponent"]))
        .collect();
    crate::native::rooms::resolve_links(tx, seats).await?;
    let results = briefs(tx, results).await?;
    Ok(json!({"counts":counts,"page":page,"asOf":as_of,"games":results}))
}

#[cfg(test)]
#[test]
fn puzzle_progress_counts_the_first_play_even_after_a_credential_rotation() {
    let mut m: Match = serde_json::from_value(json!({
        "id":"old","seed":"game","title":"Puzzle","puzzle":"sample",
        "at":1,"revision":0,"branch":0,"head":0,"score":{},
        "seats":super::test_seats(),
    }))
    .unwrap();
    assert!(m.puzzle_progress().is_none());
    m.bump().unwrap();
    assert!(m.puzzle_progress().is_none());
    m.head = 2;
    m.revision = 2;
    assert!(m.puzzle_progress().is_some());
    m.head = 0;
    m.branch = 1;
    assert!(m.puzzle_progress().is_some());
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn retained_result_cannot_reopen_an_expired_recording() {
    use crate::native::{Identity, matches::handle, testdb};
    testdb::isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        let who = Identity::fixture("seat".into(), Some("Player".into()), Some("session".into()));
        // No frames. Expiration must win before any attempt to open a step.
        for id in ["deadline", "pruned"] {
            let mut data = json!({"id":id,"seed":"private","title":"Finished","at":1,
                "revision":3,"branch":0,"head":3,"score":{},"winner":"runner",
                "seats":{"runner":{"owner":"seat","account":true,"name":"Player"},"corp":{"owner":"AI","name":"AI","account":false}}});
            if id == "deadline" {
                data["replayExpiresAt"] = json!(1);
            } else {
                data["replayExpired"] = json!(true);
            }
            tx.execute(
                "INSERT INTO native_matches(id,data,owners,updated)
                 VALUES ($1,$2,ARRAY['seat','stale-index-entry'],1)",
                &[&id, &data],
            )
            .await
            .unwrap();
            let request = json!({"match":id,"perspective":"runner"});
            for op in ["watch", "history", "replay", "log", "puzzleSolution"] {
                let result = handle(&tx, &who, op, &request).await;
                assert_eq!(
                    result.err().as_deref(),
                    Some("The recording expired. The result is still in Match history.")
                );
            }
        }
        let query = json!({"query":"","status":2,"page":0});
        let results = listing(&tx, &who.owner, "matchHistory", &query)
            .await
            .unwrap();
        assert_eq!(results["counts"][2], 2);
        assert!(!results.to_string().contains("private"));
        assert!(
            results["games"]
                .as_array()
                .unwrap()
                .iter()
                .all(|g| g["winner"] == "runner" && playback::available(g).is_err())
        );
        let who = Identity::fixture("stale-index-entry".into(), who.user.clone(), who.session.clone());
        let result = handle(&tx, &who, "watch", &json!({"match":"deadline"})).await;
        assert_eq!(result.err().as_deref(), Some(UNAVAILABLE));
    })
    .await;
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn resuming_an_early_room_does_not_grant_replay_consent() {
    use super::Side;
    crate::native::testdb::isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        tx.batch_execute("INSERT INTO accounts(owner,username,recovery,profile,auto_share_replay)
                          VALUES ('first','First','stub','{}',true), ('second','Second','stub','{}',true)")
            .await.unwrap();
        let mut m: Match = serde_json::from_value(json!({
            "id":"early","room":"old","title":"Early","seed":"secret","at":1,
            "revision":3,"branch":0,"head":3,"score":{},"winner":"runner",
            "seats":{"corp":{"owner":"first","account":true,"name":"First"},
                     "runner":{"owner":"second","account":true,"name":"Second"}},
            "legacyExplicitReplay":["corp"]
        })).unwrap();
        assert_eq!(m.player("first",true).unwrap(), Side::Corp);
        m.snapshot_sharing(&tx).await.unwrap();
        assert!(!m.shares.has(Side::Corp));
        assert_eq!(m.granted(Side::Corp), Some(Side::Runner));
        let mut m: Match = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
        m.branch += 1;
        m.snapshot_sharing(&tx).await.unwrap();
        assert_eq!(m.granted(Side::Corp), Some(Side::Runner));
        assert!(m.brief(Side::Runner).get("legacyExplicitReplay").is_none());
        m.settings.insert("legacyExplicitReplay".into(),json!(["runner","runner"]));
        assert!(m.snapshot_sharing(&tx).await.is_err());
        m.settings.remove("legacyExplicitReplay");
        m.snapshot_sharing(&tx).await.unwrap();
        assert!(m.shares.both());
        tx.rollback().await.unwrap();
    }).await;
}

#[cfg(test)]
mod pages;
