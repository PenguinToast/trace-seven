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

    // Called under the match row lock. Compare against the grant observed
    // by the sharing dialog before rotating, publishing or revoking a key.
    fn set_link(&mut self, side: Side, p: &Value, access: Access) -> Result<Value> {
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
        access
            .link(&p["perspective"])
            .map_err(|_| "You can only link your own view of this match.")?;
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
            self.replay_revealed = true;
        }
        Ok(link)
    }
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
    let view = m
        .recording_access(tx, side)
        .await?
        .link(&grant["perspective"])
        .map_err(|_| CLOSED)?;
    if !signed_in && grant["guests"] != true {
        return Err("Sign in to watch this replay.".into());
    }
    // Only the format negotiation is shared. In particular stats requested
    // by a seated owner never become part of the linked recording.
    let mut request = json!({"perspective":view.name()});
    for key in ["formatVersion", "compression", "legacyMove"] {
        if let Some(v) = p.get(key) {
            request[key] = v.clone();
        }
    }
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
    let mut m = Match::load(tx, id, &who.owner, op == "setReplayLink").await?;
    let side = m.player(&who.owner, who.user.is_some())?;
    let current = m.replay_link(side, &p["branch"])?;
    if op == "replayLink" {
        return Ok(reply(current.clone()));
    }
    let already = m.replay_revealed;
    let access = m.recording_access(tx, side).await?;
    let value = m.set_link(side, p, access)?;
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
