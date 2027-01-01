//! Public puzzleListing and puzzleIntelFacts. The searchable inventory
//! includes names only. Each additional disclosure must come from the
//! original author's clue, including host names, order and counter values.
use serde_json::{Value, json};
use std::collections::BTreeSet;
use trace7_database::puzzles::Listing;

const CENTRAL: [&str; 3] = ["hq", "rd", "archives"];

pub(super) fn edition(entry: &mut Value, id: &str, author: String, public: bool) {
    entry["id"] = Value::String(id.to_string());
    entry["author"] = Value::String(author);
    entry["public"] = Value::Bool(public);
}

pub(super) fn plans(entry: &mut Value, alternatives: Option<i32>) {
    if let Some(n) = alternatives.filter(|n| *n > 0) {
        entry["plans"] = json!(i64::from(n) + 1);
    }
}

pub(super) fn project(op: &str, items: Vec<Listing>) -> Result<Value, &'static str> {
    const FAILED: &str = "Could not load this puzzle.";
    let mut result = Vec::with_capacity(items.len());
    for item in items {
        let position: Value = serde_json::from_str(item.position.0.get()).map_err(|_| FAILED)?;
        let mut entry = summary(&position).ok_or(FAILED)?;
        plans(&mut entry, item.alternatives);
        if let Some(id) = item.edition {
            edition(&mut entry, &id, item.author.ok_or(FAILED)?, item.public);
        }
        result.push(entry);
    }
    if op == "communityPuzzle" {
        return result.pop().ok_or("This puzzle is no longer available.");
    }
    if op == "puzzles" {
        result.sort_by_key(|v| v["difficulty"].as_u64());
    }
    Ok(Value::Array(result))
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
fn id(slot: &Value) -> Option<&str> {
    slot.as_str().or_else(|| slot["id"].as_str())
}

fn inventory<'a>(pile: &'a Value, cards: &mut BTreeSet<&'a str>) -> Option<()> {
    for slot in list(pile) {
        cards.insert(id(slot)?);
        inventory(&slot["hosted"], cards)?;
    }
    Some(())
}

pub(super) fn summary(p: &Value) -> Option<Value> {
    let mut result = json!({});
    for key in [
        "id",
        "title",
        "side",
        "active",
        "difficulty",
        "art",
        "clicks",
        "turns",
        "target",
        "hints",
        "insight",
    ] {
        if let Some(value) = p.get(key) {
            result[key] = value.clone();
        }
    }
    let mut cards = BTreeSet::new();
    for side in ["corp", "runner"] {
        let seat = &p[side];
        cards.insert(id(&seat["identity"])?);
        for zone in ["hand", "deck", "discard", "other", "scored"] {
            for slot in list(&seat[zone]) {
                cards.insert(id(slot)?);
            }
        }
    }
    inventory(&p["rig"], &mut cards)?;
    for server in list(&p["servers"]) {
        inventory(&server["root"], &mut cards)?;
        inventory(&server["ice"], &mut cards)?;
    }
    result["cards"] = json!(cards);
    result["intel"] = Value::Array(clues(p, false)?);
    Some(result)
}

// An author changing a host can leave a stale empty pile in an old
// clue. Reject it at verification, without revalidating published
// disclosures against a later edition of the card rules.
pub(super) fn valid_clues(p: &Value) -> bool {
    clues(p, true).is_some()
}

fn clues(p: &Value, validate_hosts: bool) -> Option<Vec<Value>> {
    list(&p["intel"])
        .iter()
        .map(|entry| clue(p, entry, validate_hosts))
        .collect()
}

