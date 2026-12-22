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

pub(super) mod archives;

fn pile(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// Only store the destination of an actual, publicly visible move.
/// A queued destination can be interrupted or declined. It is never proof
/// that the same physical copy changed servers.
#[derive(Serialize, Deserialize)]
pub(super) struct RootMove {
    site: usize,
    slot: usize,
}

impl RootMove {
    pub(super) fn capture(previous: &[Value; 2], after: &Value, kind: &str) -> Option<Self> {
        let [corp, runner] = previous;
        let source = match kind {
            "pass" if corp["earlyChoice"]["state"] == "queued" => &corp["earlyChoice"],
            "choice" if corp["phase"] == "choice" => &corp["focus"],
            _ => return None,
        };
        let print = source["id"].as_str()?;
        for old in pile(&runner["servers"]) {
            for p in pile(&old["root"]) {
                if p["rezzed"] != true
                    || p["id"] != print
                    || (source["uid"].is_string() && source["uid"] != p["uid"])
                {
                    continue;
                }
                let uid = p["uid"].as_str()?;
                for (site, server) in pile(&after["servers"]).iter().enumerate() {
                    if server["id"] != old["id"]
                        && let Some(slot) = pile(&server["root"]).iter().position(|q| {
                            q["rezzed"] == true && q["uid"] == uid && q["id"] == print
                        })
                    {
                        return Some(Self { site, slot });
                    }
                }
            }
        }
        None
    }

    fn entry(&self, view: &Value) -> Option<Value> {
        let site = &view["servers"][self.site];
        let p = &site["root"][self.slot];
        let card = id(p["id"].as_str()?).ok()?.card();
        let server = site["id"].as_str()?;
        let target = match server.strip_prefix("remote") {
            Some(n) => json!({"key":"Server {n}","args":{"n":n}}),
            None => super::language::msg(&super::language::server_label(server)),
        };
        Some(json!({"kind":"other","side":"corp","message":{
            "key":"{card} moves to {server}",
            "args":{"card":{"key":"@card","args":{"0":card.title}}, "server":target}
        }}))
    }

    pub(super) fn caption(&self, view: &Value) -> Option<String> {
        super::playback::messages::english(&self.entry(view)?["message"]).ok()
    }

    pub(super) fn recorded(view: &Value) -> Option<Value> {
        let receipt = pile(&view["boardReceipts"])
            .iter()
            .find(|r| r["kind"] == "move")?;
        let uid = receipt["uid"].as_str()?;
        pile(&view["servers"])
            .iter()
            .enumerate()
            .find_map(|(site, server)| {
                let slot = pile(&server["root"])
                    .iter()
                    .position(|p| p["rezzed"] == true && p["uid"] == uid)?;
                Self { site, slot }.entry(view)
            })
    }
}

// Store only the change. The public score pile supplies the current
// balance and title on both live and historical boards.
#[derive(Serialize, Deserialize)]
pub(super) struct Counter {
    side: Side,
    index: usize,
    removed: u64,
}

impl Counter {
    pub(super) fn line(&self, board: &Value) -> Option<String> {
        let card = &board[self.side.name()]["scored"][self.index];
        let title = &id(card["id"].as_str()?).ok()?.card().title;
        let total = card["counters"]["agenda"].as_u64().unwrap_or(0);
        let n = self.removed;
        let noun = if n == 1 { "counter" } else { "counters" };
        Some(format!("{title} · −{n} agenda {noun} ({total} total)"))
    }
}

pub(super) fn counter_changes(before: &Value, after: &Value) -> Vec<Counter> {
    let mut changes = Vec::new();
    for side in SIDES {
        let old = pile(&before[side.name()]["scored"]);
        let new = pile(&after[side.name()]["scored"]);
        for card in old {
            let Some(n) = card["counters"]["agenda"].as_u64() else {
                continue;
            };
            let Some((index, current)) = new
                .iter()
                .enumerate()
                .find(|(_, c)| c["uid"] == card["uid"])
            else {
                continue;
            };
            let total = current["counters"]["agenda"].as_u64().unwrap_or(0);
            if total < n {
                changes.push(Counter {
                    side,
                    index,
                    removed: n - total,
                });
            }
        }
    }
    changes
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
                // The same public counters determine the effective value
                // when a delayed agenda enters or leaves the score area.
                let value = print.card().points.map(|printed| {
                    let counters = card["counters"]["agenda"].as_i64().unwrap_or(0) as i16;
                    trace7_live::manual::cards::definition(print)
                        .and_then(|d| d.scoring)
                        .map_or(printed, |rule| rule.value(side, counters, printed))
                });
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
    if before.archives_flipped {
        archives::append(after);
    }
    let mut events = Vec::new();
    let mut complete = true;
    if kind != "opening" {
        let run = &after["run"];
        let next_turn = before.turn;
        match kind {
            "keep" | "preference" | "concede" | "end-turn" | "pass" => (),
            "choice" if before.movement.is_some() => (),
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
        if let Some(movement) = &before.movement {
            let card = &after["servers"][movement.site]["root"][movement.slot];
            let at = after["logCount"]
                .as_u64()
                .unwrap_or_default()
                .saturating_sub(u64::from(before.mandatory_draw));
            after["boardReceipts"] = json!([{"kind":"move","uid":card["uid"],"at":at,"event":count+events.len() as u64+1}]);
            events.push(json!({"kind":"effect","type":"board","at":at}));
        }
        if next_turn {
            events.push(json!({"kind":"turn","side":after["active"],"turn":after["turn"]}));
        }
        if before.mandatory_draw {
            draw(&mut events, before, Side::Corp, true);
        }
        if events.is_empty() && (changed || !before.counters.is_empty()) {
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
    let mut offset = 0;
    for e in &mut events {
        if e["at"].is_number() {
            continue;
        }
        e["at"] = at.into();
        if offset > 0 {
            e["offset"] = offset.into();
        }
        offset += 1;
    }
    if complete {
        after["receipts"] = true.into();
    }
    after["eventCount"] = (count + events.len() as u64).into();
    after["events"] = Value::Array(events);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theft_uses_immediate_value_and_counter_expiry_is_not_a_second_theft() {
        let board = |n: u64| {
            json!({"runner":{"scored":[{
                "id":"project_vacheron", "uid":"copy", "counters":{"agenda":n}
            }]}})
        };
        let prior = json!({"runner":{"scored":[]}});
        let held = board(4);
        let immediate = board(0);
        for (after, points) in [(&held, 0), (&immediate, 3)] {
            let theft = scores(&prior, after)[0].project(after).unwrap();
            assert_eq!(theft["kind"], "steal");
            assert_eq!(theft["points"], points);
        }
        let last = board(1);
        assert!(scores(&last, &immediate).is_empty());
        let counters = counter_changes(&last, &immediate);
        assert_eq!(
            counters[0].line(&immediate).unwrap(),
            "Project Vacheron · −1 agenda counter (0 total)"
        );
    }
}
