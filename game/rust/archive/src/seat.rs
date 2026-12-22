//! Wire redaction for a compact board from the trusted recording store.
//! The archive's audience table determines visibility. A private hand slot
//! must never identify a copy when the card later changes zones.
use crate::{Error, Node, Viewer};
use serde_json::Value;

const BOARD_FIELDS: &[&str] = &[
    "side",
    "turn",
    "active",
    "decision",
    "phase",
    "corp",
    "runner",
    "rig",
    "servers",
    "mission",
    "puzzleCount",
    "heist",
    "centralRuns",
    "choices",
    "receipts",
    "boardReceipts",
    "resources",
    "clickChanges",
    "statChanges",
    "archivesRevealed",
    "advancements",
    "cascades",
    "events",
    "eventCount",
    "logMessages",
    "logCount",
    "incomingDamage",
    "focus",
    "accessing",
    "priorAccess",
    "runSource",
    "run",
    "traceBid",
    "psiBid",
    "agendaWin",
    "failedDraw",
    "winner",
    "winCondition",
    "reason",
    "flatline",
    "resultAction",
    "resultCause",
];

const PLAYER_FIELDS: &[&str] = &[
    "identity",
    "hand",
    "discard",
    "scored",
    "other",
    "deck",
    "credits",
    "points",
    "goal",
    "clicks",
    "handSize",
    "handSizeSources",
    "memorySources",
    "memory",
    "maxMemory",
    "tagPrice",
    "tags",
    "badPub",
    "playedDouble",
    "playedRunEvent",
    "trashableAccess",
];

const FACE_FIELDS: &[&str] = &[
    "uid",
    "id",
    "seenId",
    "otherZone",
    "rezzed",
    "facedown",
    "installedThisTurn",
    "counters",
    "recurringCredit",
    "hosted",
    "hostedSide",
    "strength",
    "iceTypes",
    "advancement",
    "strengthSources",
    "hostedState",
    "suppressesHost",
    "scoreEffect",
    "turnLimits",
    "runLimits",
    "blockedServers",
    "suppressed",
    "subs",
    "face",
    "title",
];

fn fields(value: &mut Value, allowed: &[&str]) -> Result<(), Error> {
    value
        .as_object_mut()
        .ok_or(Error::Invalid)?
        .retain(|key, _| allowed.contains(&key.as_str()));
    Ok(())
}

// As in recordedMessage, keep only the display slots in a compact log.
// Source references and future fields stored on the message are private.
pub(crate) fn message(value: &mut Value) -> Result<(), Error> {
    read_message(value, 0, &mut 2048)
}

fn read_message(value: &mut Value, depth: usize, remaining: &mut usize) -> Result<(), Error> {
    if depth > 24 || *remaining == 0 {
        return Err(Error::Invalid);
    }
    *remaining -= 1;
    fields(value, &["key", "args"])?;
    let key = value["key"].as_str().ok_or(Error::Invalid)?;
    if value.get("args").is_none() {
        return Ok(());
    }
    match key {
        "@card" | "@legacy" => {
            let card = key == "@card";
            let args = &mut value["args"];
            if !args["0"].is_string() {
                return Err(Error::Invalid);
            }
            if !card {
                return fields(args, &["0"]);
            }
            if args.get("id").is_some_and(|id| !id.is_string())
                || args
                    .get("face")
                    .is_some_and(|n| !n.is_u64() || !args["id"].is_string())
            {
                return Err(Error::Invalid);
            }
            fields(args, &["0", "id", "face"])
        }
        _ => {
            let key = key.to_owned();
            let args = value["args"].as_object_mut().ok_or(Error::Invalid)?;
            for (slot, arg) in args {
                let valid = if key == "@join" {
                    slot == "separator" || slot.bytes().all(|b| b.is_ascii_digit())
                } else {
                    key.contains(&format!("{{{slot}}}"))
                };
                if !valid {
                    return Err(Error::Invalid);
                }
                if !arg.is_string() && !arg.is_number() {
                    read_message(arg, depth + 1, remaining)?;
                }
            }
            Ok(())
        }
    }
}

fn face(value: &mut Value, viewer: Viewer) -> Result<(), Error> {
    fields(value, FACE_FIELDS)?;
    if value["uid"].as_str().is_none()
        || value.get("seenId").is_some() && (viewer != Viewer::Runner || value.get("id").is_some())
    {
        return Err(Error::Invalid);
    }
    if let Some(hosted) = value.get_mut("hosted") {
        pile(hosted, viewer)?;
    }
    Ok(())
}

fn pile(value: &mut Value, viewer: Viewer) -> Result<(), Error> {
    for card in value.as_array_mut().ok_or(Error::Invalid)? {
        face(card, viewer)?;
    }
    Ok(())
}

fn contains(card: &Value, uid: &str) -> bool {
    card["uid"] == uid
        || card["hosted"]
            .as_array()
            .is_some_and(|v| v.iter().any(|c| contains(c, uid)))
}

