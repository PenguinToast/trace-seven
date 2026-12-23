//! PostgreSQL owns serialization across concurrent writers. A player must
//! match both the indexed owners list and a seat in the locked document.
mod lobby;
mod search;
use super::{ARCHIVE, INVALID, Match, Result, SIDES, UNAVAILABLE, now, playback};
use serde_json::{Value, json};
use tokio_postgres::{GenericClient, Transaction, types::Json};
const PAGE: usize = 30;

pub(super) fn database(_: tokio_postgres::Error) -> String {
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
        if !self.option("puzzle").is_string() || self.revision == 0 {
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
        let owners = SIDES.map(|s| self.owner(s));
        let rows = tx.query("SELECT owner FROM accounts WHERE owner=ANY($1) AND auto_share_replay IS DISTINCT FROM false", &[&&owners[..]])
            .await.map_err(database)?;
        let shares: Vec<_> = SIDES
            .into_iter()
            .filter(|&s| {
                self.seats[s.name()]["account"] == true
                    && rows.iter().any(|r| r.get::<_, &str>(0) == self.owner(s))
            })
            .collect();
        if let [side] = shares.as_slice() {
            self.settings
                .insert("grantedView".into(), side.name().into());
        }
        self.settings.insert("shares".into(), json!(shares));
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
        let Some(row) = tx.query_opt(&sql, &[&id, &owner]).await.map_err(database)? else {
            return Ok(None);
        };
        let Json(m): Json<Self> = row.try_get(0).map_err(database)?;
        if m.id != id {
            return Err(UNAVAILABLE.into());
        }
        m.seat(owner)?;
        m.check_recording()?;
        Ok(Some(m))
    }

    // A finished result remains visible in matchHistory after recording
    // access expires. Only report that distinction to an authorized seat.
    pub(super) fn check_recording(&self) -> Result<()> {
        let time = now();
        if !self.active(time) {
            return Err(UNAVAILABLE.into());
        }
        if self.winner.is_some() {
            playback::check_deadline(
                self.option("replayExpired") == true,
                self.option("replayExpiresAt").as_u64(),
                time,
            )?;
        }
        Ok(())
    }

    pub(super) async fn capacity(&self, tx: &Transaction<'_>) -> Result<Vec<&str>> {
        let mut owners: Vec<_> = SIDES
            .iter()
            .map(|&s| self.owner(s))
            .filter(|&s| s != "AI")
            .collect();
        owners.sort_unstable();
        if owners.is_empty()
            || owners.iter().any(|s| s.is_empty())
            || owners.first() == owners.get(1)
        {
            return Err(INVALID.into());
        }
        // Lock both quotas in a deterministic order on deal and reopening.
        for owner in &owners {
            tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':native-match-limit:' || $1,0))",&[owner]).await.map_err(database)?;
            let full=tx.query_opt("SELECT 1 FROM native_matches WHERE owners @> ARRAY[$1::text]
                AND data->>'winner' IS NULL AND (data->>'openExpiresAt')::bigint>$2 OFFSET 15 LIMIT 1",
                &[owner,&(now() as i64)]).await.map_err(database)?;
            if full.is_some() {
                return Err(
                    "A player has 16 open matches. Finish or concede one to free a slot.".into(),
                );
            }
        }
        Ok(owners)
    }

    pub(super) async fn insert(&self, tx: &Transaction<'_>) -> Result<()> {
        let owners = self.capacity(tx).await?;
        tx.execute(
            "INSERT INTO native_matches (id,data,owners,updated) VALUES($1,$2,$3,$4)",
            &[&self.id, &Json(self), &owners, &(self.activity() as i64)],
        )
        .await
        .map_err(database)?;
        Ok(())
    }

    pub(super) async fn persist(&self, tx: &Transaction<'_>) -> Result<()> {
        let n = tx
            .execute(
                "UPDATE native_matches SET data=$2,updated=$3 WHERE id=$1",
                &[&self.id, &Json(self), &(self.activity() as i64)],
            )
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
    pub opponent: String,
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
           ORDER BY (data->>'at')::bigint DESC,id",
            &[&owner, &(through as i64), &(time as i64)],
        )
        .await
        .map_err(database)?
    {
        let Json(m): Json<Match> = row.try_get(0).map_err(database)?;
        let side = m.seat(owner)?;
        let mut b = m.brief(side);
        if m.is_heist() && side==super::Side::Runner && m.option("replayExpired")!=true {
            let revision=if m.winner.is_some(){m.head}else{0};
            let (game,_)=m.position(db,revision).await?;
            m.add_heist(&mut b,&game);
        }
        if !m.active(time) {
            b["openExpired"] = true.into();
        }
        out.push(Entry {
            brief: b,
            opponent: m.owner(side.other()).into(),
        });
    }
    if completed {
        out.extend(super::legacy::games(db, owner, through).await?);
        out.sort_by(|a, b| {
            b.brief["at"]
                .as_u64()
                .cmp(&a.brief["at"].as_u64())
                .then_with(|| b.brief["id"].as_str().cmp(&a.brief["id"].as_str()))
        });
    }
    Ok(out)
}

pub(in crate::native) async fn lobby(
    db: &(impl GenericClient + Sync),
    owner: &str,
) -> Result<Vec<Value>> {
    let at = now();
    Ok(lobby::select(games(db, owner, at, true).await?, at))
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
        return Ok(games(tx, owner, now(), true)
            .await?
            .into_iter()
            .map(|e| e.brief)
            .find(|b| {
                b["room"].is_null()
                    && b["campaign"] == "second-shift"
                    && b["runId"] == run
                    && b["chapter"] == chapter
            })
            .unwrap_or(Value::Null));
    }
    if op == "openMatches" {
        return Ok(games(tx, owner, now(), false)
            .await?
            .into_iter()
            .map(|e| e.brief)
            .filter(|b| b["winner"].is_null() && b["openExpired"] != true)
            .collect());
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
    for entry in games(tx, owner, as_of, true).await? {
        let b = &entry.brief;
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
    let results: Vec<_> = results.into_iter().map(|e| e.brief).collect();
    Ok(json!({"counts":counts,"page":page,"asOf":as_of,"games":results}))
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn retained_result_cannot_reopen_an_expired_recording() {
    use crate::native::{Identity, matches::handle, testdb};
    testdb::isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        let mut who = Identity {
            owner: "seat".into(),
            user: Some("Player".into()),
            session: Some("session".into()),
        };
        // No frames. Expiration must win before any attempt to open a step.
        for id in ["deadline", "pruned"] {
            let mut data = json!({"id":id,"seed":"private","title":"Finished","at":1,
                "revision":3,"branch":0,"head":3,"score":{},"winner":"runner",
                "seats":{"runner":{"owner":"seat"},"corp":{"owner":"AI"}}});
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
        who.owner = "stale-index-entry".into();
        let result = handle(&tx, &who, "watch", &json!({"match":"deadline"})).await;
        assert_eq!(result.err().as_deref(), Some(UNAVAILABLE));
    })
    .await;
}
