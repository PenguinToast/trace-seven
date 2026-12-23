//! A link grants one perspective on one completed branch. The viewer's
//! identity, seat, or request fields can never extend that grant.
use super::{
    Identity, Match, Result, SIDES, Side, Transaction, UNAVAILABLE, Update, random, reply,
    store::database,
};
use crate::native::commands::identifier;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio_postgres::types::Json;

pub(in crate::native) const CHANGED: &str =
    "The replay link changed. Reopen sharing to see the current link.";
const CLOSED: &str = "This replay link is unavailable.";

/// Retry receipts contain a digest only. Use a fixed field order, since the
/// database may have reordered the original object on the round trip.
pub(in crate::native) fn receipt(link: &Value) -> Value {
    let fields = json!([link["key"], link["perspective"], link["guests"]]);
    Value::String(format!("{:x}", Sha256::digest(fields.to_string())))
}

impl Match {
    fn replay_link(&self, side: Side, branch: &Value) -> Result<&Value> {
        if self.winner.is_none() {
            return Err("Complete the match first".into());
        }
        if *branch != self.branch {
            return Err("The match was rewound. Reopen the result.".into());
        }
        let links = self.option("replayLinks");
        Ok(if links["branch"] == self.branch {
            &links[side.name()]
        } else {
            &Value::Null
        })
    }

    fn link_allowed(&self, side: Side, perspective: &str, shared: bool) -> bool {
        perspective == side.name()
            || (shared && self.option("room").is_null() && self.owner(side.other()) == "AI")
    }

    // Called under the match row lock. Compare against the grant observed
    // by the sharing dialog before rotating, publishing or revoking a key.
    fn set_link(&mut self, side: Side, p: &Value, shared: bool) -> Result<Value> {
        let old = self.replay_link(side, &p["branch"])?;
        if p.get("key") != Some(&old["key"]) {
            return Err(CHANGED.into());
        }
        if p["revoke"] == true {
            if old.is_null() {
                return Err(CHANGED.into());
            }
            self.settings
                .get_mut("replayLinks")
                .and_then(Value::as_object_mut)
                .ok_or(CHANGED)?
                .remove(side.name());
            return Ok(Value::Null);
        }
        if self.rewind.is_some() {
            return Err("Resolve the pending rewind first".into());
        }
        let Some(perspective @ ("corp" | "runner" | "omni")) = p["perspective"].as_str() else {
            return Err("Invalid request".into());
        };
        if p.get("revoke").is_some() || !p["guests"].is_boolean() {
            return Err("Invalid request".into());
        }
        if !self.link_allowed(side, perspective, shared) {
            return Err("You can only link your own view of this match.".into());
        }
        if old["perspective"] == perspective && old["guests"] == p["guests"] {
            return Ok(old.clone());
        }
        let link = json!({"key":random::<18>()?,"perspective":perspective,"guests":p["guests"]});
        let links = self.settings.entry("replayLinks").or_insert(Value::Null);
        if links["branch"] != self.branch {
            *links = json!({"branch":self.branch});
        }
        links[side.name()] = link.clone();
        // An opponent cannot consent to an uninformed rewind once a
        // private recording has been published. Revoking it cannot undo that.
        if self.option("room").is_string() {
            self.settings.insert("replayRevealed".into(), true.into());
        }
        Ok(link)
    }

    async fn shareable(&self, tx: &Transaction<'_>) -> Result<bool> {
        if !self.is_heist() {
            return Ok(self.option("room").is_null());
        }
        let (opening, _) = self.position(tx, 0).await?;
        let mut brief = Value::Null;
        self.add_heist(&mut brief, &opening);
        Ok(brief["shared"] == true)
    }
}

async fn linked(tx: &Transaction<'_>, signed_in: bool, id: &str, p: &Value) -> Result<Value> {
    let key = identifier(&p["key"]).ok_or(CLOSED)?;
    let row = tx
        .query_opt("SELECT data FROM native_matches WHERE id=$1", &[&id])
        .await
        .map_err(database)?
        .ok_or(CLOSED)?;
    let Json(m): Json<Match> = row.try_get(0).map_err(database)?;
    let grants = m.option("replayLinks");
    if m.id != id
        || m.winner.is_none()
        || grants["branch"] != m.branch
        || m.check_recording().is_err()
    {
        return Err(CLOSED.into());
    }
    let side = SIDES
        .into_iter()
        .find(|s| {
            identifier(&grants[s.name()]["key"])
                .is_some_and(|k| bool::from(k.as_bytes().ct_eq(key.as_bytes())))
        })
        .ok_or(CLOSED)?;
    let grant = &grants[side.name()];
    let perspective = grant["perspective"].as_str().ok_or(CLOSED)?;
    if !m.link_allowed(side, perspective, m.shareable(tx).await?) {
        return Err(CLOSED.into());
    }
    if !signed_in && grant["guests"] != true {
        return Err("Sign in to watch this replay.".into());
    }
    // Only the format negotiation is shared. In particular stats requested
    // by a seated owner never become part of the linked recording.
    let mut request = json!({"perspective":perspective});
    for key in ["formatVersion", "compression", "legacyMove"] {
        if let Some(v) = p.get(key) {
            request[key] = v.clone();
        }
    }
    m.history(tx, side, "replay", &request).await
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
    let mut m = Match::load(tx, id, &who.owner, op == "setReplayLink").await?;
    let side = m.seat(&who.owner)?;
    if who.user.is_none() && m.owner(side.other()) != "AI" {
        return Err(UNAVAILABLE.into());
    }
    let current = m.replay_link(side, &p["branch"])?;
    if op == "replayLink" {
        return Ok(reply(current.clone()));
    }
    let already = m.option("replayRevealed") == true;
    let shared = m.shareable(tx).await?;
    let value = m.set_link(side, p, shared)?;
    let (game, point) = m.position(tx, m.head).await?;
    m.check_recording()?;
    m.persist(tx).await?;
    let mut update = m.publish(&game, &point, value, false);
    if already == (m.option("replayRevealed") == true) {
        update.private = true;
        update.notifications.retain(|(id, _)| *id == who.owner);
    }
    Ok(update)
}
