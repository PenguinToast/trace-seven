//! Verify the complete path from a TypeScript opening to its saved head.
//! Conversion never rewrites the source. A single transaction publishes
//! the room, match and authenticated native history together.
use super::{
    ARCHIVE, ManualMatch, Match, Result, SIDES, Side, now,
    store::database,
    timeline::{Decision, Provenance},
};
use crate::native::rooms;
use serde_json::Value;
use tokio_postgres::{Row, Transaction};
use trace7_archive::{MatchHistory, Viewer};

mod cli;
mod memory;
mod metadata;
mod recover;
mod resume;
mod rewards;
mod timing;
pub(in crate::native) use cli::backfill_session;
pub(crate) use cli::import_cli;
pub(super) use metadata::{restore_heist, retired_heist};
pub(super) use resume::candidate;
pub(in crate::native) use resume::{bootstrap, resume_owned};

pub(in crate::native) const LIVE: &str = "NOT (m.summary).finished AND NOT (m.summary).pruned
    AND coalesce((m.summary).guest_expires > $1, true)
    AND coalesce((m.summary).open_expires > $1, true)
    AND coalesce((m.summary).replay_expires > $1, true)
    AND (m.data::json->>'heistAbandoned') IS DISTINCT FROM 'true'";
pub(in crate::native) const COPIED: &str = "EXISTS (SELECT FROM native_matches n WHERE n.id=m.id)";

const UNSUPPORTED: &str = "Unsupported legacy position";

/// Only known recording problems may fall back to the archived board.
/// Keep unknown failures fatal and database contents out of diagnostics.
pub(in crate::native) fn blocked_reason(error: &str) -> Option<&str> {
    match error {
        ARCHIVE => Some("invalid-recording"),
        UNSUPPORTED | rooms::INVALID_IMPORT => Some("unsupported"),
        _ => error
            .strip_prefix(UNSUPPORTED)?
            .strip_prefix(": ")
            .filter(|s| (1..=64).contains(&s.len()))
            .filter(|s| {
                s.bytes()
                    .all(|b| b.is_ascii_lowercase() || matches!(b, b'-' | b' '))
            }),
    }
}

struct Step {
    rev: i32,
    parent: i32,
    at: Option<u64>,
    game: ManualMatch,
    decision: Option<Decision>,
    timing: super::Timing,
    memory: Option<Box<trace7_ai::Memory>>,
}

// Empty or pruned frames on abandoned branches must not block conversion.
// Reject a broken link on the retained line even if its successor looks valid.
// Following decreasing parents bounds the query in the presence of a cycle.
const ANCESTRY: &str = "
WITH RECURSIVE branch AS (
    SELECT rev, parent FROM steps WHERE id=$1 AND rev=$2
    UNION ALL
    SELECT s.rev, s.parent FROM branch b
    JOIN steps s ON s.id=$1 AND s.rev=b.parent
    WHERE b.parent>=0 AND b.parent<b.rev
)
SELECT s.rev, s.parent, s.frame, d.memory_rev, d.memory
FROM branch b JOIN steps s ON s.id=$1 AND s.rev=b.rev
LEFT JOIN decisions d ON d.id=s.id AND d.rev=s.rev
ORDER BY s.rev";

