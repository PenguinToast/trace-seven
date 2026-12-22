//! Private drafts only. A recording depends on its historical action menu.
//! Never advance its timing or pool without replaying every branch.
use super::*;
use serde_json::json;

const INVALID_PUZZLE: &str = "Invalid puzzle";
const MISSING: &str = "This puzzle is no longer available.";
const PUBLICATION_UNAVAILABLE: &str =
    "Publishing requires puzzle solution verification, which is unavailable on this server.";
const CHANGED: &str = "This draft changed. Reopen it before saving.";
pub(super) const TIMING: u64 = 11;
pub(super) const POOL: u64 = 10;

fn recording(p: &Value) -> bool {
    std::iter::once(p)
        .chain(p["alternatives"].as_array().into_iter().flatten())
        .any(|line| {
            ["moves", "replies", "decisions"]
                .iter()
                .any(|k| line[*k].as_array().is_some_and(|array| !array.is_empty()))
        })
}

pub(super) fn migrate(p: &mut Value) {
    if p.is_object() && !recording(p) {
        p["solutionVersion"] = json!(TIMING);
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
    if recording(puzzle) || old.is_some_and(recording) {
        return Err("Editing recorded puzzle lines is unavailable on this server.".into());
    }
    if !super::setup::valid(puzzle) {
        return Err(INVALID_PUZZLE.into());
    }
    Ok(())
}

async fn create(tx: &Transaction<'_>, owner: &str, p: &Value) -> Result<String, String> {
    if p.get("revision").is_some() {
        return Err(INVALID.into());
    }
    let puzzle = normalized(p)?;
    validate(&puzzle, None)?;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':drafts'), hashtext($1))",
        &[&owner],
    )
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
    let withdraw = op == "publishPuzzle";
    if withdraw {
        match p["visibility"].as_str() {
            Some("private") => {}
            Some("link" | "public") => return Err(PUBLICATION_UNAVAILABLE.into()),
            _ => return Err(INVALID.into()),
        }
    } else if p.get("draft").is_none() {
        let id = create(tx, owner, p).await?;
        let value = confirmed(tx, who, &json!({"id":id,"revision":1})).await?;
        return Ok(Update {
            value,
            ..Default::default()
        });
    }
    let id = identifier(&p["draft"]).ok_or(INVALID)?;
    let row = tx
        .query_opt(
            "SELECT CASE WHEN NOT $3 THEN definition END AS definition,revision,edition
             FROM puzzle_drafts WHERE id=$1 AND owner=$2 FOR UPDATE",
            &[&id, owner, &withdraw],
        )
        .await
        .map_err(db_error)?
        .ok_or(MISSING)?;
    let rev: i32 = row.try_get("revision").map_err(db_error)?;
    if integer(&p["revision"]) != Some(i64::from(rev)) {
        return Err(CHANGED.into());
    }
    if withdraw {
        // Withdrawal must work even for a legacy or incomplete recording.
        if let Some(edition) = row
            .try_get::<_, Option<&str>>("edition")
            .map_err(db_error)?
        {
            tx.execute("DELETE FROM puzzle_comments WHERE puzzle=$1", &[&edition])
                .await
                .map_err(db_error)?;
        }
        tx.execute(
            "UPDATE puzzle_drafts SET published_at=NULL,published=NULL,edition=NULL,
            link_key=NULL,revision=revision+1,updated=now() WHERE id=$1",
            &[&id],
        )
        .await
        .map_err(db_error)?;
    } else {
        let old: Value = row.try_get("definition").map_err(db_error)?;
        let mut puzzle = normalized(p)?;
        if puzzle.get("solutionPool").is_none()
            && let Some(pool) = old.get("solutionPool")
        {
            puzzle["solutionPool"] = pool.clone();
        }
        validate(&puzzle, Some(&old))?;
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
