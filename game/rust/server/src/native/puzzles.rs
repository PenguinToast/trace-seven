//! Puzzle commands share the same authenticated transaction and receipt as
//! board commands. The database resolves publication grants and pinned
//! attempts. Only the listing projection may expose a published definition.
mod catalog;
pub(crate) use catalog::puzzle_cli;
mod drafts;
pub(super) mod edition;
mod listing;
mod setup;
pub(super) use drafts::{confirmed, start_recording};
pub(super) use setup::server as valid_server;
#[cfg(test)]
pub(super) fn validate_draft(puzzle: &Value) -> Result<Value, String> {
    drafts::author_input(&serde_json::json!({"puzzle":puzzle}))
}
#[cfg(test)]
pub(super) fn intel(puzzle: &Value) -> Option<Value> {
    Some(listing::summary(puzzle)?["intel"].take())
}
#[cfg(test)]
mod tests;

use super::{Identity, Update, commands::identifier};
use serde_json::Value;
use tokio_postgres::Transaction;
use trace7_database::puzzles::{self, Data, Query};

const INVALID: &str = "Invalid request";

pub(super) fn handles(op: &str) -> bool {
    matches!(
        op,
        "puzzles"
            | "puzzleAuthorPlay"
            | "communityPuzzle"
            | "communityPuzzles"
            | "puzzleStats"
            | "puzzleComments"
            | "postPuzzleComment"
            | "deletePuzzleComment"
            | "puzzleDrafts"
            | "puzzleDraft"
            | "deletePuzzleDraft"
            | "savePuzzleDraft"
            | "publishPuzzle"
    )
}

pub(super) fn community(v: &Value) -> Option<&str> {
    let edition = v.as_str()?;
    let key = edition.strip_prefix("user-")?;
    (key.len() == 36
        && key.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => matches!(b,b'0'..=b'9'|b'a'..=b'f'),
        }))
    .then_some(edition)
}

/// The main solution is line zero. Script selection, draft migration and
/// demonstration replay must all count subsequent branches in stored order.
pub(super) fn lines(definition: &Value) -> impl Iterator<Item = &Value> + Clone {
    std::iter::once(definition).chain(definition["alternatives"].as_array().into_iter().flatten())
}

fn integer(n: &Value) -> Option<i64> {
    n.as_f64()
        .filter(|n| n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
        .map(|n| n as i64)
}

fn query(op: &str, p: &Value) -> Result<Query, &'static str> {
    let puzzle = || identifier(&p["puzzle"]).map(str::to_owned);
    Ok(match op {
        "puzzles" => Query::Catalog,
        "communityPuzzles" => Query::Community {
            before: p
                .get("before")
                .map(|id| community(id).map(str::to_owned).ok_or(INVALID))
                .transpose()?,
        },
        "communityPuzzle" => Query::Edition {
            puzzle: community(&p["puzzle"]).ok_or(INVALID)?.to_owned(),
            // A save takes precedence over a malformed or retired link.
            // Empty key denies access if there is no retained attempt.
            key: p
                .get("puzzleKey")
                .map(|k| identifier(k).unwrap_or("").to_owned()),
            now: super::now() as i64,
        },
        "puzzleStats" => Query::Stats(
            p["puzzles"]
                .as_array()
                .filter(|ids| ids.len() <= 100)
                .ok_or(INVALID)?
                .iter()
                .map(|id| identifier(id).map(str::to_owned).ok_or(INVALID))
                .collect::<Result<_, _>>()?,
        ),
        "puzzleComments" => Query::Discussion {
            puzzle: puzzle().ok_or(INVALID)?,
            // Check publication before reporting a bad page cursor.
            before: p.get("before").map(|n| integer(n).unwrap_or(0)),
        },
        "postPuzzleComment" => Query::Post {
            puzzle: puzzle(),
            text: p["text"]
                .as_str()
                .ok_or(INVALID)?
                .trim_matches(|c: char| c == '\u{feff}' || c.is_whitespace() && c != '\u{85}')
                .to_owned(),
        },
        "deletePuzzleComment" => Query::Delete {
            puzzle: puzzle(),
            n: integer(&p["n"]),
        },
        "puzzleDrafts" => Query::Drafts,
        "puzzleDraft" => Query::Draft(identifier(&p["draft"]).ok_or(INVALID)?.to_owned()),
        "deletePuzzleDraft" => Query::DeleteDraft {
            draft: identifier(&p["draft"]).map(str::to_owned),
            revision: integer(&p["revision"]),
        },
        _ => return Err(INVALID),
    })
}

pub(super) fn author_recording(p: &Value) -> Result<Value, String> {
    let puzzle = drafts::author_input(p)?;
    let details = setup::check_details(&puzzle);
    let mut value = super::matches::author_play(p, puzzle)?;
    if value["verified"] == true
        && let Err(reason) = details
    {
        value["verified"] = false.into();
        value["error"] = serde_json::json!({"key":reason});
    }
    Ok(value)
}

pub(super) async fn handle(
    tx: &Transaction<'_>,
    identity: &Identity,
    op: &str,
    p: &Value,
) -> Result<Update, String> {
    if op == "puzzleAuthorPlay" {
        let value = author_recording(p)?;
        return Ok(Update {
            value,
            ..Update::default()
        });
    }
    if matches!(op, "savePuzzleDraft" | "publishPuzzle") {
        return drafts::write(tx, identity, op, p).await;
    }
    let query = query(op, p)?;
    if let Query::Edition { puzzle, .. } = &query
        && let Some(value) = edition::pinned(tx, &identity.owner, puzzle).await?
    {
        return Ok(Update {
            value,
            ..Default::default()
        });
    }
    let data = puzzles::execute(
        tx,
        &identity.owner,
        identity.user.as_deref(),
        identity.session.as_deref(),
        query,
    )
    .await?;
    let value = match data {
        Data::Ready(mut value) if op == "puzzleDraft" => {
            drafts::migrate(&mut value["puzzle"]);
            value
        }
        Data::Ready(value) => value,
        Data::Project(items) => listing::project(op, items)?,
    };
    Ok(Update {
        value,
        ..Default::default()
    })
}
