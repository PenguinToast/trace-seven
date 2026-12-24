//! Copy at most one live game per transaction. Never hold an account lock
//! between games or publish a room separately from its verified recording.
use super::super::{backfill_session, resume_owned};
use super::{COPIED, LIVE, Report, blocked_reason, database, now, page};
use crate::diagnostic::configuration;
use std::{io, time::Duration};
use tokio::time::{sleep, timeout};
use tokio_postgres::{Client, IsolationLevel, Transaction, types::ToSql};

#[cfg(test)]
mod tests;

enum Outcome {
    Copied,
    Gone,
    Blocked(String),
}

async fn try_lock(
    tx: &Transaction<'_>,
    sql: &str,
    args: &[&(dyn ToSql + Sync)],
) -> io::Result<bool> {
    tx.query_one(sql, args)
        .await
        .and_then(|r| r.try_get(0))
        .map_err(database)
}

// Use the same lock order as commands, including the owner's latest Heist
// and puzzle attempt. A foreground operation wins any contested lock.
async fn attempt(tx: &Transaction<'_>, id: &str, eligible: &str) -> io::Result<Outcome> {
    let sql = format!(
        "SELECT c,r,m.data::json->>'heist' IS NOT NULL,puzzle_id FROM matches m
         WHERE m.id=$2 AND {eligible}"
    );
    let Some(row) = tx
        .query_opt(&sql, &[&(now() as i64), &id])
        .await
        .map_err(database)?
    else {
        return Ok(Outcome::Gone);
    };
    let corp: &str = row.try_get(0).map_err(database)?;
    let runner: &str = row.try_get(1).map_err(database)?;
    let heist: bool = row.try_get(2).map_err(database)?;
    let puzzle: Option<&str> = row.try_get(3).map_err(database)?;
    if corp == runner || corp.is_empty() || runner.is_empty() {
        return Ok(Outcome::Blocked("invalid-owners".into()));
    }
    let mut seats = [corp, runner];
    seats.sort_unstable();
    for seat in seats.into_iter().filter(|s| *s != "AI") {
        if !try_lock(
            tx,
            "SELECT pg_try_advisory_xact_lock_shared(hashtextextended(current_schema() || ':account:' || $1,0))",
            &[&seat],
        ).await? {
            return Ok(Outcome::Blocked("busy".into()));
        }
    }
    let owner = if corp == "AI" { runner } else { corp };
    if heist && !try_lock(
        tx,
        "SELECT pg_try_advisory_xact_lock(hashtextextended(current_schema() || ':native-heist:' || $1,0))",
        &[&owner],
    ).await? {
        return Ok(Outcome::Blocked("busy".into()));
    }
    if let Some(puzzle) = puzzle
        && !try_lock(
            tx,
            "SELECT pg_try_advisory_xact_lock(hashtext(current_schema() || ':puzzle:' || $1),hashtext($2))",
            &[&owner, &puzzle],
        ).await?
    {
        return Ok(Outcome::Blocked("busy".into()));
    }
    // Skip an in-flight watch instead of building a queue behind it. Recheck
    // every input to lock selection, then take a fresh statement snapshot
    // for the native row and eligibility via the normal resume path.
    if tx
        .query_opt(
            "SELECT FROM matches WHERE id=$1 AND c=$2 AND r=$3
             AND (data::json->>'heist' IS NOT NULL)=$4 AND puzzle_id IS NOT DISTINCT FROM $5
             FOR UPDATE SKIP LOCKED",
            &[&id, &corp, &runner, &heist, &puzzle],
        )
        .await
        .map_err(database)?
        .is_none()
    {
        return Ok(Outcome::Blocked("busy".into()));
    }
    match resume_owned(tx, owner, id).await {
        Ok(true) => {
            // A guest can expire during verification. Roll back all staged
            // rows rather than making a fresh recording out of an expired one.
            let live = format!("SELECT FROM matches m WHERE m.id=$2 AND {LIVE}");
            if tx
                .query_opt(&live, &[&(now() as i64), &id])
                .await
                .map_err(database)?
                .is_some()
            {
                return Ok(Outcome::Copied);
            }
        }
        Ok(false) => {
            // Distinguish a winning concurrent transfer or expiry from an
            // unowned multiplayer game that remains eligible in inventory.
            if tx
                .query_opt(&sql, &[&(now() as i64), &id])
                .await
                .map_err(database)?
                .is_some()
            {
                return Ok(Outcome::Blocked("invalid-owners".into()));
            }
        }
        Err(error) => {
            // Never treat an aborted SQL transaction as a rejected recording.
            tx.batch_execute("SELECT 1").await.map_err(database)?;
            let reason = match error.as_str() {
                crate::native::matches::UNAVAILABLE => "invalid-owners",
                _ => blocked_reason(&error).ok_or_else(|| {
                    configuration(
                        "Cannot verify active game. Check the database, schema and grants.",
                    )
                })?,
            };
            return Ok(Outcome::Blocked(reason.into()));
        }
    }
    Ok(Outcome::Gone)
}

async fn copy(db: &mut Client, report: &mut Report) -> io::Result<()> {
    let eligible = format!("{LIVE} AND NOT {COPIED}");
    let mut after = None;
    loop {
        let ids = page(db, &eligible, now() as i64, &after).await?;
        if ids.is_empty() {
            return Ok(());
        }
        for id in ids {
            let tx = db
                .build_transaction()
                .isolation_level(IsolationLevel::ReadCommitted)
                .start()
                .await
                .map_err(database)?;
            let outcome = timeout(Duration::from_secs(20), attempt(&tx, &id, &eligible))
                .await.map_err(|_| configuration(
                    "Active verification timed out. Check load before retrying --backfill-active.",
                ))??;
            if matches!(outcome, Outcome::Copied) {
                tx.batch_execute("SET CONSTRAINTS ALL IMMEDIATE")
                    .await
                    .map_err(database)?;
                tx.commit().await.map_err(|_| configuration(
                    "Commit status unknown. Run --check-legacy before retrying --backfill-active.",
                ))?;
                report.passed += 1;
            } else {
                tx.rollback().await.map_err(database)?;
                if let Outcome::Blocked(reason) = outcome {
                    *report.blocked.entry(reason).or_default() += 1;
                }
            }
            after = Some(id);
            sleep(Duration::from_millis(50)).await;
        }
    }
}

pub(super) async fn run(public: bool) -> io::Result<bool> {
    let mut db = backfill_session(public).await?;
    let mut report = Report::default();
    let result = copy(&mut db, &mut report).await;
    report.verified(result)
}
