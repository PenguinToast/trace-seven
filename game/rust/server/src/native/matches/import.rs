//! Offline copy of provably equivalent legacy positions. The source branch
//! and its room are never rewritten. The game service must be stopped, and
//! a failed check leaves no partial destination table or branch.
use super::{
    ARCHIVE, ManualMatch, Match, Result, SIDES, Side, now, store::database, timeline::Decision,
};
use crate::native::{install_key, rooms};
use serde_json::Value;
use std::{env, io};
use tokio_postgres::{Row, Transaction};
use trace7_archive::{MatchHistory, Viewer};

const UNSUPPORTED: &str = "Unsupported legacy position";

pub(crate) async fn import_cli(public: bool) -> io::Result<bool> {
    let args: Vec<_> = env::args().skip(1).collect();
    let write = match args.as_slice() {
        [] => return Ok(false),
        [flag] if flag == "--check-active" => false,
        [flag] if flag == "--import-active" => true,
        _ => {
            return Err(io::Error::other(
                "Expected --check-active or --import-active",
            ));
        }
    };
    if public || env::var("GAME_MULTI_ACTIVE").as_deref() == Ok("1") {
        return Err(io::Error::other(
            "Active import requires an offline local database",
        ));
    }
    let mut db = if write {
        trace7_database::native::initialize().await
    } else {
        trace7_database::native::offline().await
    }
    .map_err(io::Error::other)?;
    install_key(&db).await?;
    // A preview uses existing tables and rolls back after validating both
    // inserts and all parent and seat constraints, just like the applying path.
    let query = "SELECT m.id FROM matches m WHERE NOT (m.summary).finished
        AND NOT EXISTS(SELECT 1 FROM native_matches n WHERE n.id=m.id)
        ORDER BY m.id";
    let ids = db.query(query, &[]).await.map_err(|_| {
        io::Error::other("Initialize the native schema before checking active games")
    })?;
    let mut copied = 0;
    let mut rejected = 0;
    for row in ids {
        let id: &str = row.get(0);
        let tx = db
            .transaction()
            .await
            .map_err(|_| io::Error::other("Could not begin import"))?;
        match transfer(&tx, id).await {
            Ok(()) => {
                if write {
                    tx.commit()
                        .await
                        .map_err(|_| io::Error::other("Could not commit imported game"))?;
                } else {
                    tx.rollback()
                        .await
                        .map_err(|_| io::Error::other("Could not roll back preview"))?;
                }
                copied += 1;
            }
            Err(reason) => {
                tx.rollback()
                    .await
                    .map_err(|_| io::Error::other("Could not roll back import"))?;
                if reason != UNSUPPORTED {
                    return Err(io::Error::other(reason));
                }
                rejected += 1;
            }
        }
    }
    println!(
        "{} {copied} active games, skipped {rejected} unsupported",
        if write { "Copied" } else { "Verified" }
    );
    Ok(true)
}

struct Step {
    rev: i32,
    parent: i32,
    at: Option<u64>,
    game: ManualMatch,
    decision: Option<Decision>,
}

fn verify(
    rows: Vec<Row>,
    seed: &str,
    decks: &[u8],
    head: i32,
    id: &str,
    pool: Option<u8>,
) -> Result<Vec<Step>> {
    let mut history = MatchHistory::new();
    for row in &rows {
        history
            .push(row.get(0), row.get(1), row.get(2))
            .map_err(|_| ARCHIVE)?;
    }
    if history.head().map_err(|_| ARCHIVE)?.revision() != head {
        return Err(ARCHIVE.into());
    }
    let games = ManualMatch::import(&history, seed, decks, id, pool).map_err(|_| UNSUPPORTED)?;
    if games.len() != history.len() {
        return Err(ARCHIVE.into());
    }
    let mut steps: Vec<Step> = Vec::with_capacity(games.len());
    for (pos, game) in history.positions().zip(games) {
        let decision = if let Some(previous) = steps.last() {
            let state = previous.game.trusted_game();
            let actor = state.side;
            let viewer = if actor.is_corp() {
                Viewer::Corp
            } else {
                Viewer::Runner
            };
            let saved = pos.visible_move(viewer).map_err(|_| ARCHIVE)?;
            if saved["actor"] != actor.name() {
                return Err(UNSUPPORTED.into());
            }
            // The legacy playback names a priority pass differently from
            // the executable choice. Preserve native rewind and log semantics.
            let kind = match saved["kind"].as_str().ok_or(UNSUPPORTED)? {
                "pass" => "continue",
                kind => kind,
            };
            Some(Decision::imported(
                actor,
                state.turn,
                state.phase_name(),
                kind,
            ))
        } else {
            None
        };
        steps.push(Step {
            rev: pos.revision(),
            parent: pos.parent(),
            at: pos.recorded_at().and_then(|t| u64::try_from(t).ok()),
            game,
            decision,
        });
    }
    Ok(steps)
}

