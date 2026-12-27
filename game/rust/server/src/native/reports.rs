//! Local issue inbox. Keep the receipt, rate limit, recording reference
//! and report in one transaction. Queue any notification before commit.
mod position;

// Shared by the inbox and the role-checked board reader. Both supply a
// stored report position (d) and its authoritative native match (n).
pub(super) const PINNED_FORK: &str = include_str!("reports/pinned.sql");

use super::{
    Identity, Update,
    commands::{Error, Result, identifier},
    now, plain,
};
use crate::native::spans::Span;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_postgres::{GenericClient, Transaction};

const INVALID: &str = "Invalid request";
const PAGES: &[&str] = &[
    "home",
    "camp",
    "practice",
    "heist",
    "puzzles",
    "lobby",
    "deck",
    "archive",
    "profile",
    "table",
    "replay",
    "spectator",
    "file",
    "admin",
];

pub(super) fn handles(op: &str) -> bool {
    matches!(op, "reportBug" | "adminDirectory" | "adminCloseReport")
}

// The dispatcher also calls this before serving an old close receipt and
// after leaving a read snapshot. A role advertised at hello can be revoked.
pub(super) async fn is_admin(
    db: &(impl GenericClient + Sync),
    owner: &str,
) -> std::result::Result<bool, tokio_postgres::Error> {
    Ok(db
        .query_opt("SELECT FROM admin_accounts WHERE owner=$1", &[&owner])
        .await?
        .is_some())
}

pub(super) async fn require_admin(db: &(impl GenericClient + Sync), who: &Identity) -> Result<()> {
    if who.user.is_none() || !is_admin(db, &who.owner).await? {
        return Err("Admin access required.".into());
    }
    Ok(())
}

pub(super) async fn handle(
    tx: &Transaction<'_>,
    who: &Identity,
    op: &str,
    p: &Value,
    hello: &Value,
) -> Result<Update> {
    let value = match op {
        "reportBug" => submit(tx, &who.owner, p, hello).await?,
        "adminDirectory" => {
            require_admin(tx, who).await?;
            super::admin::directory(tx, p).await?
        }
        "adminCloseReport" => {
            // Membership was checked before the receipt lookup.
            let id = identifier(&p["report"]).ok_or(INVALID)?;
            let row = tx
                .query_opt(
                    "UPDATE admin_reports SET resolved_at=coalesce(resolved_at,now())
                 WHERE id=$1 RETURNING floor(extract(epoch FROM resolved_at)*1000)::bigint",
                    &[&id],
                )
                .await?
                .ok_or("This report is unavailable.")?;
            row.try_get::<_, i64>(0)?.into()
        }
        _ => return Err(INVALID.into()),
    };
    Ok(Update {
        value,
        ..Update::default()
    })
}

pub(super) fn index(value: &Value) -> Result<i64> {
    value
        .as_f64()
        .filter(|n| n.fract() == 0. && (0.0..=9_007_199_254_740_991.).contains(n))
        .map(|n| n as i64)
        .ok_or_else(|| INVALID.into())
}

pub(super) fn trim(s: &str) -> &str {
    // ECMAScript whitespace includes the BOM and excludes NEXT LINE.
    s.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
}

pub(super) fn reporter(owner: &str) -> String {
    format!("{:x}", Sha256::digest(format!("bug-report:{owner}")))
}

async fn submit(tx: &Transaction<'_>, owner: &str, p: &Value, hello: &Value) -> Result<Value> {
    let page = p["page"]
        .as_str()
        .filter(|s| PAGES.contains(s))
        .ok_or(INVALID)?;
    let width = index(&p["width"])?;
    let height = index(&p["height"])?;
    if !(1..=32768).contains(&width) || !(1..=32768).contains(&height) {
        return Err(INVALID.into());
    }
    let mut context = json!({"page":page,"width":width,"height":height,
        "version":hello["hello"],"release":hello["release"]["live"]["number"]});
    if let Some(value) = p.get("build") {
        let hash = value
            .as_str()
            .filter(|s| s.len() == 64 && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')))
            .ok_or(INVALID)?;
        context["build"] = hash.into();
    }
    let description = trim(p["description"].as_str().ok_or(INVALID)?)
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    if description.is_empty() || description.encode_utf16().count() > 3000 {
        return Err("Enter a description of 1 to 3000 characters.".into());
    }
    if !plain(&description, 3000, true) {
        return Err("The description contains unsupported characters. Try typing it again.".into());
    }

    let reporter = reporter(owner);
    Span::LOCK.run(tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':bug-report'),hashtext($1))",
        &[&reporter],
    ))
    .await?;
    let count:i64 = tx.query_one(
        "SELECT count(reporter) FROM bug_reports WHERE reporter=$1 AND created_at>now()-interval '24 hours'",
        &[&reporter],
    ).await?.try_get(0)?;
    if count >= 10 {
        return Err("You can send up to 10 reports in 24 hours. Please try again later.".into());
    }
    if let Some(pos) = p.get("position") {
        context["position"] = position::reference(tx, owner, page, pos).await?;
    }
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|_| Error::internal())?;
    let id = format!("TS-{:016X}", u64::from_be_bytes(bytes));
    tx.execute(
        "INSERT INTO bug_reports(id,reporter,description,context) VALUES($1,$2,$3,$4)",
        &[&id, &reporter, &description, &context],
    )
    .await?;
    super::account::mail::reports::queue(tx, &id, owner).await?;
    Ok(id.into())
}
