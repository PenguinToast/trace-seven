//! Narrow public events for replay jumps and opponent pacing. Only read
//! the viewer's board. A card leaving a hidden zone cannot be identified by
//! comparing private hands, deck order or the acting seat's menu.
use super::{
    SIDES, Side,
    events::{Events, Run},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use trace7_live::manual::{PrintId, id};

fn pile(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

// New scores reference the checkpoint's public pile. A forfeit is
// different: its previous public copy handle can rotate on departure.
#[derive(Serialize, Deserialize)]
pub(super) enum Score {
    Forfeit {
        side: Side,
        print: PrintId,
        uid: String,
        points: i64,
    },
    Added {
        side: Side,
        index: usize,
        points: i64,
        from: Option<String>,
    },
}

impl Score {
    fn project(&self, board: &Value) -> Option<Value> {
        match self {
            Self::Forfeit {
                side,
                print,
                uid,
                points,
            } => Some(json!({"kind":"forfeit","side":side,"id":print,"uid":uid,"points":points})),
            Self::Added {
                side,
                index,
                points,
                from,
            } => {
                let card = &board[side.name()]["scored"][*index];
                let print = id(card["id"].as_str()?).ok()?;
                let kind = match (print.card().points, side) {
                    (None, _) => "addToScore",
                    (_, Side::Corp) => "score",
                    (_, Side::Runner) => "steal",
                };
                let mut row =
                    json!({"kind":kind,"side":side,"id":print,"uid":card["uid"],"points":points});
                if let Some(server) = from {
                    row["from"] = server.as_str().into();
                }
                Some(row)
            }
        }
    }
}

pub(super) fn scores(before: &Value, after: &Value) -> Vec<Score> {
    let mut events = Vec::new();
    for side in SIDES {
        let name = side.name();
        let old = pile(&before[name]["scored"]);
        let new = pile(&after[name]["scored"]);
        if old.len() == new.len() && old.iter().zip(new).all(|(a, b)| a["uid"] == b["uid"]) {
            continue;
        }
        for (cards, other, added) in [(old, new, false), (new, old, true)] {
            for (index, card) in cards.iter().enumerate() {
                if other.iter().any(|c| c["uid"] == card["uid"]) {
                    continue;
                }
                let Some(print) = card["id"].as_str().and_then(|s| id(s).ok()) else {
                    continue;
                };
                let value = print.card().points;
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
                if added {
                    let from = if side == Side::Runner && value.is_some() {
                        before["run"]["server"].as_str().map(str::to_owned)
                    } else {
                        None
                    };
                    events.push(Score::Added {
                        side,
                        index,
                        points,
                        from,
                    });
                } else if let Some(uid) = card["uid"].as_str() {
                    events.push(Score::Forfeit {
                        side,
                        print,
                        uid: uid.into(),
                        points,
                    });
                }
            }
        }
    }
    events
}

fn draw(events: &mut Vec<Value>, before: &Events, side: Side, mandatory: bool) {
    let count = before.drawn[side as usize];
    if count > 0 {
        let mut event = json!({"kind":"draw","side":side,"count":count});
        if mandatory {
            event["cause"] = json!({"kind":"rule","rule":"turn"});
        }
        events.push(event);
    }
}

pub(super) fn changed(before: &Value, after: &Value) -> bool {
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

pub(super) fn append(
    actor: Side,
    kind: &str,
    before: &Events,
    changed: bool,
    count: u64,
    after: &mut Value,
) {
    let mut events = Vec::new();
    let mut complete = true;
    if kind != "opening" {
        let run = &after["run"];
        let next_turn = before.turn;
        match kind {
            "keep" | "preference" | "concede" | "end-turn" => (),
            "mulligan" => events.push(json!({"kind":"mulligan","side":actor})),
            "credit" => {
                events.push(json!({"kind":"effect","type":"gain"}));
            }
            "draw" => draw(&mut events, before, actor, false),
            "run" if run["server"].is_string() => {
                events.push(json!({"kind":"run","side":actor,"start":{"server":run["server"]}}));
            }
            "continue" | "choice" if before.simple_pass => (),
            "select" if next_turn => {
                let n = before.discarded;
                if n > 0 {
                    events.push(json!({"kind":"discard","side":actor,"count":n}));
                }
            }
            "score" => (),
            // A card effect can spend hosted credits or fire several
            // subroutines. Never infer complete totals from its net delta.
            _ => complete = false,
        }
        if before.run == Some(Run::Succeeded) {
            let remote = run["server"]
                .as_str()
                .is_some_and(|id| id.starts_with("remote"));
            events.push(json!({"kind":"successfulRun","remote":remote}));
        }
        events.extend(before.scores.iter().filter_map(|s| s.project(after)));
        if next_turn {
            events.push(json!({"kind":"turn","side":after["active"],"turn":after["turn"]}));
            if after["active"] == "corp" {
                draw(&mut events, before, Side::Corp, true);
            }
        } else if events.is_empty() && changed {
            events.push(json!({"kind":"effect","type":"board"}));
            complete = false;
        }
        if before.spent {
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
    after["eventCount"] = (count + events.len() as u64).into();
    after["events"] = Value::Array(events);
}
