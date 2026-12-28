//! Wire redaction for a compact board from the trusted recording store.
//! The archive's audience table determines visibility. A private hand slot
//! must never identify a copy when the card later changes zones.
use crate::{Error, Node, Viewer, project::Audience};
use serde_json::{Value, json};
use std::collections::HashSet;

mod events;
mod face;
pub use face::{filter_face, filter_run, filter_run_source};
pub use trace7_visibility::{CentralAliases, mask_central_access};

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
    "breakActivations",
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

/// The same row travels through live play, authenticated projections and
/// portable tapes. Only the display adapter needs English text. Old compact
/// rows may name an English spelling, which has no effect on the message.
pub fn transcript_row(value: &mut Value) -> Result<(), Error> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Format {
        required: Vec<String>,
        optional: Vec<String>,
        kinds: serde_json::Map<String, Value>,
        sides: Vec<String>,
        tag_changes: Vec<String>,
        legacy_variants: Vec<String>,
    }
    static FORMAT: std::sync::LazyLock<Format> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../data/transcript.json"))
            .expect("transcript format")
    });
    let row = value.as_object_mut().ok_or(Error::Invalid)?;
    if let Some(variant) = row.remove("variant")
        && !FORMAT.legacy_variants.iter().any(|name| variant == *name)
    {
        return Err(Error::Invalid);
    }
    let ordinal = |value: &Value, min| {
        value
            .as_u64()
            .is_some_and(|n| (min..=9_007_199_254_740_991).contains(&n))
    };
    if !FORMAT.required.iter().all(|key| row.contains_key(key))
        || !FORMAT
            .kinds
            .contains_key(row["kind"].as_str().ok_or(Error::Invalid)?)
        || row
            .get("side")
            .is_some_and(|s| !FORMAT.sides.iter().any(|name| s == name))
        || row
            .get("tagChange")
            .is_some_and(|s| !FORMAT.tag_changes.iter().any(|name| s == name))
        || row.get("playAt").is_some_and(|n| !ordinal(n, 1))
        || row
            .get("turn")
            .is_some_and(|n| !ordinal(n, 0) || !row.contains_key("side"))
    {
        return Err(Error::Invalid);
    }
    row.retain(|key, _| FORMAT.required.contains(key) || FORMAT.optional.contains(key));
    message(row.get_mut("message").ok_or(Error::Invalid)?)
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
    let mut slots = key.split('{').skip(1).filter_map(|part| {
        let (slot, _) = part.split_once('}')?;
        (!slot.is_empty() && slot.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
            .then_some(slot)
    });
    if value.get("args").is_none() {
        return if key.starts_with('@') || slots.next().is_some() {
            Err(Error::Invalid)
        } else {
            Ok(())
        };
    }
    match key {
        "@card" | "@legacy" => {
            let card = key == "@card";
            let args = &mut value["args"];
            if !args["0"].is_string() {
                return Err(Error::Invalid);
            }
            if !card {
                return (args.as_object().is_some_and(|a| a.len() == 1))
                    .then_some(())
                    .ok_or(Error::Invalid);
            }
            if args.as_object().is_some_and(|a| {
                a.keys()
                    .any(|k| k != "0" && !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()))
            }) || args.get("id").is_some_and(|id| !id.is_string())
                || args
                    .get("face")
                    .is_some_and(|n| !n.is_u64() || !args["id"].is_string())
            {
                return Err(Error::Invalid);
            }
            fields(args, &["0", "id", "face"])
        }
        "@join" => {
            let args = value["args"].as_object_mut().ok_or(Error::Invalid)?;
            if args
                .get("separator")
                .and_then(Value::as_str)
                .is_none_or(|s| s.encode_utf16().count() > 16)
            {
                return Err(Error::Invalid);
            }
            for i in 0..args.len() - 1 {
                read_message(
                    args.get_mut(&i.to_string()).ok_or(Error::Invalid)?,
                    depth + 1,
                    remaining,
                )?;
            }
            Ok(())
        }
        _ => {
            let args = value["args"].as_object().ok_or(Error::Invalid)?;
            if key.starts_with('@')
                || slots.clone().count() != args.len()
                || !args.keys().all(|k| slots.clone().any(|slot| slot == k))
            {
                return Err(Error::Invalid);
            }
            for arg in value["args"]
                .as_object_mut()
                .ok_or(Error::Invalid)?
                .values_mut()
            {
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

fn grip_order(a: &Value, b: &Value) -> std::cmp::Ordering {
    fn face(card: &Value) -> (Option<&str>, Option<&str>) {
        (card["id"].as_str(), card["uid"].as_str())
    }
    face(a).cmp(&face(b))
}

/// Native Corp projections already use the public order. Check them
/// against a sorted copy of the Runner's hand, never altering that hand.
pub fn public_grip(shown: &[Value], owned: &[Value]) -> Option<Value> {
    let mut expected: Vec<_> = owned.iter().collect();
    expected.sort_unstable_by(|a, b| grip_order(a, b));
    checked_grip(shown, expected.into_iter()).map(Value::Array)
}

/// Older recordings use the physical order as part of the disclosure
/// proof. Verify it exactly before ordering the authorized faces.
pub(crate) fn recorded_grip(shown: &[Value], owned: &[Value]) -> Option<Value> {
    let mut cards = checked_grip(shown, owned.iter())?;
    cards.sort_unstable_by(grip_order);
    Some(Value::Array(cards))
}

/// Never join private annotations into the public cards.
fn checked_grip<'a>(
    shown: &[Value],
    owned: impl ExactSizeIterator<Item = &'a Value>,
) -> Option<Vec<Value>> {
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
    Some(cards)
}

pub(crate) fn sanitize(mut board: Value, audience: Audience, state: &Node) -> Result<Value, Error> {
    let viewer = audience.viewer();
    let side = match viewer {
        Viewer::Corp => "corp",
        Viewer::Runner => "runner",
        Viewer::Spectator => "spectator",
    };
    if matches!(audience, Audience::Full(_)) {
        if !matches!(board["side"].as_str(), Some("corp" | "runner")) {
            return Err(Error::Invalid);
        }
        board["side"] = side.into();
    }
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
    if !audience.owns("runner") {
        board
            .as_object_mut()
            .ok_or(Error::Invalid)?
            .remove("breakActivations");
    } else if let Some(links) = board.get_mut("breakActivations") {
        for link in links.as_array_mut().ok_or(Error::Invalid)? {
            fields(link, &["request", "activation"])?;
            for key in ["request", "activation"] {
                let token = link[key].as_str().ok_or(Error::Invalid)?;
                if token.len() != 14
                    || !token
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
                {
                    return Err(Error::Invalid);
                }
            }
        }
    }
    events::verify_actions(&board)?;
    // Only an open grip can expose Runner hand cards to another viewer.
    // Verify the whole disclosure against this revision's owner annotation.
    // Never use today's grip or fill a missing id from another perspective.
    if !audience.owns("runner")
        && let Some(shown) = board["runner"]["hand"].as_array()
        && shown.iter().any(|card| card.get("id").is_some())
    {
        let owner = crate::project::recovery(state, Viewer::Runner)?;
        board["runner"]["hand"] = owner.verify_grip(shown)?;
    }
    for seat in ["corp", "runner"] {
        let player = board.get_mut(seat).ok_or(Error::Invalid)?;
        let count = player["deck"].as_u64().ok_or(Error::Invalid)?;
        let order = player
            .as_object_mut()
            .ok_or(Error::Invalid)?
            .remove("deckOrder");
        fields(player, PLAYER_FIELDS)?;
        if let Some(order) = order {
            if !matches!(audience, Audience::Full(_))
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
        if !audience.owns(seat) {
            for key in ["playedRunEvent", "trashableAccess"] {
                player.as_object_mut().ok_or(Error::Invalid)?.remove(key);
            }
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
    events::project(&mut board, audience)?;
    if let Some(lines) = board.get_mut("logMessages") {
        for line in lines.as_array_mut().ok_or(Error::Invalid)? {
            transcript_row(line)?;
            events::attribution(line)?;
        }
    }
    if audience == Audience::Limited(Viewer::Runner) {
        mask_central_access(&mut board, |uid, print| {
            state
                .get("engine")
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

    fn redact(board: Value, viewer: Viewer, state: &Node) -> Result<Value, Error> {
        sanitize(board, Audience::Limited(viewer), state)
    }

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
    fn only_public_banks_retain_credit_markers_on_replay() {
        let mut input = board();
        input["rig"] = json!([
            {"uid":"host","id":"djinn","hosted":[
                {"uid":"installed","id":"mantle","hostedState":"installed",
                    "recurringCredit":true,"stealthCredit":true},
                {"uid":"held","id":"mantle","hostedState":"held",
                    "recurringCredit":true,"stealthCredit":true}
            ]},
            {"uid":"down","id":"mantle","facedown":true,"recurringCredit":true,"stealthCredit":true},
            {"uid":"private","recurringCredit":true,"stealthCredit":true},
            {"uid":"other","id":"penrose","recurringCredit":false,"stealthCredit":false}
        ]);
        for viewer in [Viewer::Runner, Viewer::Spectator] {
            let view = redact(input.clone(), viewer, &Node::Null).unwrap();
            let rig = &view["rig"];
            let hosted = &rig[0]["hosted"];
            for flag in ["recurringCredit", "stealthCredit"] {
                assert_eq!(hosted[0][flag], true);
                for hidden in [&hosted[1], &rig[1], &rig[2], &rig[3]] {
                    assert!(hidden.get(flag).is_none());
                }
            }
        }
    }

    #[test]
    fn scored_hosts_retain_only_visible_condition_points() {
        let mut input = board();
        let old = json!({"uid":"earlier","id":"glenn_station"});
        input["corp"]["scored"] = json!([old, {
            "uid":"current","id":"glenn_station","points":1,
            "hosted":[
                {"uid":"played","id":"political_graffiti","hostedState":"held",
                    "hostedCondition":true,"pointsModifier":-1},
                {"uid":"private","hostedState":"held","hostedSide":"corp",
                    "hostedCondition":true,"pointsModifier":-2,"points":-3},
                {"uid":"held","id":"diesel","hostedState":"held","pointsModifier":-4}
            ]
        }]);
        for viewer in [Viewer::Runner, Viewer::Spectator] {
            let view = redact(input.clone(), viewer, &Node::Null).unwrap();
            assert_eq!(view["corp"]["scored"][0], old);
            let agenda = &view["corp"]["scored"][1];
            let hosted = &agenda["hosted"];
            assert_eq!(agenda["points"], 1);
            assert_eq!(hosted[0]["hostedCondition"], true);
            assert_eq!(hosted[0]["pointsModifier"], -1);
            assert_eq!(
                hosted[1],
                json!({"uid":"private","hostedState":"held","hostedSide":"corp"})
            );
            assert!(hosted[2].get("pointsModifier").is_none());
        }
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
    fn controls_attached_after_a_projection_use_the_same_aliases_without_resigning() {
        let mut view = board();
        view["corp"]["hand"] = json!([{"uid":"secret-a","id":"hedge_fund"}]);
        view["focus"] = json!({"uid":"secret-b"});
        view["traceBid"] = json!({"uid":"secret-b"});
        let aliases = mask_central_access(&mut view, |_, _| false);
        assert_eq!(view["focus"]["uid"], "access");
        assert_eq!(view["traceBid"]["uid"], "access");
        let signed = json!({"card":"secret-a","target":"secret-b","key":"signed-key",
            "triggerSubject":"secret-a","accessUid":"secret-b","id":"hedge_fund"});
        for key in ["actions", "responses", "nextActions"] {
            view[key] = json!([signed]);
        }
        view["nextAction"] = signed.clone();
        view["prepare"] = json!({"actions":[signed],"ice":"secret-b"});
        view["nextUnavailable"] = json!({"secret-a":[{"kind":"play"}]});
        view["interchangeable"] = json!([["secret-a", "secret-b", "public"]]);
        aliases.mask_controls(&mut view);
        let once = view.clone();
        aliases.mask_controls(&mut view);
        assert_eq!(view, once);
        assert!(!view.to_string().contains("secret-"));
        assert_eq!(
            view["nextAction"],
            json!({"card":"seen-0","target":"access","key":"signed-key",
            "triggerSubject":"seen-0","accessUid":"access","id":"hedge_fund"})
        );
        assert_eq!(view["nextUnavailable"]["seen-0"], json!([{"kind":"play"}]));
        assert_eq!(
            view["interchangeable"],
            json!([["seen-0", "access", "public"]])
        );
        assert_eq!(view["prepare"]["ice"], "access");
        for key in ["actions", "responses", "nextActions"] {
            assert_eq!(view[key][0], view["nextAction"]);
        }
        assert_eq!(view["prepare"]["actions"][0], view["nextAction"]);
    }

    #[test]
    fn private_recovery_and_full_orientation_never_widen_a_seat_projection() {
        let mut input = board();
        input["side"] = json!({"$v":[5,"corp",10,"runner"]});
        input["corp"]["hand"] =
            json!([{"$v":[7,{"uid":"copy","id":"hedge_fund"},8,{"uid":"hidden"}]}]);
        input["corp"]["credits"] = 6.into();
        input["events"] = json!([{"kind":"draw","side":"corp","count":1,"uids":["copy"]}]);
        let position = crate::Position {
            rev: 0,
            parent: -1,
            playback: Node::Null,
            offer: None,
            state: serde_json::from_value(json!({"facts":{"audience":15,"board":input}})).unwrap(),
        };
        let private = position.recovery(Viewer::Corp).unwrap();
        assert_eq!(private.seat(), "corp");
        assert_eq!(private.balance("credits").unwrap(), 6);
        assert_eq!(
            private.pile("hand").unwrap().next().unwrap().unwrap(),
            "copy"
        );
        assert!(private.pile("deck").is_err());
        assert!(position.recovery(Viewer::Spectator).is_err());
        for side in [Viewer::Corp, Viewer::Runner] {
            let full = position.full_replay(side).unwrap();
            assert_eq!(full["events"][0]["uids"], json!(["copy"]));
            assert_eq!(full["corp"]["hand"][0]["uid"], "copy");
        }
        assert!(position.full_replay(Viewer::Spectator).is_err());
        for viewer in [Viewer::Runner, Viewer::Spectator] {
            let limited = position.project(viewer).unwrap();
            assert!(!limited.to_string().contains("copy"));
            assert_eq!(
                limited["events"][0],
                json!({"kind":"draw","side":"corp","count":1})
            );
        }
    }

    #[test]
    fn a_public_invocation_cannot_borrow_a_hand_handle_before_aliasing() {
        let mut input = board();
        input["corp"]["hand"] = json!([{"id":"snare","uid":"hq-copy"}]);
        let action = json!({"kind":"ability","uid":"hq-copy","id":"snare","key":"activation"});
        for family in [
            "events",
            "logMessages",
            "boardReceipts",
            "resources",
            "statChanges",
            "cascades",
        ] {
            let mut bad = input.clone();
            bad[family] = json!([{"kind":"effect","action":action,"message":{"key":"Ability"}}]);
            assert_eq!(
                redact(bad, Viewer::Runner, &Node::Null),
                Err(Error::Invalid),
                "{family}"
            );
        }
        input["events"] = json!([{"kind":"effect","cause":{"kind":"hidden"},
            "action":{"uid":"private-action","kind":"ability","id":"snare","key":"activation"}}]);
        input["psiBid"] = json!({"uid":"hq-copy","id":"snare","corp":2,
            "available":{"corp":3,"runner":3,"paid":2}});
        let visible = redact(input, Viewer::Runner, &Node::Null).unwrap();
        assert!(visible["events"][0].get("action").is_none());
        assert_eq!(
            visible["psiBid"],
            json!({"uid":"seen-0","id":"snare","available":{"corp":3,"runner":3}})
        );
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
    fn open_grip_checks_physical_copies_and_keeps_the_owners_order_private() {
        let owned = json!([
            {"uid":"z","id":"sure_gamble","selected":true},
            {"uid":"b","id":"diesel"},
            {"uid":"a","id":"diesel"}
        ]);
        let shown = json!([
            {"uid":"a","id":"diesel"},
            {"uid":"b","id":"diesel"},
            {"uid":"z","id":"sure_gamble"}
        ]);
        let hand = owned.as_array().unwrap();
        let grip = shown.as_array().unwrap();
        assert_eq!(public_grip(grip, hand), Some(shown.clone()));
        for bad in [
            json!([grip[0], grip[0], grip[2]]),
            json!([grip[1], grip[0], grip[2]]),
            json!([grip[0], grip[1], {"uid":"z","id":"diesel"}]),
            json!([grip[0], grip[1], {"uid":"z"}]),
        ] {
            assert_eq!(public_grip(bad.as_array().unwrap(), hand), None);
        }
        let mut input = board();
        input["side"] = json!({"$v":[1,"corp",14,"runner"]});
        input["runner"]["hand"] = owned.clone();
        let open = crate::Position {
            rev: 0,
            parent: -1,
            state: serde_json::from_value(json!({"facts":{"audience":15,"board":input}})).unwrap(),
            playback: Node::Null,
            offer: None,
        };
        for viewer in [Viewer::Spectator, Viewer::Corp] {
            assert_eq!(open.project(viewer).unwrap()["runner"]["hand"], shown);
        }
        let runner = open.project(Viewer::Runner).unwrap();
        let full = open.full_replay(Viewer::Corp).unwrap();
        for view in [runner, full] {
            assert_eq!(view["runner"]["hand"][0]["uid"], "z");
            assert_eq!(view["runner"]["hand"][1]["uid"], "b");
            assert_eq!(view["runner"]["hand"][2]["uid"], "a");
        }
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
            sanitize(
                input.clone(),
                Audience::Full(crate::pieces::Side::Corp),
                &Node::Null,
            )
            .unwrap(),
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
