//! Drafts and immutable publications. A recording depends on its action menu.
//! A missing pin on a recording selects the original edition. Even a
//! winning replay with today's menus can have selected different actions.
use super::*;
use crate::native::spans::Span;
use serde_json::json;

const INVALID_PUZZLE: &str = "Invalid puzzle";
const MISSING: &str = "This puzzle is no longer available.";
const INCOMPLETE: &str = "Complete the puzzle and record a winning solution before sharing.";
const CHANGED: &str = "This draft changed. Reopen it before saving.";
pub(super) const TIMING: u64 = trace7_live::manual::CURRENT_TIMING as u64;
// Until all replicas understand edition 13, only stamp edition 12.
pub(super) const WRITE_TIMING: u64 = 12;
pub(super) const POOL: u64 = trace7_live::manual::CURRENT_CARD_POOL as u64;

fn commands(line: &Value) -> [&Value; 3] {
    [&line["moves"], &line["replies"], &line["decisions"]]
}

fn recording(p: &Value) -> bool {
    lines(p)
        .flat_map(commands)
        .any(|v| v.as_array().is_some_and(|array| !array.is_empty()))
}

/// Only a single blank line has no recorded timing to preserve. An
/// editor replay must not invent a missing pool pin either.
pub(in crate::native) fn start_recording(p: &mut Value) {
    if !recording(p) && lines(p).nth(1).is_none() {
        p["solutionVersion"] = json!(WRITE_TIMING);
    }
}

pub(super) fn migrate(p: &mut Value) {
    if p.is_object() && !recording(p) {
        p["solutionVersion"] = json!(WRITE_TIMING);
        if p.get("solutionPool").is_none() {
            p["solutionPool"] = json!(POOL);
        }
    }
}

/// Receipts retain only a row address and revision. A later revocation or
/// ownership change must never return the previously issued share key.
pub(in crate::native) async fn confirmed(
    tx: &Transaction<'_>,
    who: &Identity,
    receipt: &Value,
) -> Result<Value, String> {
    let id = identifier(&receipt["id"]).ok_or(INVALID)?;
    let Data::Ready(summary) = puzzles::execute(
        tx,
        &who.owner,
        who.user.as_deref(),
        who.session.as_deref(),
        Query::DraftSummary(id.to_owned()),
    )
    .await?
    else {
        return Err(INVALID.into());
    };
    if summary["revision"] != receipt["revision"] {
        return Err(CHANGED.into());
    }
    Ok(summary)
}

fn db_error(_: tokio_postgres::Error) -> String {
    "Could not save this puzzle.".to_owned()
}

fn normalized(p: &Value) -> Result<Value, String> {
    let mut puzzle = p
        .get("puzzle")
        .filter(|v| v.is_object())
        .ok_or(INVALID_PUZZLE)?
        .clone();
    if puzzle.get("hints").is_none() {
        puzzle["hints"] = json!([]);
    }
    let hints = puzzle["hints"]
        .as_array_mut()
        .filter(|a| a.len() <= 2)
        .ok_or(INVALID_PUZZLE)?;
    hints.resize_with(2, || json!(""));
    if puzzle.get("insight").is_none() {
        puzzle["insight"] = json!("");
    }
    if !super::setup::description(&puzzle) {
        return Err(INVALID_PUZZLE.into());
    }
    Ok(puzzle)
}

/// The setup has its own schema. Validate scripts against their own
/// bounded replay reader, keeping their arrays out of the setup parser.
pub(super) fn author_input(request: &Value) -> Result<Value, String> {
    let mut puzzle = normalized(request)?;
    if let Some(line) = request.get("moves").filter(|a| !a.is_null()) {
        puzzle["moves"] = line.clone();
    }
    if puzzle.get("moves").is_none() {
        puzzle["moves"] = json!([]);
    }
    check_format(&puzzle)?;
    start_recording(&mut puzzle);
    Ok(puzzle)
}

