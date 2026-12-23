//! Resolve a reference against the head the player actually saw. Rewinds
//! may have moved the live head since the player opened the form.
use super::{INVALID, Result, identifier, index, now};
use crate::native::matches;
use crate::native::spans::Span;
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
    let row = Span::LOCK
        .run(tx.query_opt(
            "SELECT c,r,data FROM matches WHERE id=$1 AND (c=$2 OR r=$2)
         AND NOT EXISTS(SELECT FROM native_matches WHERE id=$1)
         AND coalesce((summary).guest_expires>$3,true)
         AND coalesce((summary).open_expires>$3,true)
         AND coalesce((summary).replay_expires>$3,true)
         AND NOT (summary).pruned FOR UPDATE",
            &[&id, &owner, &at],
        ))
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

struct Step {
    rev: i32,
    retained: bool,
}

async fn branch(tx: &Transaction<'_>, id: &str, mut head: i32) -> Result<Vec<Step>> {
    let sql = "SELECT rev,parent,octet_length(frame)>0 FROM steps
        WHERE id=$1 AND rev<=$2 ORDER BY rev DESC";
    let rows = tx.query(sql, &[&id, &head]).await?;
    let mut path = Vec::new();
    for row in rows {
        let rev = row.try_get(0)?;
        if rev == head {
            path.push(Step {
                rev,
                retained: row.try_get(2)?,
            });
            head = row.try_get(1)?;
        }
    }
    path.reverse();
    Ok(path)
}

// Portable playback omits legacy timing controls. Decode the envelope in
// bounded batches and never reconstruct either player's board.
async fn portable(
    tx: &Transaction<'_>,
    id: &str,
    path: &[Step],
    mut cursor: usize,
) -> Result<usize> {
    if cursor >= path.len() || path[0].rev != 0 || !path[0].retained {
        return Err(UNAVAILABLE.into());
    }
    if cursor == 0 {
        return Ok(0);
    }
    for (i, chunk) in path[1..].chunks(32).enumerate() {
        let revisions: Vec<_> = chunk.iter().map(|step| step.rev).collect();
        let rows = tx
            .query(
                "SELECT rev,frame FROM steps WHERE id=$1 AND rev=ANY($2) ORDER BY rev",
                &[&id, &revisions],
            )
            .await?;
        let (selected, left) = tokio::task::spawn_blocking(move || -> Result<_> {
            if rows.len() != revisions.len() {
                return Err(UNAVAILABLE.into());
            }
            for (j, row) in rows.iter().enumerate() {
                if row.try_get::<_, i32>(0)? != revisions[j] {
                    return Err(UNAVAILABLE.into());
                }
                let preference =
                    trace7_archive::is_preference(row.try_get(1)?).map_err(|_| UNAVAILABLE)?;
                if !preference {
                    cursor -= 1;
                    if cursor == 0 {
                        return Ok((Some(i * 32 + j + 1), 0));
                    }
                }
            }
            Ok((None, cursor))
        })
        .await
        .map_err(|_| UNAVAILABLE)??;
        if let Some(target) = selected {
            return Ok(target);
        }
        cursor = left;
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
    let path = branch(tx, id, i32::try_from(step).map_err(|_| UNAVAILABLE)?).await?;
    let head = path.last().ok_or(UNAVAILABLE)?;
    let target = match cursor {
        None => head,
        Some(n) => {
            let n = usize::try_from(n).map_err(|_| UNAVAILABLE)?;
            let i = if format == Some(3) {
                portable(tx, id, &path, n).await?
            } else {
                n
            };
            path.get(i).ok_or(UNAVAILABLE)?
        }
    };
    // Native checkpoints already survive every rewind. Older stores prune
    // abandoned frames unless marked in the original reported column.
    if target.retained {
        let through = if head.retained { head.rev } else { target.rev };
        let ids: Vec<_> = path
            .iter()
            .filter(|s| s.rev <= through)
            .map(|s| s.rev)
            .collect();
        tx.execute(
            "UPDATE steps SET reported=true WHERE id=$1 AND rev=ANY($2) AND reported IS NOT TRUE",
            &[&id, &ids],
        )
        .await?;
    }
    context["side"] = side.into();
    context["revision"] = target.rev.into();
    Ok(context)
}
