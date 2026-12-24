//! Resolve a reference against the head the player actually saw. Rewinds
//! may have moved the live head since the player opened the form.
use super::{INVALID, Result, identifier, index, now};
use crate::native::spans::Span;
use crate::native::{matches, recordings};
use serde_json::{Value, json};
use tokio_postgres::Transaction;

const UNAVAILABLE: &str = "This position is unavailable. Remove the match reference and try again.";

enum Record {
    Native(Box<matches::Match>),
    Archive(trace7_database::Recording),
}

async fn seat(tx: &Transaction<'_>, id: &str, owner: &str) -> Result<Record> {
    let at = now() as i64;
    if let Some(row) = Span::LOCK.run(tx.query_opt(
        "SELECT data FROM native_matches WHERE id=$1 AND owners @> ARRAY[$2::text]
         AND coalesce((data->>'guestExpiresAt')::bigint>$3,true)
         AND CASE WHEN data->>'winner' IS NULL THEN coalesce((data->>'openExpiresAt')::bigint>$3,true)
           ELSE coalesce((data->>'replayExpiresAt')::bigint>$3,true)
            AND data->>'replayExpired' IS DISTINCT FROM 'true' END FOR UPDATE", &[&id,&owner,&at],
    )).await? {
        let tokio_postgres::types::Json(game): tokio_postgres::types::Json<Box<matches::Match>> = row.try_get(0)?;
        if game.id != id { return Err(UNAVAILABLE.into()); }
        return Ok(Record::Native(game));
    }
    // Archives are immutable. Verify the owner's effective seat and never
    // permit an expired or unauthorized native game to fall through.
    let row = tx
        .query_opt(
            "SELECT c,r,data FROM archived_matches WHERE id=$1 AND (c=$2 OR r=$2)
         AND ((summary).kind='solo' OR EXISTS (SELECT FROM accounts WHERE owner=$2))
         AND NOT EXISTS(SELECT FROM native_matches WHERE id=$1)
         AND coalesce((summary).guest_expires>$3,true)
         AND coalesce((summary).open_expires>$3,true)
         AND coalesce((summary).replay_expires>$3,true)
         AND NOT (summary).pruned",
            &[&id, &owner, &at],
        )
        .await?
        .ok_or(UNAVAILABLE)?;
    let recording = trace7_database::recording(
        row.try_get(2)?,
        id,
        row.try_get(0)?,
        row.try_get(1)?,
        owner,
        at,
    )
    .ok_or(UNAVAILABLE)?;
    if recording.brief["replayExpired"] == true || recording.brief["openExpired"] == true {
        return Err(UNAVAILABLE.into());
    }
    Ok(Record::Archive(recording))
}

// Portable playback hides timing controls. A removed tail still has a
// parent pointer, but cannot supply a missing move or preference.
fn archive_cursor(
    path: &[recordings::Frame],
    cursor: Option<usize>,
    portable: bool,
) -> Result<i32> {
    let Some(mut cursor) = cursor else {
        return Ok(path.last().ok_or(UNAVAILABLE)?.rev);
    };
    if !portable {
        return Ok(path.get(cursor).ok_or(UNAVAILABLE)?.rev);
    }
    if cursor >= path.len() || path[0].bytes.is_empty() {
        return Err(UNAVAILABLE.into());
    }
    if cursor == 0 {
        return Ok(path[0].rev);
    }
    for frame in &path[1..] {
        if !trace7_archive::is_preference(&frame.bytes).map_err(|_| UNAVAILABLE)? {
            cursor -= 1;
            if cursor == 0 {
                return Ok(frame.rev);
            }
        }
    }
    Err(UNAVAILABLE.into())
}

pub(super) async fn reference(
    tx: &Transaction<'_>,
    owner: &str,
    page: &str,
    pos: &Value,
) -> Result<Value> {
    if !matches!(page, "table" | "replay") || !pos.is_object() {
        return Err(INVALID.into());
    }
    let id = identifier(&pos["match"]).ok_or(INVALID)?;
    let captured = index(&pos["branch"])?;
    let step = index(&pos["step"])?;
    let perspective = pos["perspective"]
        .as_str()
        .filter(|s| matches!(*s, "corp" | "runner" | "omni"))
        .ok_or(INVALID)?;
    let cursor = pos.get("move").map(index).transpose()?;
    let format = pos.get("formatVersion").map(index).transpose()?;
    if cursor.is_some() && page != "replay"
        || format.is_some() && (format != Some(3) || cursor.is_none())
    {
        return Err(INVALID.into());
    }

    let mut context = json!({"match":id,"branch":captured,"step":step,"perspective":perspective});
    if let Some(n) = cursor {
        context["move"] = n.into();
    }
    if let Some(version) = format {
        context["formatVersion"] = version.into();
    }

    let recording = match seat(tx, id, owner).await? {
        Record::Native(game) => {
            let side = game
                .report_seat(tx, owner, &pos["perspective"], page == "replay")
                .await
                .map_err(|_| UNAVAILABLE)?;
            let (head, revision) = game
                .report_cursor(
                    tx,
                    i32::try_from(captured).map_err(|_| UNAVAILABLE)?,
                    i32::try_from(step).map_err(|_| UNAVAILABLE)?,
                    cursor
                        .map(usize::try_from)
                        .transpose()
                        .map_err(|_| UNAVAILABLE)?,
                    format == Some(3),
                )
                .await
                .map_err(|_| UNAVAILABLE)?;
            context["step"] = head.into();
            context["side"] = side.name().into();
            context["revision"] = revision.into();
            return Ok(context);
        }
        Record::Archive(recording) => recording,
    };

    let side = recording.consent.actor().name();
    let granted =
        page == "replay" && matches::archive_report_allowed(&recording, &pos["perspective"]);
    let brief = &recording.brief;
    if captured > brief["branch"].as_i64().ok_or(UNAVAILABLE)?
        || step > brief["revision"].as_i64().ok_or(UNAVAILABLE)?
        || (perspective != side && !granted)
    {
        return Err(UNAVAILABLE.into());
    }
    // The report itself pins its cursor. Never change the authenticated
    // archive or reconstruct a board from the caller's submitted position.
    let row = recordings::retained(tx, id).await?.ok_or(UNAVAILABLE)?;
    let id = id.to_owned();
    let rewound = captured < brief["branch"].as_i64().ok_or(UNAVAILABLE)?;
    let (retained, revision) = tokio::task::spawn_blocking(move || -> Result<(i32, i32)> {
        let head = i32::try_from(step).map_err(|_| UNAVAILABLE)?;
        let path = recordings::shared_branch(row, &id, head).map_err(|_| UNAVAILABLE)?;
        let cursor = cursor
            .map(usize::try_from)
            .transpose()
            .map_err(|_| UNAVAILABLE)?;
        let retained = path.last().ok_or(UNAVAILABLE)?.rev;
        if head != retained && (!rewound || cursor.is_none()) {
            return Err(UNAVAILABLE.into());
        }
        Ok((retained, archive_cursor(&path, cursor, format == Some(3))?))
    })
    .await
    .map_err(|_| UNAVAILABLE)??;
    let at = now();
    let deadline = if brief["winner"].is_null() {
        "openExpiresAt"
    } else {
        "replayExpiresAt"
    };
    if ["guestExpiresAt", deadline]
        .iter()
        .any(|&key| brief[key].as_u64().is_some_and(|end| end <= at))
    {
        return Err(UNAVAILABLE.into());
    }
    context["step"] = retained.into();
    context["side"] = side.into();
    context["revision"] = revision.into();
    Ok(context)
}
