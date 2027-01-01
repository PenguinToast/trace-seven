//! Exercise the portable grammar independently against rendered boards.
use serde_json::Value;
use trace7_live::manual::puzzle::address::{Row, Slots};

struct Wire<'a>(&'a Value);
impl<'a> Slots for Wire<'a> {
    type Card = &'a Value;
    fn servers(&self) -> impl Iterator<Item = &str> {
        self.0["servers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s["id"].as_str())
    }
    fn at(&self, row: Row<'_, Self::Card>, i: usize) -> Option<Self::Card> {
        use Row::*;
        let v = self.0;
        let server = |id: &str| v["servers"].as_array()?.iter().find(|s| s["id"] == id);
        let face = match row {
            Identity(s) if i == 0 => &v[s.name()]["identity"],
            Encounter if i == 0 => &v["run"]["temporaryIce"],
            Hand(s) => &v[s.name()]["hand"][i],
            Discard(s) => &v[s.name()]["discard"][i],
            Scored(s) => &v[s.name()]["scored"][i],
            Other(s) => &v[s.name()]["other"][i],
            Rig => &v["rig"][i],
            Root(id) => &server(id)?["root"][i],
            Ice(id) => &server(id)?["ice"][i],
            Children(p) => &p["hosted"][i],
            Identity(_) | Encounter | Deck(_) => return None,
        };
        face.is_object().then_some(face)
    }
}

pub(in super::super) fn location<'a>(view: &'a Value, path: &str) -> Option<&'a Value> {
    Wire(view).resolve(path).filter(|p| p["uid"].is_string())
}

pub(in super::super) fn slot_of(v: &Value, uid: &Value) -> Option<String> {
    uid.as_str()?;
    Wire(v).address(|p| p["uid"] == *uid)
}