pub(super) fn check_format(puzzle: &Value) -> Result<(), String> {
    let lines: Vec<_> = lines(puzzle).collect();
    if lines.len() > 8
        || puzzle.get("alternatives").is_some_and(|a| !a.is_array())
        || lines.iter().any(|line| {
            !line["moves"].as_array().is_some_and(|a| a.len() <= 300)
                || (line.get("replies").is_some() && line.get("decisions").is_some())
                || ["decisions", "replies"].iter().any(|k| {
                    line.get(k)
                        .is_some_and(|v| !v.as_array().is_some_and(|a| a.len() <= 400))
                })
        })
    {
        return Err(INVALID_PUZZLE.into());
    }
    let mut setup = puzzle.clone();
    let parts = setup.as_object_mut().ok_or(INVALID_PUZZLE)?;
    for key in ["decisions", "replies", "alternatives", "preferWhen"] {
        parts.remove(key);
    }
    setup["moves"] = json!([]);
    if !super::setup::valid(&setup) {
        return Err(INVALID_PUZZLE.into());
    }
    super::super::matches::check_scripts(puzzle, false).map_err(|_| INVALID_PUZZLE.into())
}

fn validate(puzzle: &Value, old: Option<&Value>) -> Result<(), String> {
    // Reopen and edit existing descriptions without changing any private
    // position, opponent script or historical choice. Never discard a
    // recorded branch to make an unsupported setup fit the new engine.
    if let Some(old) = old {
        if puzzle["id"] != old["id"] {
            return Err(INVALID_PUZZLE.into());
        }
        let mut updated = old.clone();
        migrate(&mut updated);
        for key in ["title", "art", "difficulty", "hints", "insight"] {
            updated[key] = puzzle[key].clone();
        }
        if &updated == puzzle {
            return Ok(());
        }
    }
    check_format(puzzle)
}

/// Rehearsing community recordings must use the publication contract,
/// including optional hints and every solver and opponent line.
pub(super) fn check_publication(definition: &Value) -> Result<(), String> {
    check_format(definition)?;
    setup::check_details(definition)?;
    super::super::matches::check_scripts(definition, true).map_err(|_| INCOMPLETE.into())
}

/// Lock the private row before checking its solution. A new edition has a
/// new address and key. Visibility changes on the same edition retain its
/// discussion, but never revive a key after it has been withdrawn.
async fn publish(
    tx: &Transaction<'_>,
    id: &str,
    row: &tokio_postgres::Row,
    visibility: &str,
) -> Result<(), String> {
    let prior = row
        .try_get::<_, Option<&str>>("edition")
        .map_err(db_error)?;
    let current: bool = row.try_get("current_edition").map_err(db_error)?;
    let mut edition = None;
    let mut key = None;
    if visibility != "private" {
        let definition: Value = row.try_get("definition").map_err(db_error)?;
        check_publication(&definition)?;
        edition = if current {
            prior.map(str::to_owned)
        } else {
            let row = tx
                .query_one("SELECT 'user-'||gen_random_uuid()::text", &[])
                .await
                .map_err(db_error)?;
            Some(row.try_get(0).map_err(db_error)?)
        };
        if visibility == "link" {
            if current {
                key = row.try_get("link_key").map_err(db_error)?;
            }
            if key.is_none() {
                key = Some(super::super::matches::random::<32>()?);
            }
        }
    }
    if let Some(old) = prior
        && edition.as_deref() != Some(old)
    {
        tx.execute("DELETE FROM puzzle_comments WHERE puzzle=$1", &[&old])
            .await
            .map_err(db_error)?;
    }
    tx.execute(
        "UPDATE puzzle_drafts SET published_at=CASE WHEN $2::text IS NULL THEN NULL
        WHEN edition=$2 AND link_key IS NOT DISTINCT FROM $3::text THEN published_at ELSE now() END,
        published=CASE WHEN $2 IS NULL THEN NULL ELSE definition END, edition=$2,link_key=$3,
        revision=revision+1,updated=now() WHERE id=$1",
        &[&id, &edition, &key],
    )
    .await
    .map_err(db_error)?;
    Ok(())
}

