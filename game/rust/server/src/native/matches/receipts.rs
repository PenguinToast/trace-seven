//! Narrow public events for replay jumps and opponent pacing. Only read
//! the viewer's board. A card leaving a hidden zone cannot be identified by
//! comparing private hands, deck order or the acting seat's menu.
use super::{SIDES, Side};
use serde_json::{Value, json};
use trace7_live::manual::id;

fn pile(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn score_events(events: &mut Vec<Value>, before: &Value, after: &Value) {
    for side in SIDES {
        let name = side.name();
        let old = pile(&before[name]["scored"]);
        let new = pile(&after[name]["scored"]);
        if old.len() == new.len() && old.iter().zip(new).all(|(a, b)| a["uid"] == b["uid"]) {
            continue;
        }
        for (cards, other, added) in [(old, new, false), (new, old, true)] {
            for card in cards {
                if other.iter().any(|c| c["uid"] == card["uid"]) {
                    continue;
                }
                let Some(print) = card["id"].as_str().and_then(|s| id(s).ok()) else {
                    continue;
                };
                let value = print.card().points;
                let kind = match (added, value, side) {
                    (false, _, _) => "forfeit",
                    (_, None, _) => "addToScore",
                    (_, _, Side::Corp) => "score",
                    (_, _, Side::Runner) => "steal",
                };
                let mut row = json!({"kind":kind,"side":side,"id":print,"uid":card["uid"]});
                let points = if let Some(n) = value {
                    if added { i64::from(n) } else { -i64::from(n) }
                } else {
                    let (Some(from), Some(to)) = (
                        before[name]["points"].as_i64(),
                        after[name]["points"].as_i64(),
                    ) else {
                        continue;
                    };
                    if old.len().abs_diff(new.len()) != 1 {
                        continue;
                    }
                    to - from
                };
                row["points"] = points.into();
                if kind == "steal"
                    && let Some(server) = before["run"]["server"].as_str()
                {
                    row["from"] = server.into();
                }
                events.push(row);
            }
        }
    }
}

fn draw(events: &mut Vec<Value>, before: &Value, after: &Value, side: Side, mandatory: bool) {
    let seat = side.name();
    if let (Some(old), Some(new)) = (before[seat]["deck"].as_u64(), after[seat]["deck"].as_u64())
        && old > new
    {
        let mut event = json!({"kind":"draw","side":side,"count":old-new});
        if mandatory {
            event["cause"] = json!({"kind":"rule","rule":"turn"});
        }
        events.push(event);
    }
}

fn changed(before: &Value, after: &Value) -> bool {
    if before["rig"] != after["rig"] || before["servers"] != after["servers"] {
        return true;
    }
    SIDES.iter().any(|side| {
        let a = &before[side.name()];
        let b = &after[side.name()];
        ["credits", "tags", "points", "badPub"]
            .iter()
            .any(|k| a[*k] != b[*k])
            || ["hand", "discard", "other"]
                .iter()
                .any(|k| pile(&a[*k]).len() != pile(&b[*k]).len())
    })
}

pub(super) fn append(actor: Side, kind: &str, before: &Value, after: &mut Value) {
    let mut events = Vec::new();
    let mut complete = true;
    if kind != "opening" {
        let run = &after["run"];
        let prior = &before["run"];
        let next_turn = before["turn"] != after["turn"] || before["active"] != after["active"];
        let success = |r: &Value| matches!(r["phase"].as_str(), Some("success" | "breach"));
        match kind {
            "keep" | "preference" | "concede" | "end-turn" => (),
            "mulligan" => events.push(json!({"kind":"mulligan","side":actor})),
            "credit" => {
                events.push(json!({"kind":"effect","type":"gain"}));
            }
            "draw" => draw(&mut events, before, after, actor, false),
            "run" if run["server"].is_string() => {
                events.push(json!({"kind":"run","side":actor,"start":{"server":run["server"]}}));
            }
            "continue" if prior.is_object() && prior["ice"].is_null() => (),
            "choice" if before["phase"] == "access" && prior["ice"].is_null() => (),
            "select" if before[actor.name()]["hand"].is_array() && next_turn => {
                let n = pile(&before[actor.name()]["hand"])
                    .len()
                    .saturating_sub(pile(&after[actor.name()]["hand"]).len());
                if n > 0 {
                    events.push(json!({"kind":"discard","side":actor,"count":n}));
                }
            }
            "score" => (),
            // A card effect can spend hosted credits or fire several
            // subroutines. Never infer complete totals from its net delta.
            _ => complete = false,
        }
        if !success(prior) && success(run) {
            let remote = run["server"]
                .as_str()
                .is_some_and(|id| id.starts_with("remote"));
            events.push(json!({"kind":"successfulRun","remote":remote}));
        }
        score_events(&mut events, before, after);
        if next_turn {
            events.push(json!({"kind":"turn","side":after["active"],"turn":after["turn"]}));
            if after["active"] == "corp" {
                draw(&mut events, before, after, Side::Corp, true);
            }
        } else if events.is_empty() && changed(before, after) {
            events.push(json!({"kind":"effect","type":"board"}));
            complete = false;
        }
        if SIDES
            .iter()
            .any(|s| before[s.name()]["credits"].as_i64() > after[s.name()]["credits"].as_i64())
        {
            complete = false;
        }
    }
    if kind == "credit" {
        after["resources"] = json!([{"kind":"credits","owner":after["logCount"],"amount":1,"source":"Gain 1 credit","sourceMessage":{"key":"Gain 1 credit"},"activation":"credit","side":actor}]);
    }
    let at = after["logCount"].as_u64().unwrap_or_default();
    for (offset, e) in events.iter_mut().enumerate() {
        e["at"] = at.into();
        if offset > 0 {
            e["offset"] = offset.into();
        }
    }
    if complete {
        after["receipts"] = true.into();
    }
    after["eventCount"] =
        (before["eventCount"].as_u64().unwrap_or_default() + events.len() as u64).into();
    after["events"] = Value::Array(events);
}
