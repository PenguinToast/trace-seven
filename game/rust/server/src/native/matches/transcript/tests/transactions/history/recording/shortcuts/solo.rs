//! Native solo dispatch across independent command connections.
use super::*;
use crate::native::{matches::Match, rooms::deck::opponent};
use tokio_postgres::Client;
use trace7_command::Side;

mod campaign;
mod lessons;
mod pace;
mod skirmish;

fn starter_corp() -> Value {
    let deck = opponent(&json!("starter-corp"), Side::Corp).unwrap();
    json!({"side":"corp","deck":deck,"enemy":"starter-runner","level":1})
}
async fn start(p: &Peer, request: Value) -> Session {
    Session(p.send("solo", request).await.as_str().unwrap().into())
}
async fn rematch(s: &Session, p: &Peer, mut preferences: Value) -> Session {
    preferences["match"] = s.0.clone().into();
    Session(
        p.send("rematch", preferences)
            .await
            .as_str()
            .unwrap()
            .into(),
    )
}
async fn rewind(s: &Session, p: &Peer, to: &Value) {
    let state = s.watch(p).await;
    p.send("rewind", s.stamp(&state, json!({"to":to}))).await;
}
async fn settle(s: &Session, p: &Peer) -> Value {
    for _ in 0..160 {
        let state = s.watch(p).await;
        assert!(state.get("botError").is_none());
        let b = &state["brief"];
        if b["winner"].is_string()
            || state["view"]["decision"] == b["side"]
            || state["opponentSteps"] == "paused"
        {
            return state;
        }
        assert!(
            state.get("instruction").is_none(),
            "exposed a planned bot instruction"
        );
        assert!(
            p.opponent(&s.0, revision(&state) as i32).await,
            "bot stalled at {}",
            state["view"]["phase"]
        );
    }
    panic!("opponent did not pass priority");
}

fn closed(v: &Value) -> Value {
    let mut result = v["view"].clone();
    let side = if v["brief"]["side"] == "runner" {
        "corp"
    } else {
        "runner"
    };
    for (i, card) in result[side]["hand"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        *card = json!({"uid":format!("hidden-{i}")});
    }
    result
}
pub(super) async fn saved(db: &Client, s: &Session) -> Value {
    db.query_one("SELECT data FROM native_matches WHERE id=$1", &[&s.0])
        .await
        .unwrap()
        .get(0)
}
pub(super) async fn replace(db: &Client, s: &Session, saved: &Value) {
    assert_eq!(
        db.execute(
            "UPDATE native_matches SET data=$2 WHERE id=$1",
            &[&s.0, saved]
        )
        .await
        .unwrap(),
        1
    );
}

// Re-executing an action after rewind creates a different event on its
// branch. Map event, invocation and resource IDs bijectively,
// then compare every reference, including receipts and the result. A
// plain restore skips this.
fn replayed(now: &Value, prior: &Value) -> Value {
    use std::collections::{BTreeMap, BTreeSet};
    fn rewrite(value: &mut Value, ids: &BTreeMap<&str, &str>) {
        match value {
            Value::String(s) => {
                if let Some(new) = ids.get(s.as_str()) {
                    *s = (*new).into();
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|item| rewrite(item, ids)),
            Value::Object(fields) => fields.values_mut().for_each(|item| rewrite(item, ids)),
            _ => {}
        }
    }
    let mut ids = BTreeMap::new();
    let mut issued = BTreeSet::new();
    let old = prior["view"]["events"].as_array().unwrap();
    let fresh = now["view"]["events"].as_array().unwrap();
    assert_eq!(old.len(), fresh.len());
    for (a, b) in old.iter().zip(fresh) {
        let old = a["eventId"].as_str().unwrap();
        let new = b["eventId"].as_str().unwrap();
        assert!(ids.insert(old, new).is_none() && issued.insert(new));
        if let Some(key) = a["action"]["key"].as_str() {
            let current = b["action"]["key"].as_str().unwrap();
            // One invocation can resolve into several events. It must not
            // split or merge with another play of the same physical copy.
            match ids.insert(key, current) {
                Some(mapped) => assert_eq!(mapped, current),
                None => assert!(issued.insert(current)),
            }
        }
    }
    // One journal entry can have multiple legs, each with its own identity.
    // Only rebind those IDs for a new execution, never for a reconnect.
    let changes = |snapshot: &Value| {
        snapshot["view"]["resources"]
            .as_array()
            .map(Vec::len)
            .unwrap_or_default()
    };
    assert_eq!(changes(now), changes(prior));
    for i in 0..changes(prior) {
        let a = &prior["view"]["resources"][i];
        let b = &now["view"]["resources"][i];
        let old = a["transactionId"].as_str().unwrap();
        let new = b["transactionId"].as_str().unwrap();
        assert!(ids.insert(old, new).is_none() && issued.insert(new));
    }
    let mut expected = prior.clone();
    rewrite(&mut expected["view"], &ids);
    expected
}
