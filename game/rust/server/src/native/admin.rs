//! Private, paged admin views. All reads use the command's authorized
//! repeatable-read snapshot, with membership rechecked before delivery.
use super::{
    commands::Result,
    now, plain,
    reports::{index, trim},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use tokio_postgres::{Row, Transaction};

// Public requests only. The socket's follow-up read is internal.
pub(super) fn reads_board(op: &str) -> bool {
    matches!(op, "adminSpectate" | "adminLog" | "adminReplay")
}

/// A board reader can only be entered through the membership check below.
pub(super) struct BoardAccess(());
#[cfg(test)]
impl BoardAccess {
    pub(super) fn for_test() -> Self {
        Self(())
    }
}

/// All reads share this gate, including each server-initiated refresh.
pub(super) async fn board(
    tx: &Transaction<'_>,
    who: &super::Identity,
    following: Option<&Value>,
    op: &str,
    p: &Value,
) -> Result<super::Update> {
    super::reports::require_admin(tx, who).await?;
    if matches!(op, "adminLog" | "adminUpdate")
        && !following.is_some_and(|s| s["admin"] == true && s["match"] == p["match"])
    {
        return Err("Open the live board first".into());
    }
    super::matches::spectator::read_admin(tx, op, p, BoardAccess(()))
        .await
        .map_err(super::commands::Error::Message)
}

const INVALID: &str = "Invalid request";
const PAGE: i32 = 20;
const RECENT_MS: i64 = 15 * 60_000;

// Count all eligible games separately from hits: individual player headers
// keep the unfiltered game count, even on pages with no search results.
const PAGINATION: &str = "
    counts AS (
      SELECT count(*) AS available, count(*) FILTER (WHERE hit)::int AS total FROM candidates
    ), bounds AS (
      SELECT *,least($1::int,greatest(0,(total-1)/{size})) AS page FROM counts
    ), chosen AS (
      SELECT * FROM candidates p WHERE hit ORDER BY {order}
      LIMIT {size} OFFSET (SELECT page::bigint * {size} FROM bounds)
    )";

fn user_id(owner: &str) -> String {
    format!("{:x}", Sha256::digest(format!("admin-user:{owner}")))
}

fn account(row: &Row) -> Result<Value> {
    let owner = row
        .try_get::<_, Option<&str>>("owner")?
        .ok_or("This account is unavailable.")?;
    Ok(json!({
        "id":user_id(owner), "name":row.try_get::<_,&str>("username")?,
        "role":if row.try_get::<_,bool>("admin")? {"admin"} else {"player"},
        "created":row.try_get::<_,i64>("created")?, "games":row.try_get::<_,i64>("games")?,
    }))
}

fn game(row: &Row, present: &HashSet<&str>) -> Result<Option<Value>> {
    let Some(mut game) = row.try_get::<_, Option<Value>>("game")? else {
        return Ok(None);
    };
    let corp = row.try_get::<_, Option<&str>>("corp")?;
    let runner = row.try_get::<_, Option<&str>>("runner")?;
    if let Some(owner) = corp {
        game["corpId"] = user_id(owner).into();
    }
    if let Some(owner) = runner {
        game["runnerId"] = user_id(owner).into();
    }
    if game["winner"].is_null() && (corp.is_some() || runner.is_some()) {
        let online = usize::from(corp.is_some_and(|o| present.contains(o)))
            + usize::from(corp != runner && runner.is_some_and(|o| present.contains(o)));
        game["online"] = online.into();
    }
    Ok(Some(game))
}

fn report(row: &Row) -> Result<Value> {
    let mut report: Value = row.try_get("report")?;
    if let Some(position) = report["context"]["position"].as_object_mut() {
        position.insert("status".into(), row.try_get::<_, &str>("status")?.into());
        position.insert(
            "recorded".into(),
            row.try_get::<_, bool>("recorded")?.into(),
        );
    }
    Ok(report)
}

// Distinguish an omitted optional field from an explicit null or wrong type.
fn text<'a>(p: &'a Value, k: &str) -> Result<Option<&'a str>> {
    Ok(p.get(k).map(|v| v.as_str().ok_or(INVALID)).transpose()?)
}
fn flag(p: &Value, k: &str, allowed: bool) -> Result<bool> {
    match p.get(k) {
        None => Ok(false),
        Some(v) if allowed => v.as_bool().ok_or_else(|| INVALID.into()),
        _ => Err(INVALID.into()),
    }
}

