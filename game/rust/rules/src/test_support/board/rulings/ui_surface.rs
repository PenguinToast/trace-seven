//! UI regression cases that depend on actual rule choices or seat knowledge.
//! Browser layout and localized prose stay in tests/ui.
use super::super::identity::{copy, install as place};
use super::*;
use serde_json::json;

mod actions;
mod cards;

fn face(b: &Board, seat: Side, uid: Uid) -> Value {
    fn find<'a>(v: &'a Value, handle: &str) -> Option<&'a Value> {
        if v["uid"] == handle {
            return Some(v);
        }
        match v {
            Value::Array(arr) => arr.iter().find_map(|c| find(c, handle)),
            Value::Object(obj) => obj.values().find_map(|c| find(c, handle)),
            _ => None,
        }
    }
    let v = frame(b, seat);
    let handle = b.game.uid(uid);
    ["servers", "rig", "corp", "runner"]
        .into_iter()
        .find_map(|k| find(&v[k], &handle))
        .unwrap_or_else(|| panic!("missing {handle} in {seat:?}"))
        .clone()
}

fn offers(b: &Board, uid: Uid) -> Vec<Value> {
    let handle = b.game.uid(uid);
    b.offers()
        .into_iter()
        .filter(|a| a["card"] == handle)
        .collect()
}

fn attach(b: &mut Board, host: Uid, name: &str) -> Uid {
    let p = place(b, name, "");
    edit(b, p).host = Some(host);
    p
}
mod encounters;
mod inventory;
mod locations;
mod menus;
mod prices;

mod changes;