fn pile<'a>(p: &'a Value, zone: &str, server: Option<&str>) -> Option<&'a [Value]> {
    let remote = server.and_then(|name| list(&p["servers"]).iter().find(|row| row["id"] == name));
    if server.is_some_and(|s| !CENTRAL.contains(&s)) && remote.is_none() {
        return None;
    }
    let cards = match zone {
        "hq" => &p["corp"]["hand"],
        "rd" => &p["corp"]["deck"],
        "archives" => &p["corp"]["discard"],
        "grip" => &p["runner"]["hand"],
        "stack" => &p["runner"]["deck"],
        "heap" => &p["runner"]["discard"],
        "corpScored" => &p["corp"]["scored"],
        "runnerScored" => &p["runner"]["scored"],
        "corpRemoved" => &p["corp"]["other"],
        "runnerRemoved" => &p["runner"]["other"],
        "rig" => &p["rig"],
        "root" | "ice" => return Some(remote.map_or(&[], |s| list(&s[zone]))),
        _ => return None,
    };
    Some(list(cards))
}

fn resource(p: &Value, entry: &Value, resource: &str) -> Option<Value> {
    if resource == "mark" {
        let server = CENTRAL.iter().find(|s| {
            p["flags"][format!("mark:{s}")]
                .as_i64()
                .is_some_and(|n| n != 0)
        })?;
        return Some(json!({"kind":"mark","server":server}));
    }
    let side = entry["side"]
        .as_str()
        .filter(|s| matches!(*s, "corp" | "runner"))?;
    let opening = p.get("active").unwrap_or(&p["side"]);
    let value = match resource {
        "clicks" if opening == side => p["clicks"].as_i64()?,
        "clicks" => 0,
        "tags" | "credits" => p[side][resource].as_i64().unwrap_or(0),
        _ => return None,
    };
    Some(json!({"kind":"resource","resource":resource,"side":side,"value":value}))
}

