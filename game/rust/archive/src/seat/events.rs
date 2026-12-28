//! Legacy event fields after selecting the recorded $v alternative.
//! A public board slot, a revealed print, and the private handle a card
//! had in a hand are distinct disclosures, even within the same event.
use super::{Audience, Error, Value, face::CopyRef, fields, message};

const ACCESS: &[&str] = &["id", "from", "index", "total"];
const CARD: &[&str] = &["id", "uid"];
const ACTION: &[&str] = &["kind", "key", "id", "uid"];
const TRACE: &[&str] = &[
    "id",
    "uid",
    "base",
    "link",
    "corp",
    "runner",
    "runnerFirst",
    "consequence",
    "consequenceMessage",
];

fn scalars(row: &mut Value, keys: &[&str]) -> Result<(), Error> {
    let map = row.as_object_mut().ok_or(Error::Invalid)?;
    map.retain(|key, _| keys.contains(&key.as_str()));
    if map.values().any(|v| v.is_array() || v.is_object()) {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn rows(value: Option<&mut Value>) -> Result<&mut [Value], Error> {
    match value {
        None => Ok(&mut []),
        Some(Value::Array(items)) => Ok(items),
        _ => Err(Error::Invalid),
    }
}

fn card_cause(row: &mut Value) -> Result<(), Error> {
    match row["kind"].as_str() {
        Some("hidden") => scalars(row, &["kind"]),
        Some("card") => scalars(row, &["kind", "id", "uid", "face", "playAt", "playEvent"]),
        _ => Err(Error::Invalid),
    }
}

fn cause(row: &mut Value) -> Result<(), Error> {
    match row["kind"].as_str() {
        Some("rule") => scalars(row, &["kind", "rule"]),
        Some("entry") => scalars(row, &["kind", "at"]),
        Some("event") => scalars(row, &["kind", "event"]),
        Some("sources") => {
            fields(row, &["kind", "sources"])?;
            for source in rows(row.get_mut("sources"))? {
                card_cause(source)?;
            }
            Ok(())
        }
        _ => card_cause(row),
    }
}

pub(super) fn attribution(row: &mut Value) -> Result<(), Error> {
    if let Some(source) = row.get_mut("cause") {
        cause(source)?;
    }
    action(row, "cause", "action")
}

fn action(row: &mut Value, cause: &str, field: &str) -> Result<(), Error> {
    // A private grant can start a public play. It cannot expose an
    // activation or subroutine on its hidden source.
    if row[cause]["kind"] == "hidden" {
        let announced = row[field]["kind"] == "play";
        let fields = row.as_object_mut().ok_or(Error::Invalid)?;
        fields.remove("grantedBy");
        if !announced {
            fields.remove(field);
        }
    }
    if let Some(action) = row.get_mut(field) {
        scalars(action, ACTION)?;
    }
    Ok(())
}

// All event variants share time, identity and attribution. Keep the
// remaining fields specific to the recorded event, including old 'via'
// references from compact recordings.
fn event_fields(kind: &str) -> Result<&'static [&'static str], Error> {
    Ok(match kind {
        "effect" => &["type"],
        "score" | "steal" | "addToScore" => &["side", "id", "uid", "from", "points"],
        "mulligan" | "order" => &["side"],
        "reveal" => &["side", "source", "ids", "from", "via"],
        "aside" => &["side", "from", "ids"],
        "look" => &["side", "deck", "ids", "revealed"],
        "peek" => &["side", "deck", "count"],
        "shuffle" => &["side", "source", "from", "count", "via"],
        "purge" => &["side", "clickCost", "removed"],
        "iceSwap" => &["side", "first", "second"],
        "play" => &["side", "id", "uid", "zone", "grantedBy", "clickCost"],
        "resolve" => &["side", "id", "uid", "owner", "ownerEvent", "destination"],
        "forfeit" => &["side", "id", "uid", "points"],
        "remove" => &["side", "id", "uid", "zone", "from"],
        "trash" => &[
            "side", "id", "uid", "zone", "from", "removed", "facedown", "owner", "role",
        ],
        "sabotage" => &["side", "hq", "rd", "source", "ids", "via"],
        "install" => &[
            "side", "id", "uid", "zone", "host", "handUid", "source", "via",
        ],
        "return" => &[
            "side",
            "uid",
            "destination",
            "id",
            "handUid",
            "source",
            "via",
        ],
        "recover" => &["side", "source", "handUid", "revealed", "via"],
        "transfer" => &[
            "side",
            "id",
            "source",
            "handUid",
            "from",
            "destination",
            "revealed",
            "revealAt",
            "revealEvent",
            "via",
        ],
        "discard" => &["side", "count"],
        "draw" => &["side", "count", "source", "uids", "via"],
        "damage" => &[
            "type",
            "amount",
            "source",
            "sourceUid",
            "formula",
            "lethal",
            "lost",
            "via",
        ],
        "prevent" => &[
            "id",
            "uid",
            "side",
            "effect",
            "effectMessage",
            "intercept",
            "damage",
            "via",
        ],
        "psi" => &[
            "id",
            "uid",
            "corp",
            "runner",
            "effect",
            "effectMessage",
            "via",
        ],
        "trace" => TRACE,
        "successfulRun" => &["remote", "outcome"],
        "turn" => &["side", "turn"],
        "run" => &[
            "side",
            "outcome",
            "replacedBy",
            "start",
            "blockedSteal",
            "bypass",
            "redirect",
            "replacement",
            "boost",
            "break",
            "access",
        ],
        _ => return Err(Error::Unsupported),
    })
}

fn instruction(row: &mut Value) -> Result<(), Error> {
    fields(row, &["source", "ice", "indices", "live", "full"])?;
    CopyRef::EventSource.filter(row.get_mut("source").ok_or(Error::Invalid)?)?;
    CopyRef::Explicit.filter(row.get_mut("ice").ok_or(Error::Invalid)?)?;
    if !rows(row.get_mut("indices"))?.iter().all(Value::is_u64)
        || !row["live"].is_u64()
        || !row["full"].is_boolean()
    {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn event(row: &mut Value, audience: Audience) -> Result<(), Error> {
    let actor = row["side"].as_str().is_some_and(|s| audience.owns(s));
    let kind = row["kind"].as_str().ok_or(Error::Invalid)?;
    let allowed = event_fields(kind)?;
    let from_hand = row["zone"] == "hand";
    let sabotage = kind == "sabotage";
    let trash = kind == "trash";
    let trace = kind == "trace";
    let peek = kind == "peek";
    let purge = kind == "purge";
    let reveals_discard =
        row["side"] == "runner" && row["from"] == "hand" && row["destination"] == "discard";
    let transfer = kind == "transfer";
    if kind == "look" && !actor {
        return Err(Error::Invalid);
    }
    let fields = row.as_object_mut().ok_or(Error::Invalid)?;
    fields.retain(|name, _| match name.as_str() {
        "kind" | "eventId" | "at" | "offset" | "cause" => true,
        "action" => !peek,
        "success" | "via" if trace => true,
        "handUid" | "uids" => actor && allowed.contains(&name.as_str()),
        "ids" if sabotage => audience.owns("corp"),
        "id" if transfer => reveals_discard,
        "facedown" if trash => audience.owns("corp"),
        "uid" if trash && from_hand => actor,
        _ => allowed.contains(&name.as_str()),
    });
    for (key, value) in fields.iter_mut() {
        match key.as_str() {
            "cause" => {
                if peek && !(value["kind"] == "rule" && value["rule"] == "look") {
                    return Err(Error::Invalid);
                }
                cause(value)?;
            }
            "action" => (),
            "grantedBy" => scalars(value, ACTION)?,
            "uids" | "ids" => {
                if !rows(Some(value))?.iter().all(Value::is_string) {
                    return Err(Error::Invalid);
                }
            }
            "lost" => {
                for card in rows(Some(value))? {
                    scalars(
                        card,
                        if audience.owns("runner") {
                            CARD
                        } else {
                            &["id"]
                        },
                    )?;
                }
            }
            "removed" if purge => {
                for card in rows(Some(value))? {
                    scalars(card, &["uid", "amount"])?;
                }
            }
            "formula" => scalars(value, &["base", "bonus", "reason"])?,
            "damage" => scalars(value, &["type", "prevented", "remaining"])?,
            "effectMessage" | "consequenceMessage" => message(value)?,
            "access" => scalars(value, ACCESS)?,
            "replacedBy" => scalars(value, CARD)?,
            "outcome" => scalars(
                value,
                &["server", "sourceUid", "sourceId", "via", "kind", "iceAhead"],
            )?,
            "start" => scalars(value, &["server", "sourceUid", "sourceId", "via", "badPub"])?,
            "redirect" => scalars(value, &["from", "fromIceAhead", "server", "iceAhead"])?,
            "boost" => scalars(
                value,
                &["source", "ice", "from", "to", "matched", "paymentAt"],
            )?,
            "break" => instruction(value)?,
            "replacement" => super::face::replacement(value, CopyRef::EventSource)?,
            _ if value.is_array() || value.is_object() => return Err(Error::Invalid),
            _ => (),
        }
    }
    action(row, "cause", "action")
}

// Bid prompts can include the source card and public terms, but never
// the opponent's unresolved answer. Filter late-added fields recursively.
fn prompt(row: &mut Value, keys: &[&str]) -> Result<(), Error> {
    fields(row, keys)?;
    for (name, value) in row.as_object_mut().ok_or(Error::Invalid)? {
        if name.ends_with("Message") {
            message(value)?;
        } else if name == "available" {
            scalars(value, &["corp", "runner"])?;
        } else if value.is_object() || value.is_array() {
            return Err(Error::Invalid);
        }
    }
    Ok(())
}

// The old wire format distinguishes invocations on a public copy from
// the copy's private life in a hand. Check while original handles are
// available, before HQ aliases and hidden slots replace them.
pub(super) fn verify_actions(board: &Value) -> Result<(), Error> {
    let check = |action: &Value| {
        let Some(uid) = action.get("uid").and_then(Value::as_str) else {
            return Ok(());
        };
        for seat in ["corp", "runner"] {
            if board[seat]["hand"]
                .as_array()
                .is_some_and(|hand| hand.iter().any(|card| card["uid"] == uid))
            {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    };
    check(&board["resultAction"])?;
    for field in [
        "logMessages",
        "events",
        "boardReceipts",
        "resources",
        "statChanges",
        "cascades",
    ] {
        if let Some(rows) = board[field].as_array() {
            for row in rows {
                check(&row["action"])?;
                if row["kind"] == "play" {
                    check(&row["grantedBy"])?;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn project(board: &mut Value, audience: Audience) -> Result<(), Error> {
    for row in rows(board.get_mut("events"))? {
        event(row, audience)?;
    }
    if let Some(access) = board.get_mut("accessing") {
        scalars(access, ACCESS)?;
    }
    if let Some(source) = board.get_mut("runSource") {
        super::filter_run_source(source)?;
    }
    for card in rows(board.get_mut("archivesRevealed"))? {
        scalars(card, CARD)?;
    }
    for side in ["corp", "runner"] {
        if let Some(player) = board.get_mut(side) {
            for source in rows(player.get_mut("handSizeSources"))? {
                scalars(source, &["id", "uid", "amount"])?;
            }
            for source in rows(player.get_mut("memorySources"))? {
                scalars(source, &["uid", "amount"])?;
            }
        }
    }
    for row in rows(board.get_mut("boardReceipts"))? {
        attribution(row)?;
        // The public move uses a fresh handle. An earlier hand slot is a
        // separate disclosure even when the host and its action are public.
        if let Some(hand) = row.get("fromHand") {
            if row["kind"] == "move"
                && hand["side"]
                    .as_str()
                    .is_some_and(|side| audience.owns(side))
                && hand["uid"].as_str().is_some_and(|uid| !uid.is_empty())
            {
                scalars(&mut row["fromHand"], &["side", "uid"])?;
            } else {
                row.as_object_mut()
                    .ok_or(Error::Invalid)?
                    .remove("fromHand");
            }
        }
    }
    for key in ["statChanges", "resources", "cascades"] {
        for row in rows(board.get_mut(key))? {
            attribution(row)?;
        }
    }
    if let Some(trace) = board.get_mut("traceBid") {
        prompt(trace, TRACE)?;
    }
    if let Some(psi) = board.get_mut("psiBid") {
        prompt(
            psi,
            &[
                "id",
                "uid",
                "copiedFrom",
                "available",
                "limit",
                "poolLocked",
                "match",
                "differ",
                "matchMessage",
                "differMessage",
            ],
        )?;
    }
    if let Some(access) = board.get_mut("priorAccess") {
        prompt(access, &["id", "index", "summary", "summaryMessage"])?;
    }
    for choice in rows(board.get_mut("choices"))? {
        prompt(
            choice,
            &[
                "source",
                "id",
                "card",
                "leavesAtRunEnd",
                "server",
                "value",
                "valueMessage",
                "effect",
                "effectMessage",
            ],
        )?;
    }
    if let Some(origin) = board.get_mut("resultCause") {
        cause(origin)?;
    }
    action(board, "resultCause", "resultAction")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Viewer, pieces::Side};
    use serde_json::json;

    #[test]
    fn only_event_sources_can_borrow_their_disclosed_copy() {
        let mut route = json!({"server":"hq","source":{"via":"copy","private":"secret"}});
        let mut active = json!({"server":"hq","replacement":route});
        assert_eq!(super::super::filter_run(&mut active), Err(Error::Invalid));
        let mut view = json!({"events":[
            {"kind":"run","replacement":route},
            {"kind":"run","break":{"source":route["source"],"ice":{"id":"ice","uid":"installed"},
                "indices":[0],"live":1,"full":true}}
        ]});
        project(&mut view, Audience::Limited(Viewer::Runner)).unwrap();
        let events = &view["events"];
        for source in [
            &events[0]["replacement"]["source"],
            &events[1]["break"]["source"],
        ] {
            assert_eq!(source, &json!({"via":"copy"}));
        }
        let mut broken = events[1].clone();
        broken["break"]["ice"] = json!({"via":"copy"});
        assert_eq!(
            event(&mut broken, Audience::Limited(Viewer::Runner)),
            Err(Error::Invalid)
        );
        for source in [json!({"via":"bank"}), json!({"via":"copy","uid":"private"})] {
            route["source"] = source;
            assert_eq!(
                super::super::face::replacement(&mut route, CopyRef::EventSource),
                Err(Error::Invalid)
            );
        }
    }

    #[test]
    fn permissions_follow_the_owner_of_each_hand_not_the_replay_orientation() {
        let input = json!({
            "events":[
                {"kind":"draw","side":"corp","count":2,"uids":["h1","h2"],"ids":["private"],"eventId":"draw"},
                {"kind":"install","side":"corp","zone":"hand","uid":"board","handUid":"h1","eventId":"install"},
                {"kind":"trash","side":"corp","zone":"hand","uid":"h2","eventId":"trash"},
                {"kind":"sabotage","side":"corp","hq":1,"rd":1,"ids":["one","two"]},
                {"kind":"damage","lost":[{"id":"diesel","uid":"r1","private":"secret"}],"cause":{"kind":"hidden","uid":"secret"}},
                {"kind":"transfer","side":"runner","handUid":"r2","from":"hand","destination":"discard","id":"cleaver"},
                {"kind":"recover","side":"runner","handUid":"r3"},
                {"kind":"return","side":"runner","handUid":"r4","uid":"rig","destination":"hand"},
                {"kind":"reveal","side":"corp","ids":["public"]},
                {"kind":"run","side":"runner","access":{"from":"hq","id":"one","index":1,"uid":"h1"}},
            ],
            "accessing":{"from":"hq","id":"one","index":1,"uid":"h1"},
            "boardReceipts":[
                {"kind":"move","uid":"held","host":"agenda","fromHand":{"side":"corp","uid":"h3","id":"secret"}},
                {"kind":"move","uid":"held2","host":"resource","fromHand":{"side":"runner","uid":"r5"}},
                {"kind":"move","uid":"old","host":"legacy"},
                {"kind":"move","uid":"bad","fromHand":{"side":"unknown","uid":"secret"}}
            ]
        });
        for (audience, corp, runner) in [
            (Audience::Limited(Viewer::Corp), true, false),
            (Audience::Limited(Viewer::Runner), false, true),
            (Audience::Limited(Viewer::Spectator), false, false),
            (Audience::Full(Side::Corp), true, true),
            (Audience::Full(Side::Runner), true, true),
        ] {
            let mut view = input.clone();
            project(&mut view, audience).unwrap();
            let events = &view["events"];
            assert_eq!(events[0]["uids"].is_array(), corp);
            assert_eq!(events[0]["eventId"], "draw");
            assert_eq!(events[0]["count"], 2);
            assert!(events[0].get("ids").is_none());
            assert_eq!(events[1]["handUid"].is_string(), corp);
            assert_eq!(events[1]["uid"], "board");
            assert_eq!(events[2]["uid"].is_string(), corp);
            assert_eq!(events[3]["ids"].is_array(), corp);
            assert_eq!(events[4]["lost"][0]["uid"].is_string(), runner);
            assert_eq!(events[4]["lost"][0]["id"], "diesel");
            assert_eq!(events[4]["cause"], json!({"kind":"hidden"}));
            for index in [5, 6, 7] {
                assert_eq!(events[index]["handUid"].is_string(), runner);
            }
            assert_eq!(events[7]["uid"], "rig");
            assert_eq!(events[8]["ids"], json!(["public"]));
            assert_eq!(
                events[9]["access"],
                json!({"from":"hq","id":"one","index":1})
            );
            assert_eq!(events[9]["access"], view["accessing"]);
            let moves = &view["boardReceipts"];
            assert_eq!(moves[0]["uid"], "held");
            assert_eq!(moves[0]["host"], "agenda");
            assert_eq!(moves[0]["fromHand"]["uid"].as_str(), corp.then_some("h3"));
            assert_eq!(moves[1]["fromHand"]["uid"].as_str(), runner.then_some("r5"));
            assert!(moves[2].get("fromHand").is_none());
            assert!(moves[3].get("fromHand").is_none());
            assert!(!view.to_string().contains("secret"));
        }
    }

    #[test]
    fn a_count_cannot_carry_the_inspected_cards_or_the_private_action() {
        let mut count = json!({"kind":"peek","count":2,"side":"runner","deck":"corp",
            "action":{"uid":"secret"},"ids":["first","second"],"cause":{"kind":"rule","rule":"look"}});
        event(&mut count, Audience::Limited(Viewer::Corp)).unwrap();
        assert_eq!(
            count,
            json!({"kind":"peek","count":2,"side":"runner","deck":"corp",
            "cause":{"kind":"rule","rule":"look"}})
        );
        let mut look =
            json!({"kind":"look","side":"runner","deck":"corp","ids":["first","second"]});
        assert_eq!(
            event(&mut look, Audience::Limited(Viewer::Corp)),
            Err(Error::Invalid)
        );
        event(&mut look, Audience::Limited(Viewer::Runner)).unwrap();
        assert_eq!(look["ids"], json!(["first", "second"]));
    }
}