fn verify(mut m: Match, saved: Value, rows: Vec<Row>) -> Result<(Match, Vec<Step>)> {
    let mut history = MatchHistory::new();
    for row in &rows {
        history
            .push(row.get(0), row.get(1), row.get(2))
            .map_err(|_| ARCHIVE)?;
    }
    let head = history.head().map_err(|_| ARCHIVE)?;
    if head.revision() != m.head {
        return Err(ARCHIVE.into());
    }
    let mut steps =
        recover::branch(&m, &history).map_err(|problem| format!("{UNSUPPORTED}: {problem}"))?;
    // TypeScript interns identical memory against the immediate parent's
    // checkpoint. A pointer cannot retrieve observations from a discarded
    // future or another branch, even if that revision still exists in SQL.
    let mut puzzle = metadata::Puzzle::new(&m, &saved)?;
    let mut origin = None;
    for ((step, pos), row) in steps.iter_mut().zip(history.positions()).zip(rows.iter()) {
        let link: Option<i32> = row.get(3);
        let content: Option<&str> = row.get(4);
        if let Some(rev) = link {
            if origin.as_ref().map(|(source, _)| *source) != Some(rev) || content.is_some() {
                return Err(ARCHIVE.into());
            }
        } else {
            origin = content
                .map(|raw| serde_json::from_str::<Value>(raw).map(|v| (step.rev, v)))
                .transpose()
                .map_err(|_| ARCHIVE)?;
        }
        let notes = if step.rev == m.head && saved.get("memory").is_some() {
            &saved["memory"]
        } else {
            origin.as_ref().map_or(&Value::Null, |(_, v)| v)
        };
        puzzle.observe(step.rev, notes)?;
        step.memory = memory::decode(&m, notes, pos)?;
        rewards::observe(&mut m, &step.game, step.rev);
    }
    m.puzzle_plan = puzzle.finish();
    let game = &steps.last().ok_or(ARCHIVE)?.game;
    metadata::validate_head(&mut m, game)?;
    timing::decode(&mut m, &saved, head)?;
    if let Some(settings) = &m.pending_timing {
        settings
            .resume_pending(&mut game.clone())
            .map_err(|_| UNSUPPORTED)?;
    }
    Ok((m, steps))
}

async fn prepare(tx: &Transaction<'_>, id: &str, write: bool) -> Result<(Match, Vec<Step>)> {
    let sql = if write {
        "SELECT c,r,data FROM matches WHERE id=$1 FOR UPDATE"
    } else {
        "SELECT c,r,data FROM matches WHERE id=$1"
    };
    let row = tx
        .query_opt(sql, &[&id])
        .await
        .map_err(database)?
        .ok_or(UNSUPPORTED)?;
    let saved: Value = serde_json::from_str(row.get("data")).map_err(|_| ARCHIVE)?;
    let mut m = metadata::decode(&saved, id, [row.get("c"), row.get("r")], now())?;
    let rows = tx
        .query(ANCESTRY, &[&id, &m.head])
        .await
        .map_err(database)?;
    let mut parent = -1;
    let mut revisions = Vec::with_capacity(rows.len());
    for row in &rows {
        let rev: i32 = row.get(0);
        if row.get::<_, i32>(1) != parent || (parent == -1 && rev != 0) || rev <= parent {
            return Err(ARCHIVE.into());
        }
        revisions.push(rev);
        parent = rev;
    }
    if parent != m.head {
        return Err(ARCHIVE.into());
    }
    metadata::prepare(tx, &mut m, &revisions).await?;
    rewards::import(&mut m, &saved, &revisions)?;
    if metadata::is_room(&m) {
        rooms::import_room(tx, &saved, write).await?;
    }
    tokio::task::spawn_blocking(move || verify(m, saved, rows))
        .await
        .map_err(|_| ARCHIVE)?
}

async fn validate(tx: &Transaction<'_>, id: &str) -> Result<()> {
    prepare(tx, id, false).await.map(drop)
}

async fn transfer(tx: &Transaction<'_>, id: &str) -> Result<()> {
    let (m, steps) = prepare(tx, id, true).await?;
    publish(tx, m, steps).await
}

async fn publish(tx: &Transaction<'_>, mut m: Match, steps: Vec<Step>) -> Result<()> {
    if m.is_heist() {
        m.bind_imported_heist()?;
    }
    m.bump()?;
    m.insert(tx).await?;
    let mut previous = None;
    for step in steps {
        m.head = step.rev;
        let point = m
            .record_with_origin(
                tx,
                &step.game,
                step.parent,
                step.decision,
                previous.as_ref().map(|(point, slots)| (point, slots)),
                step.timing,
                Provenance {
                    memory: step.memory,
                    at: step.at,
                    release: None,
                },
            )
            .await?;
        previous = Some((point, super::events::Slots::capture(&step.game)));
    }
    Ok(())
}
