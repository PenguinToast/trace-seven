//! The writer transition is fenced by schema 27. Once the TypeScript
//! writer is gone, a locked source row serializes concurrent conversions,
//! including reconnects on separate Rust replicas.
use super::{
    COPIED, LIVE, Result, blocked_reason, cli, database, now, prepare, publish, rooms, transfer,
};
use crate::diagnostic::configuration;
use std::io;
use tokio_postgres::{Client, Transaction};

fn eligible() -> String {
    format!(
        "SELECT EXISTS(SELECT FROM accounts WHERE owner=$3)
        FROM matches m WHERE m.id=$2 AND (m.c=$3 OR m.r=$3)
        AND ((m.summary).kind='solo' OR EXISTS (SELECT FROM accounts WHERE owner=$3))
        AND {LIVE} AND NOT {COPIED}"
    )
}

/// Called only on a native miss in the authenticated read snapshot.
/// An ordinary watch never queues behind a recovery or locks the old row.
pub(in crate::native::matches) async fn candidate(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
) -> Result<bool> {
    Ok(owner != "AI"
        && tx
            .query_opt(&eligible(), &[&(now() as i64), &id, &owner])
            .await
            .map_err(database)?
            .is_some())
}

/// The caller holds the authenticated owner's account lock in a read
/// committed transaction. Always discard that transaction on error.
pub(in crate::native) async fn resume_owned(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
) -> Result<bool> {
    if owner == "AI" {
        return Ok(false);
    }
    let lock = format!("{} FOR UPDATE OF m", eligible());
    let Some(row) = tx
        .query_opt(&lock, &[&(now() as i64), &id, &owner])
        .await
        .map_err(database)?
    else {
        return Ok(false);
    };
    // Waiting on an unchanged legacy row does not refresh the NOT EXISTS
    // subquery in the lock statement. Take a new statement snapshot.
    if tx
        .query_opt("SELECT FROM native_matches WHERE id=$1", &[&id])
        .await
        .map_err(database)?
        .is_some()
    {
        return Ok(false);
    }
    let (m, steps) = prepare(tx, id, true).await?;
    m.player(owner, row.get(0))?;
    publish(tx, m, steps).await?;
    Ok(true)
}

fn setup(_: impl std::fmt::Display) -> io::Error {
    configuration(
        "Could not recover multiplayer rooms. Check the schema, runtime grants and --check-legacy.",
    )
}

/// A waiting invitation or a live table must be discoverable by its room
/// code before either player watches it. Transfer just those at first boot.
/// The marker and the rooms commit together, so retries cannot revive a
/// closed invitation. Solo games have no dependency on this directory.
pub(in crate::native) async fn bootstrap(db: &mut Client) -> io::Result<()> {
    let mut tx = db.transaction().await.map_err(setup)?;
    if tx
        .execute(
            "INSERT INTO native_bootstrap(task) VALUES ('rooms') ON CONFLICT DO NOTHING",
            &[],
        )
        .await
        .map_err(setup)?
        == 0
    {
        return Ok(());
    }
    let filter = format!("{LIVE} AND m.c <> 'AI' AND m.r <> 'AI' AND NOT {COPIED}");
    let at = now() as i64;
    let mut after = None;
    let mut skipped = 0;
    loop {
        let ids = cli::page(&tx, &filter, at, &after).await?;
        if ids.is_empty() {
            break;
        }
        for id in ids {
            let game = tx.transaction().await.map_err(setup)?;
            match transfer(&game, &id).await {
                Ok(()) => game.commit().await.map_err(setup)?,
                Err(e) if blocked_reason(&e).is_some() => {
                    game.rollback().await.map_err(setup)?;
                    skipped += 1;
                }
                Err(e) => return Err(setup(e)),
            }
            after = Some(id);
        }
    }
    rooms::import_waiting(&tx).await.map_err(setup)?;
    tx.commit().await.map_err(setup)?;
    if skipped != 0 {
        eprintln!(
            "Left {skipped} unverified multiplayer games in read-only storage. Run --check-legacy."
        );
    }
    Ok(())
}