async fn create(tx: &Transaction<'_>, owner: &str, p: &Value) -> Result<String, String> {
    if p.get("revision").is_some() {
        return Err(INVALID.into());
    }
    let puzzle = normalized(p)?;
    validate(&puzzle, None)?;
    Span::LOCK
        .run(tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':drafts'), hashtext($1))",
            &[&owner],
        ))
        .await
        .map_err(db_error)?;
    let row = tx
        .query_opt(
            "INSERT INTO puzzle_drafts(id,owner,definition)
         SELECT gen_random_uuid()::text,$1,$2
         WHERE (SELECT count(*) FROM puzzle_drafts WHERE owner=$1)<100 RETURNING id",
            &[&owner, &puzzle],
        )
        .await
        .map_err(db_error)?
        .ok_or("You have 100 puzzles. Delete one to save a new puzzle.")?;
    row.try_get("id").map_err(db_error)
}

pub(super) async fn write(
    tx: &Transaction<'_>,
    who: &Identity,
    op: &str,
    p: &Value,
) -> Result<Update, String> {
    if who.user.is_none() || who.session.is_none() {
        return Err("Sign in to use this feature.".into());
    }
    let owner = &who.owner;
    let visibility = if op == "publishPuzzle" {
        Some(
            p["visibility"]
                .as_str()
                .filter(|v| matches!(*v, "private" | "link" | "public"))
                .ok_or(INVALID)?,
        )
    } else {
        None
    };
    if visibility.is_none() && p.get("draft").is_none() {
        let id = create(tx, owner, p).await?;
        let value = confirmed(tx, who, &json!({"id":id,"revision":1})).await?;
        return Ok(Update {
            value,
            ..Default::default()
        });
    }
    let id = identifier(&p["draft"]).ok_or(INVALID)?;
    let row = Span::LOCK
        .run(tx.query_opt(
            "SELECT definition,revision,edition,link_key,
             (edition IS NOT NULL AND published IS NOT DISTINCT FROM definition) AS current_edition
             FROM puzzle_drafts WHERE id=$1 AND owner=$2 FOR UPDATE",
            &[&id, owner],
        ))
        .await
        .map_err(db_error)?
        .ok_or(MISSING)?;
    let rev: i32 = row.try_get("revision").map_err(db_error)?;
    if integer(&p["revision"]) != Some(i64::from(rev)) {
        return Err(CHANGED.into());
    }
    if let Some(visibility) = visibility {
        publish(tx, id, &row, visibility).await?;
    } else {
        let old: Value = row.try_get("definition").map_err(db_error)?;
        let mut puzzle = normalized(p)?;
        for key in ["solutionPool", "solutionVersion"] {
            if puzzle.get(key).is_none()
                && let Some(pin) = old.get(key)
                && (key == "solutionPool" || recording(&old))
            {
                puzzle[key] = pin.clone();
            }
        }
        validate(&puzzle, Some(&old))?;
        // Older editors could return an inferred timing pin after opening
        // a complete legacy recording. Keep the original on a resave or
        // description edit, including when the only commands are replies.
        if old.get("solutionVersion").is_none()
            && puzzle.get("solutionVersion").is_some()
            && recording(&old)
            && lines(&old).map(commands).eq(lines(&puzzle).map(commands))
        {
            puzzle.as_object_mut().unwrap().remove("solutionVersion");
        }
        tx.execute(
            "UPDATE puzzle_drafts SET definition=$2,revision=revision+1,updated=now()
            WHERE id=$1",
            &[&id, &puzzle],
        )
        .await
        .map_err(db_error)?;
    }
    let value = confirmed(tx, who, &json!({"id":id,"revision":i64::from(rev)+1})).await?;
    Ok(Update {
        value,
        ..Default::default()
    })
}
