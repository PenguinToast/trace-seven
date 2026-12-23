//! Wire redaction for a compact board from the trusted recording store.
//! The archive's audience table determines visibility. A private hand slot
//! must never identify a copy when the card later changes zones.
use crate::{Error, Node, Viewer};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
mod face;
pub use face::{filter_face, filter_run};

pub const BOARD_FIELDS: &[&str] = &[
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

pub const PLAYER_FIELDS: &[&str] = &[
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

pub const SERVER_FIELDS: &[&str] = &["id", "marked", "label", "ice", "root", "persistentUpgrades"];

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
    if value["uid"].as_str().is_none_or(str::is_empty)
        || value.get("seenId").is_some_and(|seen| {
            viewer != Viewer::Runner
                || seen.as_str().is_none_or(str::is_empty)
                || value.get("id").is_some()
                || value["rezzed"] == true
        })
    {
        return Err(Error::Invalid);
    }
    filter_face(value)?;
    if viewer == Viewer::Spectator {
        value
            .as_object_mut()
            .ok_or(Error::Invalid)?
            .remove("installedThisTurn");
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

/// HQ has no public order and a central access does not disclose a
/// persistent copy. Use this on the Runner's own projection, after attaching
/// live controls and before sending a snapshot or streaming replay data.
/// Preserve a private search focus only for a recognized Runner card.
pub fn mask_central_access(view: &mut Value, runner_card: impl FnOnce(&str, &str) -> bool) {
    let focus = &view["focus"];
    let access = focus["uid"]
        .as_str()
        .zip(focus["id"].as_str())
        .filter(|(uid, print)| !runner_card(uid, print))
        .map(|(uid, _)| uid.to_owned());
    let mut aliases = HashMap::new();
    if let Some(hand) = view
        .get_mut("corp")
        .and_then(|p| p.get_mut("hand"))
        .and_then(Value::as_array_mut)
        && hand.iter().any(|f| f["id"].is_string())
    {
        let len = hand.len();
        hand.retain(|f| f["id"].is_string());
        hand.sort_by(|a, b| {
            a["id"].as_str().cmp(&b["id"].as_str()).then_with(|| {
                let active = |p: &Value| access.as_ref().is_some_and(|uid| p["uid"] == *uid);
                active(b).cmp(&active(a))
            })
        });
        for (i, face) in hand.iter_mut().enumerate() {
            let key = format!("seen-{i}");
            if let Some(uid) = face["uid"].as_str() {
                aliases.insert(uid.to_owned(), key.clone());
            }
            face["uid"] = key.into();
        }
        while hand.len() < len {
            hand.push(json!({"uid":format!("hidden-{}",hand.len())}));
        }
    }
    if let Some(uid) = access
        && !aliases.contains_key(&uid)
        && !visible_location(view, &uid)
    {
        aliases.insert(uid, "access".into());
    }
    if aliases.is_empty() {
        return;
    }
    let mask = |face: &mut Value, field: &str| {
        if let Some(key) = face[field].as_str().and_then(|v| aliases.get(v)) {
            face[field] = key.clone().into();
        }
    };
    if let Some(focus) = view.get_mut("focus") {
        mask(focus, "uid")
    }
    // The same copy can appear in a current, queued or conditional offer.
    // Keep its slot aligned with the focus, without modifying signed keys.
    let mask_menu = |menu: Option<&mut Value>| {
        if let Some(actions) = menu.and_then(Value::as_array_mut) {
            for a in actions {
                mask(a, "card");
                mask(a, "target");
            }
        }
    };
    for key in ["actions", "nextActions", "responses"] {
        mask_menu(view.get_mut(key));
    }
    mask_menu(view.get_mut("prepare").and_then(|p| p.get_mut("actions")));
    for key in ["unavailable", "nextUnavailable"] {
        if let Some(reasons) = view.get_mut(key).and_then(Value::as_object_mut) {
            for (old, new) in &aliases {
                if let Some(reasons_for_card) = reasons.remove(old) {
                    reasons.insert(new.clone(), reasons_for_card);
                }
            }
        }
    }
}

/// An open grip is one disclosure. Check all physical copies, in order,
/// without joining any of their private annotations into the public cards.
pub fn public_grip(shown: &[Value], owned: &[Value]) -> Option<Value> {
    if shown.len() != owned.len() {
        return None;
    }
    let mut handles = HashSet::with_capacity(shown.len());
    let mut cards = Vec::with_capacity(shown.len());
    for (shown, owned) in shown.iter().zip(owned) {
        let uid = shown["uid"].as_str()?;
        let id = shown["id"].as_str()?;
        if uid.is_empty()
            || id.is_empty()
            || !handles.insert(uid)
            || owned["uid"] != uid
            || owned["id"] != id
        {
            return None;
        }
        cards.push(json!({"uid":uid,"id":id}));
    }
    Some(Value::Array(cards))
}

pub(crate) fn redact(mut board: Value, viewer: Viewer, state: &Node) -> Result<Value, Error> {
    // Only an open grip can expose Runner hand cards to another viewer.
    // Verify the whole disclosure against this revision's owner annotation.
    // Never use today's grip or fill a missing id from another perspective.
    if viewer != Viewer::Runner
        && let Some(shown) = board["runner"]["hand"].as_array()
        && shown.iter().any(|card| card.get("id").is_some())
    {
        let owner = crate::project::recovery(state, Viewer::Runner as u8, "runner")?;
        let owned = owner["runner"]["hand"].as_array().ok_or(Error::Invalid)?;
        board["runner"]["hand"] = public_grip(shown, owned).ok_or(Error::Invalid)?;
    }
    sanitize(board, viewer, state.get("engine"), false)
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
        fields(site, SERVER_FIELDS)?;
        for key in ["ice", "root"] {
            pile(site.get_mut(key).ok_or(Error::Invalid)?, viewer)?;
        }
    }
    pile(board.get_mut("rig").ok_or(Error::Invalid)?, viewer)?;
    if let Some(card) = board.get_mut("focus") {
        face(card, viewer)?;
    }
    if let Some(run) = board.get_mut("run")
        && let Some(ice) = filter_run(run)?
    {
        face(ice, viewer)?;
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
        mask_central_access(&mut board, |uid, print| {
            engine
                .and_then(|e| e.get("pieces"))
                .and_then(|pieces| pieces.get(uid))
                .is_some_and(|p| {
                    p.get("owner").and_then(Node::as_str) == Some("runner")
                        && p.get("id").and_then(Node::as_str) == Some(print)
                })
        });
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
        let view = redact(input, Viewer::Runner, &Node::Null).unwrap();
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
            redact(input, Viewer::Runner, &Node::Null).unwrap()["focus"]["uid"],
            "access"
        );
    }

    #[test]
    fn access_aliases_are_consistent_across_action_menus_and_disabled_reasons() {
        let mut view = board();
        view["corp"]["hand"] = json!([{"uid":"hidden-0"},{"uid":"private-copy","id":"ice"}]);
        view["focus"] = json!({"uid":"private-copy","id":"ice"});
        let offer = json!({"key":"signed","card":"private-copy","target":"public"});
        view["actions"] = json!([offer]);
        view["nextActions"] = json!([offer]);
        let reply = json!({"key":"response","card":"public","target":"private-copy"});
        view["responses"] = json!([reply]);
        view["prepare"] = json!({"actions":[reply]});
        view["unavailable"] = json!({"private-copy":{}});
        view["nextUnavailable"] = json!({"private-copy":{}});
        mask_central_access(&mut view, |_, _| false);
        assert!(!view.to_string().contains("private-copy"));
        assert_eq!(view["focus"]["uid"], "seen-0");
        assert_eq!(view["corp"]["hand"][0]["uid"], "seen-0");
        assert_eq!(view["unavailable"], json!({"seen-0":{}}));
        assert_eq!(view["nextUnavailable"], json!({"seen-0":{}}));
        let turn = json!([{"key":"signed","card":"seen-0","target":"public"}]);
        assert_eq!(view["actions"], turn);
        assert_eq!(view["nextActions"], turn);
        let responses = json!([{"key":"response","card":"public","target":"seen-0"}]);
        assert_eq!(view["responses"], responses);
        assert_eq!(view["prepare"]["actions"], responses);
    }

    #[test]
    fn spectator_and_seats_reject_wrong_audience_information() {
        let input = board();
        assert_eq!(
            redact(input.clone(), Viewer::Corp, &Node::Null),
            Err(Error::Invalid)
        );
        let view = redact(input.clone(), Viewer::Spectator, &Node::Null).unwrap();
        assert!(!view.to_string().contains("private"));
        let mut wrong = input.clone();
        wrong["corp"]["deckOrder"] = json!(["secret"]);
        assert_eq!(
            redact(wrong, Viewer::Runner, &Node::Null),
            Err(Error::Invalid)
        );
        let mut wrong = input.clone();
        wrong["events"] = json!([{"kind":"look","side":"corp"}]);
        assert_eq!(
            redact(wrong, Viewer::Runner, &Node::Null),
            Err(Error::Invalid)
        );
        let mut wrong = input.clone();
        wrong["focus"] = json!({"uid":"secret"});
        assert_eq!(
            redact(wrong, Viewer::Spectator, &Node::Null),
            Err(Error::Invalid)
        );
        let mut wrong = input;
        wrong["corp"]["hand"][0]["id"] = json!("ice");
        assert_eq!(
            redact(wrong, Viewer::Spectator, &Node::Null),
            Err(Error::Invalid)
        );
    }

    #[test]
    fn remembered_installation_only_discloses_its_print_to_the_runner() {
        let mut input = board();
        let ice = json!({
            "uid":"held","seenId":"ice_wall","title":"Ice Wall","face":2,
            "strength":2,"iceTypes":["barrier"],"subs":[{"label":"End the run."}],
            "counters":{"advancement":1},"turnLimits":[{"label":"private","used":true}]
        });
        input["servers"] = json!([{"id":"hq","ice":[ice],"root":[]}]);
        let view = redact(input.clone(), Viewer::Runner, &Node::Null).unwrap();
        assert_eq!(
            view["servers"][0]["ice"][0],
            json!({
                "uid":"held","seenId":"ice_wall","counters":{"advancement":1}
            })
        );
        assert_eq!(
            redact(input.clone(), Viewer::Spectator, &Node::Null),
            Err(Error::Invalid)
        );
        input["servers"][0]["ice"][0]["rezzed"] = true.into();
        assert_eq!(
            redact(input, Viewer::Runner, &Node::Null),
            Err(Error::Invalid)
        );
    }

    #[test]
    fn open_grip_requires_a_complete_match_with_the_recorded_owner_hand() {
        use crate::Position;
        let owned = json!([{"id":"diesel","uid":"a"},{"id":"diesel","uid":"b"}]);
        let position = |shown: Value| {
            let mut input = board();
            input["side"] = json!({"$v":[1,"corp",10,"runner"]});
            input["runner"]["hand"] = json!({"$v":[2,owned,9,shown]});
            Position {
                rev: 0,
                parent: -1,
                state: serde_json::from_value(json!({"facts":{"audience":11,"board":input}}))
                    .unwrap(),
                playback: Node::Null,
                offer: None,
            }
        };
        let mut open = owned.clone();
        open[0]["selected"] = true.into();
        open[1]["title"] = "private".into();
        let open = position(open);
        let hidden = position(json!([{"uid":"a"},{"uid":"b"}]));
        for viewer in [Viewer::Spectator, Viewer::Corp] {
            assert_eq!(open.project(viewer).unwrap()["runner"]["hand"], owned);
            let closed = hidden.project(viewer).unwrap();
            assert!(
                closed["runner"]["hand"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|card| card.get("id").is_none()
                        && card["uid"].as_str().unwrap().starts_with("hidden-"))
            );
            for bad in [
                json!([owned[0],{"uid":"b"}]),
                json!([owned[0]]),
                json!([owned[1], owned[0]]),
                json!([owned[0], owned[0]]),
                json!([owned[0],{"uid":"b","id":"sure_gamble"}]),
            ] {
                let mismatch = position(bad);
                assert_eq!(mismatch.project(viewer), Err(Error::Invalid));
                assert_eq!(
                    mismatch.project(Viewer::Runner).unwrap()["runner"]["hand"],
                    owned
                );
            }
        }
    }

    #[test]
    fn temporary_ice_and_attachments_apply_the_same_historical_face_policy() {
        let mut input = board();
        input["run"] = json!({"server":"rd","phase":"encounter-ice",
            "traversal":{"iceAhead":0,"reached":false,"selected":"private"},
            "replacement":{"server":"rd","source":{"uid":"public","id":"example","copy":"private"}},
            "temporaryIce":{
            "uid":"ice","id":"ice_wall","strength":1,"selected":true,
            "subs":[{"rowId":"row","broken":true,"fired":false,
                "labelMessage":{"key":"End the run.","secret":"private"},
                "subEffect":{"end":"run","target":"private"},"selected":true}],
            "hosted":[{"uid":"held","hostedState":"held","hostedSide":"corp",
                "counters":{"power":2,"private":3},"title":"private","face":1,"strength":7,
                "subs":[{"label":"private"}],"turnLimits":[{"label":"private","used":true}]}]
        }});
        let expected = json!({
            "uid":"ice","id":"ice_wall","strength":1,
            "subs":[{"rowId":"row","broken":true,"fired":false,
                "labelMessage":{"key":"End the run."},"subEffect":{"end":"run"}}],
            "hosted":[{"uid":"held","hostedState":"held","hostedSide":"corp","counters":{"power":2}}]
        });
        for v in [
            redact(input.clone(), Viewer::Spectator, &Node::Null).unwrap(),
            redact(input.clone(), Viewer::Runner, &Node::Null).unwrap(),
            full_replay(input.clone(), Viewer::Corp).unwrap(),
        ] {
            assert_eq!(v["run"]["temporaryIce"], expected);
            assert_eq!(v["run"]["traversal"], json!({"iceAhead":0,"reached":false}));
            assert_eq!(
                v["run"]["replacement"],
                json!({"server":"rd","source":{"uid":"public","id":"example"}})
            );
        }
        let mut missing = input;
        missing["run"]["temporaryIce"]["hosted"][0]
            .as_object_mut()
            .unwrap()
            .remove("uid");
        assert_eq!(
            redact(missing, Viewer::Spectator, &Node::Null),
            Err(Error::Invalid)
        );
    }
}