fn visible_location(board: &Value, uid: &str) -> bool {
    let in_pile = |cards: &Value| {
        cards
            .as_array()
            .is_some_and(|v| v.iter().any(|c| contains(c, uid)))
    };
    board["run"]["temporaryIce"]["uid"] == uid
        || contains(&board["corp"]["identity"], uid)
        || contains(&board["runner"]["identity"], uid)
        || ["discard", "other", "scored"]
            .iter()
            .any(|key| in_pile(&board["corp"][key]))
        || ["hand", "discard", "other", "scored"]
            .iter()
            .any(|key| in_pile(&board["runner"][key]))
        || in_pile(&board["rig"])
        || board["servers"].as_array().is_some_and(|sites| {
            sites
                .iter()
                .any(|s| in_pile(&s["root"]) || in_pile(&s["ice"]))
        })
}

// Knowledge of HQ lasts only for this breach. Display known prints first,
// with the accessed copy first among ties. Never reveal its original slot.
fn mask_hq(board: &mut Value, engine: Option<&Node>) -> Result<(), Error> {
    let focus = board
        .get("focus")
        .filter(|f| f["id"].is_string())
        .and_then(|f| f["uid"].as_str())
        .map(str::to_owned);
    let hand = board["corp"]["hand"].as_array_mut().ok_or(Error::Invalid)?;
    let mut alias = None;
    if hand.iter().any(|c| c["id"].is_string()) {
        hand.sort_by(|a, b| {
            let a_id = a["id"].as_str();
            let b_id = b["id"].as_str();
            a_id.is_none()
                .cmp(&b_id.is_none())
                .then_with(|| a_id.cmp(&b_id))
                .then_with(|| {
                    (b["uid"].as_str() == focus.as_deref())
                        .cmp(&(a["uid"].as_str() == focus.as_deref()))
                })
        });
        for (i, card) in hand.iter_mut().enumerate() {
            if card["id"].is_string() {
                let uid = format!("seen-{i}");
                if card["uid"].as_str() == focus.as_deref() {
                    alias = Some(uid.clone());
                }
                card["uid"] = Value::String(uid);
            } else {
                *card = serde_json::json!({"uid": format!("hidden-{i}")});
            }
        }
    }
    if let Some(uid) = focus {
        // A Runner's own deck search can focus an uninstalled card.
        // Verify the copy against the engine if available. Historical
        // playback without a matching card keeps the conservative alias.
        let own_card = engine
            .and_then(|e| e.get("pieces"))
            .and_then(|pieces| pieces.get(&uid))
            .is_some_and(|p| {
                p.get("owner").and_then(Node::as_str) == Some("runner")
                    && p.get("id").and_then(Node::as_str) == board["focus"]["id"].as_str()
            });
        if let Some(alias) = alias {
            board["focus"]["uid"] = Value::String(alias);
        } else if !own_card && !visible_location(board, &uid) {
            board["focus"]["uid"] = Value::from("access");
        }
    }
    Ok(())
}

pub(crate) fn redact(board: Value, viewer: Viewer, engine: Option<&Node>) -> Result<Value, Error> {
    sanitize(board, viewer, engine, false)
}

pub(crate) fn full_replay(mut board: Value, orientation: Viewer) -> Result<Value, Error> {
    if !matches!(board["side"].as_str(), Some("corp" | "runner")) {
        return Err(Error::Invalid);
    }
    board["side"] = match orientation {
        Viewer::Corp => "corp".into(),
        Viewer::Runner => "runner".into(),
        Viewer::Spectator => return Err(Error::Invalid),
    };
    sanitize(board, orientation, None, true)
}

