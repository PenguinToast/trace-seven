//! A link grants one perspective on one completed branch. The viewer's
//! identity, seat, or request fields can never extend that grant.
use super::{
    Identity, Match, Result, SIDES, Side, Transaction, UNAVAILABLE, Update, grants::Access, random,
    reply, store::database,
};
use crate::native::commands::identifier;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio_postgres::types::Json;

pub(in crate::native) const CHANGED: &str =
    "The replay link changed. Reopen sharing to see the current link.";
pub(super) const CLOSED: &str = "This replay link is unavailable.";

/// Retry receipts contain a digest only. Use a fixed field order, since the
/// database may have reordered the original object on the round trip.
pub(in crate::native) fn receipt(link: &Value) -> Value {
    let fields = json!([link["key"], link["perspective"], link["guests"]]);
    Value::String(format!("{:x}", Sha256::digest(fields.to_string())))
}

// A published grant belongs to one branch. Both stores compare the key
// from the dialog under the row lock, including when removing the last key.
pub(super) fn current<'a>(
    links: &'a Value,
    branch: i64,
    side: Side,
    p: &Value,
) -> Result<&'a Value> {
    if p["branch"] != branch {
        return Err("The match was rewound. Reopen the result.".into());
    }
    Ok(if links["branch"] == branch {
        &links[side.name()]
    } else {
        &Value::Null
    })
}

pub(super) fn change(
    links: &mut Value,
    branch: i64,
    side: Side,
    p: &Value,
    access: Access,
    rewinding: bool,
) -> Result<Value> {
    let old = current(links, branch, side, p)?;
    if p.get("key") != Some(&old["key"]) {
        return Err(CHANGED.into());
    }
    if p["revoke"] == true {
        if old.is_null() {
            return Err(CHANGED.into());
        }
        links.as_object_mut().ok_or(CHANGED)?.remove(side.name());
        return Ok(Value::Null);
    }
    if rewinding {
        return Err("Resolve the pending rewind first".into());
    }
    let Some(perspective @ ("corp" | "runner" | "omni")) = p["perspective"].as_str() else {
        return Err("Invalid request".into());
    };
    if p.get("revoke").is_some() || !p["guests"].is_boolean() {
        return Err("Invalid request".into());
    }
    access
        .link(&p["perspective"])
        .map_err(|_| "You can only link your own view of this match.")?;
    if old["perspective"] == perspective && old["guests"] == p["guests"] {
        return Ok(old.clone());
    }
    let link = json!({"key":random::<18>()?,"perspective":perspective,"guests":p["guests"]});
    if links["branch"] != branch {
        *links = json!({"branch":branch});
    }
    links[side.name()] = link.clone();
    Ok(link)
}

pub(super) fn publisher(grants: &Value, key: &str) -> Result<Side> {
    SIDES
        .into_iter()
        .find(|s| {
            identifier(&grants[s.name()]["key"])
                .is_some_and(|k| bool::from(k.as_bytes().ct_eq(key.as_bytes())))
        })
        .ok_or_else(|| CLOSED.into())
}

// Only format negotiation comes from a recipient. Never transfer the owner's
// stats, or allow a seated viewer to expand the link's perspective.
pub(super) fn request(
    access: Access,
    grant: &Value,
    signed_in: bool,
    p: &Value,
) -> Result<(super::grants::View, Value)> {
    let view = access.link(&grant["perspective"]).map_err(|_| CLOSED)?;
    if !signed_in && grant["guests"] != true {
        return Err("Sign in to watch this replay.".into());
    }
    let mut request = json!({"perspective":view.name()});
    for key in ["formatVersion", "compression", "legacyMove"] {
        if let Some(v) = p.get(key) {
            request[key] = v.clone();
        }
    }
    Ok((view, request))
}

/// Minted only after validating the branch's link, consent and guest scope.
pub(super) struct Linked<'a>(&'a Match, Side, super::grants::View);
impl<'a> Linked<'a> {
    pub(super) fn parts(self) -> (&'a Match, Side, super::grants::View) {
        (self.0, self.1, self.2)
    }
}

async fn linked(tx: &Transaction<'_>, signed_in: bool, id: &str, p: &Value) -> Result<Value> {
    let key = identifier(&p["key"]).ok_or(CLOSED)?;
    let Some(row) = tx
        .query_opt("SELECT data FROM native_matches WHERE id=$1", &[&id])
        .await
        .map_err(database)?
    else {
        return super::legacy::sharing::linked(tx, signed_in, id, key, p).await;
    };
    let Json(m): Json<Match> = row.try_get(0).map_err(database)?;
    let grants = m.option("replayLinks");
    if m.neural()
        || m.id != id
        || m.winner.is_none()
        || grants["branch"] != m.branch
        || m.check_recording().is_err()
    {
        return Err(CLOSED.into());
    }
    let side = publisher(grants, key)?;
    let (view, request) = request(
        m.recording_access(tx, side).await?,
        &grants[side.name()],
        signed_in,
        p,
    )?;
    Linked(&m, side, view).replay(tx, &request).await
}

pub(super) async fn handle(
    tx: &Transaction<'_>,
    who: &Identity,
    op: &str,
    p: &Value,
) -> Result<Update> {
    let id = identifier(&p["match"]).ok_or(UNAVAILABLE)?;
    if op == "linkedReplay" {
        return linked(tx, who.user.is_some(), id, p).await.map(reply);
    }
    // A live copy, including a pruned or unauthorized one, always wins.
    if tx
        .query_opt("SELECT FROM native_matches WHERE id=$1", &[&id])
        .await
        .map_err(database)?
        .is_none()
    {
        return super::legacy::sharing::manage(tx, who, op, id, p)
            .await
            .map(reply);
    }
    let mut m = Match::load(tx, id, &who.owner, op == "setReplayLink").await?;
    if m.neural() {
        return Err(UNAVAILABLE.into());
    }
    let side = m.player(&who.owner, who.user.is_some())?;
    if m.winner.is_none() {
        return Err("Complete the match first".into());
    }
    let current = current(m.option("replayLinks"), m.branch.into(), side, p)?;
    if op == "replayLink" {
        return Ok(reply(current.clone()));
    }
    let already = m.replay_revealed;
    let access = m.recording_access(tx, side).await?;
    let links = m.settings.entry("replayLinks").or_insert(Value::Null);
    let value = change(links, m.branch.into(), side, p, access, m.rewind.is_some())?;
    // Sharing a private view closes uninformed multiplayer rewinds even
    // when the link is later revoked.
    if !value.is_null() && m.option("room").is_string() {
        m.replay_revealed = true;
    }
    let (game, point) = m.position(tx, m.head).await?;
    m.check_recording()?;
    m.persist(tx).await?;
    let mut update = m.publish(&game, &point, value, false)?;
    if already == m.replay_revealed {
        update.private = true;
        update.notifications.retain(|n| matches!(n, crate::native::delivery::Notice::Seat(seat) if seat.accepts(&who.owner, who.user.is_some())));
    }
    Ok(update)
}
