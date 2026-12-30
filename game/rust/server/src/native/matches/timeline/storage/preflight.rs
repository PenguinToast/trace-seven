//! Read-only release preflight. Stream each selected branch in one read-only
//! snapshot. Never log saved values, requests, game IDs or database errors.
use super::{ARCHIVE, BranchError, Match, Mode, Side, Transaction};
use crate::native::{install_key, releases};
use serde::Serialize;
use std::{env, io};
use tokio_postgres::{Client, Error, IsolationLevel, types::Json};

#[derive(Default, Debug, PartialEq, Eq, Serialize)]
pub(in crate::native::matches) struct Counts {
    pub(in crate::native::matches) unchanged: u64,
    pub(in crate::native::matches) refreshed: u64,
    pub(in crate::native::matches) blocked: u64,
}

enum Readiness {
    Closed,
    Unchanged,
    Refreshed,
}

impl Match {
    fn playable(&self, rev: i32) -> bool {
        if rev == self.head {
            return self.winner.is_none();
        }
        (0..self.head).contains(&rev)
            && (!self.is_heist()
                || self
                    .free_rewind
                    .as_ref()
                    .is_some_and(|w| w.allows(Side::Runner, rev)))
    }

    fn closed(&self) -> bool {
        let now = crate::native::now();
        !self.active(now) || self.replay_expired(now) || self.check_rewind().is_err()
    }

    // Authenticate the entire line, including unplayable ancestors that are
    // still inputs to a child delta. Only bind playable decisions to today's
    // rules. An immutable result requires a valid head but no move menu.
    async fn check_line(&self, tx: &Transaction<'_>, build: u64) -> Result<Readiness, BranchError> {
        let path = self.branch_at(tx, self.head).await?;
        let mut result = Readiness::Unchanged;
        self.visit_branch(tx, &path, |_, frame, _| {
            let rev = frame.step() as i32;
            if self.playable(rev) {
                let (game, facts) = self.decode(&frame, Mode::Resume).map_err(|_| ARCHIVE)?;
                if game.trusted_game().is_finished() {
                    return Err(ARCHIVE.into());
                }
                if facts.release.is_some_and(|n| n != build) {
                    result = Readiness::Refreshed;
                }
            } else if rev == self.head {
                self.check_playback(&frame)?;
            }
            Ok(())
        })
        .await?;
        Ok(result)
    }
}

async fn snapshot(tx: &Transaction<'_>, id: &str, build: u64) -> Result<Readiness, BranchError> {
    let Some(row) = tx
        .query_opt("SELECT data,owners FROM native_matches WHERE id=$1", &[&id])
        .await?
    else {
        return Ok(Readiness::Closed);
    };
    let Ok(Json(m)) = row.try_get::<_, Json<Box<Match>>>(0) else {
        return Err(BranchError::Invalid(ARCHIVE.into()));
    };
    if id.is_empty() || m.id != id || m.check_result().is_err() {
        return Err(BranchError::Invalid(ARCHIVE.into()));
    }
    if m.closed() {
        return Ok(Readiness::Closed);
    }
    let owners: Vec<String> = row.try_get(1)?;
    if !m.owners().is_ok_and(|o| o == owners)
        || m.seed.is_empty()
        || m.head < 0
        || m.head > m.revision
    {
        return Err(BranchError::Invalid(ARCHIVE.into()));
    }
    m.check_line(tx, build).await
}

pub(in crate::native::matches) async fn check(
    db: &mut Client,
    build: u64,
) -> Result<Counts, Error> {
    let mut counts = Counts::default();
    let mut after: Option<String> = None;
    loop {
        let page = db
            .query(
                "SELECT id FROM native_matches
                 WHERE $1::text IS NULL OR id > $1
                 ORDER BY id LIMIT 64",
                &[&after],
            )
            .await?;
        if page.is_empty() {
            return Ok(counts);
        }
        for row in page {
            let id = row.try_get::<_, String>(0)?;
            let tx = db
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await?;
            let item = snapshot(&tx, &id, build).await;
            tx.rollback().await?;
            match item {
                Ok(Readiness::Closed) => {}
                Ok(Readiness::Unchanged) => counts.unchanged += 1,
                Ok(Readiness::Refreshed) => counts.refreshed += 1,
                Err(BranchError::Invalid(_)) => counts.blocked += 1,
                Err(BranchError::Database(error)) => return Err(error),
            }
            after = Some(id);
        }
    }
}

async fn report() -> io::Result<Counts> {
    let release = releases::number()?;
    let failed =
        |_| io::Error::other("Cannot check saves. Verify the database and runtime grants.");
    let mut db = trace7_database::native::connect()
        .await
        .map_err(|_| io::Error::other("Cannot connect to the game database."))?;
    db.batch_execute("SET default_transaction_read_only=on")
        .await
        .map_err(failed)?;
    install_key(&db).await?;
    check(&mut db, release).await.map_err(failed)
}

pub(crate) async fn cli() -> bool {
    if !env::args().skip(1).eq(["--check-saves"]) {
        return false;
    }
    match report().await {
        Ok(counts) => {
            println!(
                "{}",
                serde_json::to_string(&counts).expect("numeric summary")
            );
            if counts.blocked > 0 {
                std::process::exit(1)
            }
            true
        }
        Err(_) => {
            eprintln!("Could not check saves. Verify the database and runtime grants.");
            std::process::exit(2)
        }
    }
}

// checkSaves:186
#[test]
fn heist_only_rebinds_the_runners_free_window_and_the_active_decision() {
    use serde_json::json;
    let value = json!({"id":"raid","seed":"raid","title":"Heist","at":0,"revision":12,"branch":0,
          "head":12,"score":{},"seats":crate::native::matches::test_seats(),"heistSeed":"warehouse",
          "freeRewind":{"by":"runner","to":8}});
    let mut m: Match = serde_json::from_value(value).unwrap();
    assert!(!m.closed());
    let revisions = |m: &Match| {
        [5, 8, 10, 12, 14]
            .into_iter()
            .filter(|&rev| m.playable(rev))
            .collect::<Vec<_>>()
    };
    assert_eq!(revisions(&m), [8, 10, 12]);
    m.free_rewind = None;
    assert_eq!(revisions(&m), [12]);
    m.settings.insert("heistAbandoned".into(), true.into());
    assert!(m.closed());
    m.settings.remove("heistAbandoned");
    m.winner = Some(Side::Runner.into());
    assert!(m.closed());
}