pub(super) async fn directory(tx: &Transaction<'_>, p: &Value) -> Result<Value> {
    let section = p["section"].as_str().ok_or(INVALID)?;
    let kind = text(p, "kind")?.unwrap_or("");
    let games = matches!(section, "live" | "replays");
    let template = match (section, kind) {
        ("reports", "" | "match" | "general") => include_str!("reports/directory.sql"),
        ("users", "" | "admin" | "player") => include_str!("admin/users.sql"),
        ("live" | "replays", "" | "public" | "private" | "solo") => include_str!("admin/games.sql"),
        _ => return Err(INVALID.into()),
    };
    let order = match text(p, "sort")?.unwrap_or(if section == "live" {
        "activity"
    } else {
        "newest"
    }) {
        "newest" => "p.at DESC,p.id DESC",
        "oldest" => "p.at,p.id",
        "activity" if games => "p.activity DESC,p.at DESC,p.id DESC",
        "name" if section == "users" => "p.name,p.id",
        _ => return Err(INVALID.into()),
    };
    let outcome = match text(p, "outcome")? {
        None if section == "live" => Some("live"),
        None => None,
        Some(v @ ("live" | "finished")) if section == "replays" => Some(v),
        _ => return Err(INVALID.into()),
    };
    let user = text(p, "user")?;
    if user.is_some_and(|s| {
        !games || s.len() != 64 || !s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
    }) {
        return Err(INVALID.into());
    }
    let query = trim(
        p["query"]
            .as_str()
            .filter(|s| plain(s, 120, false))
            .ok_or(INVALID)?,
    );
    let page = i32::try_from(index(&p["page"])?).map_err(|_| INVALID)?;
    let at = now() as i64;
    let cutoff = p.get("asOf").map(index).transpose()?.unwrap_or(at).min(at);
    let closed = flag(p, "closed", section == "reports")?;
    let recent = flag(p, "recent", section == "live")?.then_some(at - RECENT_MS);
    let sql = template
        .replace("{pagination}", PAGINATION)
        .replace("{pinned_fork}", super::reports::PINNED_FORK)
        .replace("{size}", &PAGE.to_string())
        .replace("{order}", order);
    let rows = match section {
        "reports" => {
            tx.query(&sql, &[&page, &query, &closed, &(cutoff + 1), &kind, &at])
                .await?
        }
        "users" => {
            tx.query(&sql, &[&page, &query, &(cutoff + 1), &cutoff, &at, &kind])
                .await?
        }
        _ => {
            tx.query(
                &sql,
                &[&page, &user, &outcome, &query, &cutoff, &at, &kind, &recent],
            )
            .await?
        }
    };
    let mut result =
        json!({"asOf":cutoff,"users":[],"games":[],"reports":[],"page":0,"total":0,"more":false});
    if let Some(first) = rows.first() {
        let page = first.try_get::<_, i32>("page")?;
        let total = first.try_get::<_, i32>("total")?;
        result["page"] = page.into();
        result["total"] = total.into();
        result["more"] = ((i64::from(page) + 1) * i64::from(PAGE) < i64::from(total)).into();
        if user.is_some() {
            result["account"] = account(first)?;
        }
    }
    let mut owners = Vec::new();
    if games {
        for row in &rows {
            owners.extend(row.try_get::<_, Option<&str>>("corp")?);
            owners.extend(row.try_get::<_, Option<&str>>("runner")?);
        }
    }
    let present = super::cluster::present(tx, &owners).await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in &rows {
        match section {
            "reports" => items.push(report(row)?),
            "users" => items.push(account(row)?),
            _ => items.extend(game(row, &present)?),
        }
    }
    result[if games { "games" } else { section }] = items.into();
    Ok(result)
}

#[cfg(test)]
mod tests;