fn sanitize(
    mut board: Value,
    viewer: Viewer,
    engine: Option<&Node>,
    full: bool,
) -> Result<Value, Error> {
    let side = match viewer {
        Viewer::Corp => "corp",
        Viewer::Runner => "runner",
        Viewer::Spectator => "spectator",
    };
    if (viewer != Viewer::Spectator && board["side"] != side)
        || (viewer == Viewer::Spectator
            && (board["side"] != "runner" || board.get("focus").is_some()))
        || board["turn"].as_u64().is_none()
        || !board["phase"].is_string()
        || !matches!(board["active"].as_str(), Some("corp" | "runner"))
        || !matches!(board["decision"].as_str(), Some("corp" | "runner"))
    {
        return Err(Error::Invalid);
    }
    fields(&mut board, BOARD_FIELDS)?;
    for seat in ["corp", "runner"] {
        let player = board.get_mut(seat).ok_or(Error::Invalid)?;
        let count = player["deck"].as_u64().ok_or(Error::Invalid)?;
        let order = player
            .as_object_mut()
            .ok_or(Error::Invalid)?
            .remove("deckOrder");
        fields(player, PLAYER_FIELDS)?;
        if let Some(order) = order {
            if !full
                || !order.as_array().is_some_and(|ids| {
                    ids.len() as u64 == count && ids.iter().all(Value::is_string)
                })
            {
                return Err(Error::Invalid);
            }
            player["deckOrder"] = order;
        }
        face(player.get_mut("identity").ok_or(Error::Invalid)?, viewer)?;
        for key in ["hand", "discard", "scored", "other"] {
            pile(player.get_mut(key).ok_or(Error::Invalid)?, viewer)?;
        }
        if !full && side != seat {
            for (i, card) in player["hand"]
                .as_array_mut()
                .ok_or(Error::Invalid)?
                .iter_mut()
                .enumerate()
            {
                if card["id"].is_string() {
                    if seat == "corp" && viewer == Viewer::Spectator {
                        return Err(Error::Invalid);
                    }
                    continue;
                }
                let uid = if viewer == Viewer::Spectator {
                    format!("hidden-{seat}-{i}")
                } else {
                    format!("hidden-{i}")
                };
                *card = serde_json::json!({"uid":uid});
            }
        }
    }
    for site in board
        .get_mut("servers")
        .and_then(Value::as_array_mut)
        .ok_or(Error::Invalid)?
    {
        fields(
            site,
            &["id", "marked", "label", "ice", "root", "persistentUpgrades"],
        )?;
        for key in ["ice", "root"] {
            pile(site.get_mut(key).ok_or(Error::Invalid)?, viewer)?;
        }
    }
    pile(board.get_mut("rig").ok_or(Error::Invalid)?, viewer)?;
    if let Some(card) = board.get_mut("focus") {
        face(card, viewer)?;
    }
    if let Some(events) = board.get("events") {
        for event in events.as_array().ok_or(Error::Invalid)? {
            if event["kind"] == "look" && event["side"] != side && !full {
                return Err(Error::Invalid);
            }
        }
    }
    if let Some(lines) = board.get_mut("logMessages") {
        for line in lines.as_array_mut().ok_or(Error::Invalid)? {
            fields(
                line,
                &[
                    "kind",
                    "side",
                    "turn",
                    "tagChange",
                    "message",
                    "playAt",
                    "cause",
                    "action",
                    "variant",
                ],
            )?;
            message(line.get_mut("message").ok_or(Error::Invalid)?)?;
        }
    }
    if viewer == Viewer::Runner && !full {
        mask_hq(&mut board, engine)?;
    }
    Ok(board)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn board() -> Value {
        let player = json!({
            "identity":{"uid":"identity"}, "hand":[{"uid":"private"}],
            "deck":3, "discard":[], "scored":[], "other":[], "strategy":"private"
        });
        json!({
            "side":"runner", "turn":1, "phase":"access", "active":"runner", "decision":"runner",
            "corp":player, "runner":player, "servers":[], "rig":[], "actions":["private"],
            "logMessages":[{"kind":"other","raw":"private","message":{
                "key":"{0}", "args":{"0":{"key":"@card","args":{"0":"Title","uid":"private"}}}
            }}]
        })
    }

    #[test]
    fn access_does_not_disclose_original_slots_or_copy_handles() {
        let mut input = board();
        input["corp"]["hand"] = json!([
            {"uid":"first","id":"ice"}, {"uid":"second"}, {"uid":"third","id":"ice"}
        ]);
        input["focus"] = json!({"uid":"third","id":"ice"});
        let view = redact(input, Viewer::Runner, None).unwrap();
        assert_eq!(
            view["corp"]["hand"],
            json!([
                {"uid":"seen-0","id":"ice"}, {"uid":"seen-1","id":"ice"}, {"uid":"hidden-2"}
            ])
        );
        assert_eq!(view["focus"]["uid"], "seen-0");
        assert!(view.get("actions").is_none());
        assert!(view["corp"].get("strategy").is_none());
        assert!(!view["logMessages"].to_string().contains("private"));
        let mut input = board();
        input["focus"] = json!({"uid":"deck-copy","id":"ice"});
        assert_eq!(
            redact(input, Viewer::Runner, None).unwrap()["focus"]["uid"],
            "access"
        );
    }

    #[test]
    fn spectator_and_seats_reject_wrong_audience_information() {
        let input = board();
        assert_eq!(
            redact(input.clone(), Viewer::Corp, None),
            Err(Error::Invalid)
        );
        let view = redact(input.clone(), Viewer::Spectator, None).unwrap();
        assert!(!view.to_string().contains("private"));
        let mut wrong = input.clone();
        wrong["corp"]["deckOrder"] = json!(["secret"]);
        assert_eq!(redact(wrong, Viewer::Runner, None), Err(Error::Invalid));
        let mut wrong = input.clone();
        wrong["events"] = json!([{"kind":"look","side":"corp"}]);
        assert_eq!(redact(wrong, Viewer::Runner, None), Err(Error::Invalid));
        let mut wrong = input.clone();
        wrong["focus"] = json!({"uid":"secret"});
        assert_eq!(redact(wrong, Viewer::Spectator, None), Err(Error::Invalid));
        let mut wrong = input;
        wrong["corp"]["hand"][0]["id"] = json!("ice");
        assert_eq!(redact(wrong, Viewer::Spectator, None), Err(Error::Invalid));
    }
}