fn clue(p: &Value, entry: &Value, validate_hosts: bool) -> Option<Value> {
    if let Some(text) = entry.as_str() {
        return Some(json!({"kind":"note","text":text}));
    }
    if let Some(key) = entry["resource"].as_str() {
        return resource(p, entry, key);
    }
    let zone = entry["zone"].as_str()?;
    let server = entry["server"].as_str();
    let mut pile = pile(p, zone, server)?;
    let mut fact = json!({"zone":zone});
    if let Some(name) = server {
        fact["server"] = json!(name);
    }
    let hosted = entry.get("hosts").is_some();
    if hosted {
        let mut hosts = Vec::new();
        let path = entry["hosts"].as_array()?;
        for (i, host) in path.iter().enumerate() {
            let position = usize::try_from(host["position"].as_u64()?).ok()?;
            let slot = pile.get(position.checked_sub(1)?)?;
            if validate_hosts {
                use trace7_live::manual::{id as print, puzzle::HostPile};
                let area = HostPile::setup(print(id(slot)?).ok()?, slot["rezzed"].as_bool())?;
                if area == HostPile::Held && (entry.get("counter").is_some() || i + 1 < path.len())
                {
                    return None;
                }
            }
            let mut info = json!({"position":position});
            if let Some(name) = host["id"].as_str() {
                if id(slot)? != name {
                    return None;
                }
                info["id"] = json!(name);
            }
            hosts.push(info);
            pile = list(&slot["hosted"]);
        }
        fact["hosts"] = Value::Array(hosts);
    }
    let start = usize::try_from(entry["start"].as_u64().unwrap_or(1)).ok()?;
    let offset = start.checked_sub(1)?;
    if start > pile.len().max(1) {
        return None;
    }
    let counter = entry["counter"].as_str();
    let count = if counter.is_some() {
        1
    } else {
        usize::try_from(
            entry["count"]
                .as_u64()
                .unwrap_or((pile.len() - offset) as u64),
        )
        .ok()?
    };
    let slots = pile.get(offset..offset.checked_add(count)?)?;
    fact["start"] = json!(start);
    fact["count"] = json!(count);
    fact["whole"] = json!(start == 1 && count == pile.len());
    let show = entry["show"].as_str().unwrap_or("cards");
    if let Some(kind) = counter {
        let slot = slots.first()?;
        let counters = &slot["counters"];
        let count = |key: &str| counters[key].as_i64().unwrap_or(0);
        let value = count(kind).checked_add(if kind == "badPub" {
            count("hostedBadPub")
        } else {
            0
        })?;
        fact["kind"] = json!("counter");
        fact["id"] = json!(id(slot)?);
        fact["counter"] = json!(kind);
        fact["value"] = json!(value);
    } else if count == 0 || show == "count" {
        fact["kind"] = json!("count");
    } else if show == "types" {
        let mut types = slots
            .iter()
            .map(|s| Some(trace7_formats::profile_card(id(s)?)?.1))
            .collect::<Option<Vec<_>>>()?;
        types.sort_unstable();
        fact["kind"] = json!("types");
        fact["types"] = json!(types);
    } else {
        let ordered = show == "cards" && (hosted || matches!(zone, "rd" | "stack" | "ice"));
        let mut ids = slots.iter().map(id).collect::<Option<Vec<_>>>()?;
        if !ordered {
            ids.sort_unstable();
        }
        fact["kind"] = json!("cards");
        fact["ids"] = json!(ids);
        fact["ordered"] = json!(ordered);
        if ordered && !hosted && zone == "ice" {
            fact["unrezzed"] = json!(
                slots
                    .iter()
                    .map(|s| s["rezzed"] == false)
                    .collect::<Vec<_>>()
            );
        }
    }
    Some(fact)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_test_intel_discloses_only_selected_cards_order_and_counters() {
        let mut puzzle: Value =
            serde_json::from_str::<Vec<Value>>(include_str!("../../../../../puzzles/catalog.json"))
                .unwrap()
                .into_iter()
                .find(|p| p["id"] == "pressure-test")
                .unwrap();
        puzzle["intel"] = json!([
            {"zone":"rd","start":5,"count":1},{"zone":"hq","show":"count"},
            {"zone":"rd","count":4,"show":"types"},
            {"zone":"ice","server":"hq","counter":"advancement"},
            {"side":"runner","resource":"credits"}
        ]);
        let intel = |p: &Value| summary(p).unwrap()["intel"].clone();
        let facts = intel(&puzzle);
        assert_eq!(facts[0]["kind"], "cards");
        assert_eq!(facts[0]["start"], 5);
        assert_eq!(facts[0]["ids"], json!(["offworld_office"]));
        assert_eq!(facts[1]["kind"], "count");
        assert_eq!(facts[1]["count"], 1);
        assert_eq!(facts[2]["kind"], "types");
        assert_eq!(
            facts[2]["types"],
            json!(["ice", "ice", "operation", "operation"])
        );
        assert_eq!(facts[3]["kind"], "counter");
        assert_eq!(facts[3]["value"], 0);
        for hidden in ["hedge_fund", "orbital_superiority", "palisade", "ballista"] {
            assert!(!facts.to_string().contains(hidden));
        }

        puzzle["corp"]["deck"][4] = "bellona".into();
        puzzle["servers"][0]["ice"][0] =
            json!({"id":"pharos","counters":{"advancement":2,"power":3}});
        puzzle["runner"]["credits"] = 5.into();
        let updated = intel(&puzzle);
        assert_eq!(updated[0]["kind"], "cards");
        assert_eq!(updated[0]["ids"], json!(["bellona"]));
        assert_eq!(updated[3]["kind"], "counter");
        assert_eq!(updated[3]["value"], 2);
        assert_eq!(updated[4]["kind"], "resource");
        assert_eq!(updated[4]["value"], 5);
        assert!(!updated.to_string().contains("power"));

        puzzle["intel"] = json!([{"zone":"rd","show":"contents"},{"zone":"rd"}]);
        let before = intel(&puzzle);
        puzzle["corp"]["deck"].as_array_mut().unwrap().reverse();
        let reversed = intel(&puzzle);
        assert_eq!(before[0], reversed[0]);
        assert_ne!(before[1], reversed[1]);
    }
}