fn eligible(m: &Match, owners: [&str; 2]) -> bool {
    m.winner.is_none()
        && m.rewind.is_none()
        && m.pending_timing.is_none()
        && m.active(now())
        && m.head >= 0
        && m.head <= m.revision
        && m.branch == 0
        && (m.head as usize) < ManualMatch::MAX_IMPORT_STEPS
        && m.guest_expires_at.is_none()
        && m.option("room").is_string()
        && owners[0] != owners[1]
        && SIDES.into_iter().all(|side| {
            let owner = owners[side as usize];
            owner != "AI" && !owner.is_empty() && owner == m.owner(side) && m.seats[side].account
        })
        && m.deck(Side::Corp).format == m.deck(Side::Runner).format
        && [
            "lesson",
            "story",
            "chapter",
            "setup",
            "scenario",
            "level",
            "puzzle",
            "heist",
            "runId",
            "campaign",
            "mission",
            "playbackOnly",
            "replayLinks",
        ]
        .iter()
        .all(|k| m.option(k).is_null())
        && m.next_action.is_none()
        && m.granted_view.is_none()
        && !m.replay_revealed
        && !m.replay_expired
        && m.votes.is_empty()
        && m.shares.is_empty()
}

async fn transfer(tx: &Transaction<'_>, id: &str) -> Result<()> {
    let row = tx
        .query_opt(
            "SELECT c,r,data FROM matches WHERE id=$1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(database)?
        .ok_or(UNSUPPORTED)?;
    let saved: Value = serde_json::from_str(row.get("data")).map_err(|_| ARCHIVE)?;
    let pool = saved
        .get("cardPoolVersion")
        .map(|value| {
            value
                .as_u64()
                .and_then(|n| u8::try_from(n).ok())
                .ok_or(ARCHIVE)
        })
        .transpose()?;
    let mut m: Match = serde_json::from_value(saved.clone()).map_err(|_| UNSUPPORTED)?;
    if m.id != id || !eligible(&m, [row.get("c"), row.get("r")]) {
        return Err(UNSUPPORTED.into());
    }
    // Only unbranched openings are supported. Verify every link and require
    // a contiguous prefix, even if the metadata understates the step count.
    let limit = ManualMatch::MAX_IMPORT_STEPS as i64 + 1;
    let rows = tx
        .query(
            "SELECT rev,parent,frame FROM steps WHERE id=$1 ORDER BY rev LIMIT $2",
            &[&id, &limit],
        )
        .await
        .map_err(database)?;
    if rows.len() != m.head as usize + 1 {
        return Err(UNSUPPORTED.into());
    }
    let id = m.id.clone();
    let decks = serde_json::to_vec(&SIDES.map(|s| m.deck(s))).map_err(|_| ARCHIVE)?;
    let seed = m.seed.clone();
    let head = m.head;
    let steps = tokio::task::spawn_blocking(move || verify(rows, &seed, &decks, head, &id, pool))
        .await
        .map_err(|_| ARCHIVE)??;
    let state = steps.last().ok_or(ARCHIVE)?.game.trusted_game();
    if state.winner.is_some()
        || m.score.turn != state.turn
        || m.score.corp != state.corp.points
        || m.score.runner != state.runner.points
    {
        return Err(UNSUPPORTED.into());
    }
    rooms::import_room(tx, &saved)
        .await
        .map_err(|_| UNSUPPORTED)?;
    m.bump()?;
    m.insert(tx).await?;
    let mut previous = None;
    for step in steps {
        m.head = step.rev;
        if let Some(at) = step.at {
            m.last_active_at = Some(at);
        }
        let point = m
            .record(
                tx,
                &step.game,
                step.parent,
                step.decision,
                previous.as_ref().map(|(point, slots)| (point, slots)),
                super::Timing::manual(),
            )
            .await?;
        previous = Some((point, super::events::Slots::capture(&step.game)));
    }
    Ok(())
}
