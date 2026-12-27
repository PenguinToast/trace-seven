//! An archived link grants one view of the original completed branch. Keep
//! the mutable grant separate so revocation never changes signed evidence.
use super::super::{Identity, links};
use super::{
    ARCHIVE, Access, Projection, Result, Transaction, UNAVAILABLE, available, database, live_side,
    now, owned, read_branch, recording, recordings,
};
use serde_json::Value;
use tokio_postgres::{Row, types::Json};

fn grants(row: &Row, data: &Value) -> Result<Value> {
    // An empty branch after revocation is authoritative. Only a SQL NULL
    // means nobody has changed the original links since the conversion.
    let saved: Option<Json<Value>> = row.try_get("replay_links").map_err(database)?;
    Ok(saved
        .map(|v| v.0)
        .unwrap_or_else(|| data["replayLinks"].clone()))
}

pub(in super::super) async fn linked(
    tx: &Transaction<'_>,
    signed_in: bool,
    id: &str,
    key: &str,
    p: &Value,
) -> Result<Value> {
    let row = tx.query_opt(
        "SELECT id,c,r,data,replay_links,(m.summary).finished AS finished,(m.summary).pruned AS pruned
         FROM archived_matches m WHERE id=$1 AND (m.summary).finished AND NOT (m.summary).pruned
         AND NOT EXISTS (SELECT FROM native_matches WHERE id=m.id)",
        &[&id],
    ).await.map_err(database)?.ok_or(links::CLOSED)?;
    let data: &str = row.try_get("data").map_err(database)?;
    let saved: Value = serde_json::from_str(data).map_err(|_| links::CLOSED)?;
    let grants = grants(&row, &saved)?;
    let actor = links::publisher(&grants, key)?;
    let owner = saved["seats"][actor.name()]["owner"]
        .as_str()
        .ok_or(links::CLOSED)?;
    let record = recording(&row, owner, now() as i64)?.ok_or(links::CLOSED)?;
    if record.brief["level"] == crate::native::neural::LEVEL
        || live_side(record.consent.actor()) != actor
        || grants["branch"] != record.brief["branch"]
    {
        return Err(links::CLOSED.into());
    }
    available(&record.brief).map_err(|_| links::CLOSED)?;
    let (view, mut request) = links::request(
        Access::archived(&record),
        &grants[actor.name()],
        signed_in,
        p,
    )?;
    request["match"] = id.into();
    // read_branch authenticates the sealed document and retained frames.
    read_branch(
        tx,
        &request,
        record.brief,
        serde_json::from_str(data).map_err(|_| ARCHIVE)?,
        "replay",
        Projection { actor, view },
    )
    .await
}

pub(in super::super) async fn manage(
    tx: &Transaction<'_>,
    who: &Identity,
    op: &str,
    id: &str,
    p: &Value,
) -> Result<Value> {
    if op == "setReplayLink" {
        tx.query_opt(
            "SELECT FROM native_archives WHERE kind='match' AND id=$1 AND (c=$2 OR r=$2) FOR UPDATE",
            &[&id, &who.owner],
        ).await.map_err(database)?.ok_or(UNAVAILABLE)?;
    }
    let (row, record) = owned(tx, &who.owner, id).await?;
    let side = live_side(record.consent.actor());
    let data: &str = row.try_get("data").map_err(database)?;
    let saved: Value = serde_json::from_str(data).map_err(|_| ARCHIVE)?;
    if record.brief["level"] == crate::native::neural::LEVEL
        || record.brief["winner"].is_null()
        || (saved["seats"][side.name()]["account"] == true) != who.user.is_some()
    {
        return Err(UNAVAILABLE.into());
    }
    available(&record.brief)?;
    recordings::authenticate_match(tx, id)
        .await
        .map_err(|_| ARCHIVE)?;
    available(&record.brief)?;
    let branch = record.brief["branch"].as_i64().ok_or(ARCHIVE)?;
    let mut grants = grants(&row, &saved)?;
    if op == "replayLink" {
        return Ok(links::current(&grants, branch, side, p)?.clone());
    }
    let value = links::change(
        &mut grants,
        branch,
        side,
        p,
        Access::archived(&record),
        !saved["rewind"].is_null(),
    )?;
    if tx
        .execute(
            "UPDATE native_archives SET replay_links=$2 WHERE kind='match' AND id=$1
         AND NOT EXISTS (SELECT FROM native_matches WHERE id=$1)",
            &[&id, &Json(grants)],
        )
        .await
        .map_err(database)?
        != 1
    {
        return Err(UNAVAILABLE.into());
    }
    Ok(value)
}
