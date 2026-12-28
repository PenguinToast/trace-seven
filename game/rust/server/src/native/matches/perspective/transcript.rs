//! A given journal fact has the same opaque ID in both seats. A spectator
//! may see a payment, for instance, without either the payer's private
//! action or the opposing seat's knowledge of a particular card.
use super::super::playback;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

fn pair<'a>(views: &'a [Value; 2], key: &str) -> Option<(&'a [Value], &'a [Value])> {
    let [a, b] = views.each_ref().map(|v| v[key].as_array());
    let (a, b) = (a?, b?);
    (a.len() == b.len()).then_some((a, b))
}

// Declarations and stat changes have no unique row ID. For a public view
// the two seats must each disclose every occurrence. For full information
// keep each occurrence once, including any extras from either seat.
pub(super) fn disclosures(first: &[Value], second: &[Value], full: bool) -> Vec<Value> {
    if first == second {
        return first.to_vec();
    }
    let (proof, candidates) = if full {
        (first, second)
    } else {
        (second, first)
    };
    let mut counts = HashMap::with_capacity(proof.len());
    for row in proof {
        *counts.entry(row).or_insert(0usize) += 1;
    }
    let mut result = if full { first.to_vec() } else { Vec::new() };
    for row in candidates {
        let shared = match counts.get_mut(row) {
            Some(n) if *n > 0 => {
                *n -= 1;
                true
            }
            _ => false,
        };
        if shared != full {
            result.push(row.clone());
        }
    }
    result
}

// Local line numbers are emitted with the delivery, never recovered from
// localized text. A placeholder may itself be a legitimate card label.
pub(super) fn captions(
    out: &mut Value,
    views: &[Value; 2],
    full: bool,
    masked: &[Vec<usize>; 2],
) -> Result<(), String> {
    let (a, b) = pair(views, "log").ok_or(super::INVALID)?;
    let messages = pair(views, "logMessages").filter(|(x, _)| x.len() == a.len());
    let mut log = Vec::with_capacity(a.len());
    let mut rows = messages.map(|_| Vec::with_capacity(a.len()));
    for (i, (corp, runner)) in a.iter().zip(b).enumerate() {
        if !corp.is_string() || !runner.is_string() {
            return Err(super::INVALID.into());
        }
        let pair = messages.map(|(x, y)| [&x[i], &y[i]]);
        let [left, right] = masked
            .each_ref()
            .map(|known| known.binary_search(&i).is_err());
        // Equal rendered strings do not authorize disclosure. They can
        // conceal different identities, handles or even different actions.
        let shared = left
            && right
            && pair.is_some_and(|[x, y]| x["message"].is_object() && x["message"] == y["message"]);
        let disclosed = match (full, left, right) {
            (true, true, true) => Some(usize::from(pair.is_some_and(|[l, r]| {
                l["cause"]["kind"] == "hidden" && r["cause"]["kind"] != "hidden"
            }))),
            (true, true, false) => Some(0),
            (true, false, true) => Some(1),
            _ => None,
        };
        let text = match disclosed {
            Some(seat) => [corp, runner][seat].clone(),
            None if shared => corp.clone(),
            None => "Decision".into(),
        };
        if let Some(rows) = &mut rows
            && let Some([x, y]) = pair
        {
            if let Some(slot) = disclosed {
                rows.push([x, y][slot].clone());
            } else if shared {
                // Keep complete shared fields only. Rendering variants are
                // presentation details, never evidence for attribution.
                let mut row = x.clone();
                let fields = row.as_object_mut().ok_or(super::INVALID)?;
                fields.retain(|k, v| k == "raw" || y.get(k) == Some(v));
                if x["cause"] != y["cause"] {
                    row["cause"] = json!({"kind":"hidden"});
                }
                rows.push(row);
            } else {
                let mut row =
                    json!({"kind":"other","message":playback::literal("Decision"),"raw":text});
                if x["cause"] != y["cause"] {
                    row["cause"] = json!({"kind":"hidden"});
                } else if let Some(cause) = x.get("cause") {
                    row["cause"] = cause.clone();
                }
                rows.push(row);
            }
        }
        log.push(text);
    }
    out["log"] = Value::Array(log);
    if let Some(rows) = rows {
        out["logMessages"] = Value::Array(rows);
    }
    Ok(())
}

// Only merge entire fields. In particular never build a named action from
// one seat's UID and the other seat's card or invocation. Omniscient views
// can retain a whole disclosed field where the other seat saw no value.
fn receipt(a: &Value, b: &Value, full: bool) -> Value {
    if a == b {
        return a.clone();
    }
    let mut out = Map::new();
    if let (Some(x), Some(y)) = (a.as_object(), b.as_object()) {
        for (k, v) in x {
            if y.get(k) == Some(v) || full && !y.contains_key(k) {
                out.insert(k.clone(), v.clone());
            }
        }
        if full {
            for (k, v) in y {
                if !x.contains_key(k) {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
    }
    let mut out = Value::Object(out);
    // A damage loss is public, but the handle from the grip belongs
    // exclusively to the Runner. Do not merge individual fields of cards.
    if a["kind"] == "damage" && a["lost"] != b["lost"] {
        out["lost"] = if full {
            b["lost"].clone()
        } else {
            a["lost"].clone()
        };
    }
    if a["cause"] != b["cause"] {
        out["cause"] = if full {
            if a["cause"]["kind"] == "hidden" {
                b["cause"].clone()
            } else {
                a["cause"].clone()
            }
        } else {
            json!({"kind":"hidden"})
        };
    }
    if a["start"] != b["start"]
        && a["start"]["server"].is_string()
        && a["start"]["server"] == b["start"]["server"]
    {
        out["start"] = if full && a["start"]["sourceId"].is_string() {
            a["start"].clone()
        } else if full && b["start"]["sourceId"].is_string() {
            b["start"].clone()
        } else {
            json!({"server":a["start"]["server"]})
        };
    }
    out
}

fn resource(a: &Value, b: &Value, full: bool) -> Value {
    const BANK: [&str; 3] = ["bankUid", "bankMessage", "bank"];
    let mut row = receipt(a, b, full);
    if full {
        // The action and the account are separate disclosures. Retiring a
        // facedown bank deliberately omits its handle even for its owner.
        // Prefer a copy over a print over a caption. Take each group
        // intact, even if the less specific seat has more display fields.
        let source = [
            "sourceUid",
            "identity",
            "sourceId",
            "sourceMessage",
            "source",
        ];
        for fields in [&source[..], &BANK[..]] {
            let disclosed = fields
                .iter()
                .find_map(|&field| [a, b].into_iter().find(|v| !v[field].is_null()))
                .unwrap_or(a);
            for &field in fields {
                if let Some(value) = disclosed.get(field) {
                    row[field] = value.clone();
                } else {
                    row.as_object_mut().unwrap().remove(field);
                }
            }
        }
        return row;
    }
    if a["bankUid"] != b["bankUid"] || a["bankMessage"] != b["bankMessage"] {
        for field in BANK {
            row.as_object_mut().unwrap().remove(field);
        }
    }
    if a["sourceId"] != b["sourceId"]
        || a["sourceUid"] != b["sourceUid"]
        || a["sourceMessage"] != b["sourceMessage"]
        || a.get("sourceMessage").is_none() && a["source"] != b["source"]
    {
        for key in ["sourceId", "sourceUid", "identity", "action"] {
            row.as_object_mut().unwrap().remove(key);
        }
        row["source"] = "Card ability".into();
        row["sourceMessage"] = json!({"key":"Card ability"});
    } else if let Some(label) = a.get("source") {
        row["source"] = label.clone();
    }
    row
}

// A pool payment and a card payment can have the same owner, amount and
// side. Match the journal legs themselves before combining disclosures.
// Only tapes that predate transaction IDs use the legacy comparison.
fn resources(views: &[Value; 2], full: bool) -> Option<Value> {
    let (a, b) = pair(views, "resources")?;
    let mut by_id = HashMap::new();
    let identified = a.iter().chain(b).any(|r| r.get("transactionId").is_some());
    if identified {
        for row in b {
            let id = row["transactionId"].as_str()?;
            if id.is_empty() || by_id.insert(id, row).is_some() {
                return None;
            }
        }
    }
    let mut rows = Vec::with_capacity(a.len());
    for (i, x) in a.iter().enumerate() {
        let y = if identified {
            by_id.remove(x["transactionId"].as_str()?)?
        } else {
            &b[i]
        };
        if [
            "at",
            "owner",
            "amount",
            "side",
            "uid",
            "kind",
            "event",
            "fundingEvent",
            "fundingAt",
            "reason",
        ]
        .iter()
        .any(|f| x[*f] != y[*f])
        {
            return None;
        }
        rows.push(resource(x, y, full));
    }
    Some(Value::Array(rows))
}

// Multiple board changes can belong to one event (a counter transfer
// records both ends). Match its public detail, never just the event ID.
// Older placements have only a target and amount. Pair identical rows
// first so a masked copy can't consume a later, fully disclosed one.
fn details(views: &[Value; 2], key: &str, full: bool) -> Option<Value> {
    let (a, b) = pair(views, key)?;
    let identified = a.iter().chain(b).any(|r| r["event"].is_string());
    if a.iter().chain(b).any(|row| {
        !row.is_object()
            || match row.get("event") {
                Some(Value::String(id)) => id.is_empty(),
                Some(value) => identified || value.as_u64().is_none_or(|n| n == 0),
                None => identified,
            }
    }) {
        return None;
    }
    if a == b {
        return Some(Value::Array(a.to_vec()));
    }
    let mut remaining: Vec<_> = b.iter().collect();
    let matched = a
        .iter()
        .map(|x| {
            let i = remaining.iter().position(|&y| y == x)?;
            Some(remaining.remove(i))
        })
        .collect::<Vec<_>>();
    let mut rows = Vec::with_capacity(a.len());
    for (x, exact) in a.iter().zip(matched) {
        if exact.is_some() {
            rows.push(x.clone());
            continue;
        }
        let i = remaining.iter().position(|y| {
            [
                "event", "at", "owner", "kind", "uid", "side", "amount", "counter", "initial",
                "host", "server", "base", "paid", "eventAt", "offset",
            ]
            .iter()
            .all(|field| x.get(*field) == y.get(*field))
        })?;
        rows.push(receipt(x, remaining.remove(i), full));
    }
    Some(Value::Array(rows))
}

// The engine emits one private inspection at one journal event. Its
// counterpart is either an explicit count or a completely masked slot.
fn look_pair<'a>(corp: &'a Value, runner: &'a Value) -> Option<(&'a Value, &'a Value)> {
    let (shown, masked) = match (corp["kind"].as_str(), runner["kind"].as_str()) {
        (Some("look"), _) if corp["side"] == "corp" => (corp, runner),
        (_, Some("look")) if runner["side"] == "runner" => (runner, corp),
        _ => return None,
    };
    (masked["kind"] == "peek" && masked["side"] == shown["side"] && masked["deck"] == shown["deck"]
        || masked["kind"] == "effect"
            && masked["type"] == "board"
            && masked["cause"]["kind"] == "hidden")
        .then_some((shown, masked))
}

fn event(corp: &Value, runner: &Value, full: bool) -> Value {
    let Some((shown, masked)) = look_pair(corp, runner) else {
        return receipt(corp, runner, full);
    };
    if full {
        return shown.clone();
    }
    let mut event = json!({
        "kind":"effect", "type":"board", "at":masked["at"], "cause":{"kind":"hidden"}
    });
    for key in ["eventId", "offset"] {
        if let Some(value) = masked.get(key) {
            event[key] = value.clone();
        }
    }
    event
}

pub(super) fn project(out: &mut Value, views: &[Value; 2], full: bool) {
    let [corp, runner] = views;
    if corp["winner"].is_string() && corp["winner"] == runner["winner"] {
        // Never compose an action from two different private views. Seat
        // ordinals are usable only when both transcripts agree below.
        for key in ["failedDraw", "reason"] {
            if corp[key] == runner[key]
                && let Some(value) = corp.get(key)
            {
                out[key] = value.clone();
            }
        }
        if let (Some(a), Some(b)) = (corp.get("flatline"), runner.get("flatline")) {
            let mut flatline = if full && b["source"].is_string() {
                b.clone()
            } else {
                a.clone()
            };
            if !full
                && a["source"] != b["source"]
                && let Some(fields) = flatline.as_object_mut()
            {
                fields.remove("source");
            }
            out["flatline"] = flatline;
        }
    }
    // The audience filter has already run on both streams. Counts and
    // caption positions describe their windows, not an event's identity.
    // Older recordings have no IDs and retain their positional checks.
    let Some((a, b)) = pair(views, "events") else {
        return;
    };
    // Event order is authoritative, unlike the ordering of receipt details.
    // Reject a mixed stream instead of letting an ID-less slot in the
    // middle fall back to an ordinal join.
    let identified = a.first().is_some_and(|r| r.get("eventId").is_some());
    let mut seen = HashSet::new();
    if !corp["eventCount"].is_number()
        || corp["eventCount"] != runner["eventCount"]
        || corp["logCount"] != runner["logCount"]
        || a.iter().zip(b).any(|(x, y)| {
            !x["kind"].is_string()
                || x.get("eventId") != y.get("eventId")
                || match x.get("eventId") {
                    Some(Value::String(id)) => !identified || id.is_empty() || !seen.insert(id),
                    Some(_) => true,
                    None => identified,
                }
                || x["at"] != y["at"]
                || x["offset"] != y["offset"]
                || x["kind"] != y["kind"] && look_pair(x, y).is_none()
        })
    {
        return;
    }
    out["events"] = Value::Array(a.iter().zip(b).map(|(x, y)| event(x, y, full)).collect());
    out["eventCount"] = corp["eventCount"].clone();
    // Only the exact same interval and source can be disclosed to observers.
    // The Archives proof below reconstructs its separate group of flips.
    if let Some(clicks) = corp
        .get("clickChanges")
        .filter(|v| v.is_array() && **v == runner["clickChanges"])
    {
        out["clickChanges"] = clicks.clone();
    }
    if let Some(stats) = corp.get("statChanges").and_then(Value::as_array)
        && let Some(other) = runner.get("statChanges").and_then(Value::as_array)
    {
        let mut changes = disclosures(stats, other, full);
        changes.retain(|v| v["stat"] != "faceup");
        out["statChanges"] = Value::Array(changes);
    }
    // The engine captured these instructions while their ice was public.
    // Never combine a private handle with another seat's log anchor.
    if let Some(cascades) = corp
        .get("cascades")
        .filter(|v| v.is_array() && **v == runner["cascades"])
    {
        out["cascades"] = cascades.clone();
    }
    if corp["winner"].is_string() && corp["winner"] == runner["winner"] {
        if let Some(award) = corp
            .get("agendaWin")
            .filter(|award| **award == runner["agendaWin"])
        {
            out["agendaWin"] = award.clone();
        }
        if corp["resultCause"] == runner["resultCause"] || full {
            let source = if full && runner["resultAction"].is_object() {
                runner
            } else {
                corp
            };
            if let Some(cause) = source.get("resultCause") {
                out["resultCause"] = cause.clone();
                if (full || corp["resultAction"] == runner["resultAction"])
                    && let Some(action) = source.get("resultAction")
                {
                    out["resultAction"] = action.clone();
                }
            }
        } else {
            out["resultCause"] = json!({"kind":"hidden"});
        }
    }
    if full && let Some(links) = runner.get("breakActivations") {
        out["breakActivations"] = links.clone();
    }
    let mut complete = corp["receipts"] == true && runner["receipts"] == true;
    if corp.get("resources").is_some() || runner.get("resources").is_some() {
        if let Some(rows) = resources(views, full) {
            out["resources"] = rows;
        } else {
            complete = false;
        }
    }
    for key in ["boardReceipts", "advancements"] {
        if corp.get(key).is_none() && runner.get(key).is_none() {
            continue;
        }
        if let Some(rows) = details(views, key, full) {
            out[key] = rows;
        } else {
            complete = false;
        }
    }
    if complete {
        out["receipts"] = true.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_audience_is_independent_of_localized_or_ambiguous_text() {
        let views = [
            json!({"log":["Opponent decision","hidden"]}),
            json!({"log":["masked","Runner decision"]}),
        ];
        let mut out = json!({});
        let audience = [vec![1], vec![0]];
        captions(&mut out, &views, true, &audience).unwrap();
        assert_eq!(out["log"], json!(["Opponent decision", "Runner decision"]));
        captions(&mut out, &views, false, &audience).unwrap();
        assert_eq!(out["log"], json!(["Decision", "Decision"]));
    }

    #[test]
    fn public_captions_follow_authorized_messages_across_locales() {
        let views = ["Corp", "Runner"].map(|side| {
            let translated = format!("Translated for {side}");
            json!({"log":[translated, "Same text"], "logMessages":[
                {"kind":"draw", "message":{"key":"Draw"}, "raw":translated},
                {"kind":"other", "message":{"key":"Show {0}","args":{"0":side}}, "raw":"Same text"}
            ]})
        });
        let mut out = json!({});
        captions(&mut out, &views, false, &Default::default()).unwrap();
        assert_eq!(out["logMessages"][0]["message"], json!({"key":"Draw"}));
        assert_eq!(out["log"][1], "Decision");
        assert!(
            out["logMessages"][1]["message"]
                .get("args")
                .is_none_or(|args| args["0"] == "Decision")
        );
    }

    #[test]
    fn grip_handles_from_damage_require_full_consent() {
        let public = json!({"kind":"damage","amount":1,"lost":[{"id":"cleaver"}]});
        let mut private = public.clone();
        private["lost"][0]["uid"] = "runner-only".into();
        assert_eq!(receipt(&public, &private, false), public);
        assert_eq!(receipt(&public, &private, true), private);
    }

    #[test]
    fn only_matched_inspections_can_share_a_public_event_id() {
        let mut views = [
            json!({"eventCount":4,"logCount":2,"events":[
                {"kind":"peek","side":"runner","deck":"rd","at":2,"offset":1,"eventId":"visible"}
            ]}),
            json!({"eventCount":4,"logCount":2,"events":[
                {"kind":"look","side":"runner","deck":"rd","at":2,"offset":1,"eventId":"visible",
                 "ids":["hidden-print"],"cause":{"kind":"event","event":"hidden-reference"}}
            ]}),
        ];
        let mut public = json!({});
        project(&mut public, &views, false);
        assert_eq!(public["events"][0]["eventId"], "visible");
        assert_eq!(public["events"][0]["offset"], 1);
        assert_eq!(public["events"][0]["cause"], json!({"kind":"hidden"}));
        assert!(!public.to_string().contains("hidden-"));
        let mut full = json!({});
        project(&mut full, &views, true);
        assert_eq!(full["events"], views[1]["events"]);

        // A different fact at the same offset must not be paired even
        // when the number of events and all other public fields agree.
        views[1]["events"][0]["eventId"] = "another".into();
        let mut unpaired = json!({});
        project(&mut unpaired, &views, false);
        assert!(unpaired.get("events").is_none());
    }

    #[test]
    fn an_event_id_is_consumed_once_even_when_the_seats_agree() {
        let event = json!({"kind":"effect","type":"board","at":1,"eventId":"one"});
        let old = json!({"kind":"effect","type":"board","at":1});
        let view = |events: Value| {
            json!({
                "logCount":1,"eventCount":2,"events":events,"receipts":true
            })
        };
        for full in [false, true] {
            let legacy = view(json!([old, old]));
            let mut out = json!({});
            project(&mut out, &[legacy.clone(), legacy.clone()], full);
            assert_eq!(out["events"], legacy["events"]);
            for mixed in [
                json!([event, event]),
                json!([event, old]),
                json!([old, event]),
            ] {
                let mut out = json!({});
                let broken = view(mixed);
                project(&mut out, &[broken.clone(), broken], full);
                assert!(out.get("events").is_none() && out.get("receipts").is_none());
            }
        }
    }

    #[test]
    fn a_visible_change_does_not_authorize_repeated_private_occurrences() {
        let change = json!({"stat":"strength","uid":"ice","side":"corp","from":2,"to":3,
            "cause":{"kind":"rule","rule":"run"}});
        let mut other = change.clone();
        other["uid"] = "other".into();
        let view = |changes: Value| {
            json!({
                "logCount":1,"eventCount":0,"events":[],"statChanges":changes
            })
        };
        let seats = [
            view(json!([change, other, change])),
            view(json!([change, other, other])),
        ];
        let mut out = json!({});
        project(&mut out, &seats, false);
        assert_eq!(out["statChanges"], json!([change, other]));
        project(&mut out, &seats, true);
        assert_eq!(out["statChanges"], json!([change, other, change, other]));
    }

    #[test]
    fn one_event_can_own_many_details_but_each_requires_a_counterpart() {
        let detail = |counter: &str| {
            json!({
                "kind":"counter","at":1,"event":"grant","uid":"card","amount":1,"counter":counter
            })
        };
        let power = detail("power");
        let virus = detail("virus");
        let mut attributed = virus.clone();
        attributed["action"] = json!({"key":"private"});
        let placement = json!({"amount":1,"uid":"target"});
        let mut named = placement.clone();
        named["source"] = json!({"id":"visible","uid":"copy"});
        let view = |details: Value, placements: Value| {
            json!({
                "logCount":1,"eventCount":1,
                "events":[{"kind":"effect","type":"board","at":1,"eventId":"grant"}],
                "receipts":true,"boardReceipts":details,"advancements":placements
            })
        };
        let mut seats = [
            view(json!([power, virus, virus]), json!([placement, named])),
            view(json!([attributed, power, virus]), json!([named, placement])),
        ];
        for full in [false, true] {
            let mut out = json!({});
            project(&mut out, &seats, full);
            assert_eq!(out["receipts"], true);
            assert_eq!(out["advancements"], seats[0]["advancements"]);
            assert_eq!(out["boardReceipts"][0], power);
            assert_eq!(out["boardReceipts"][1], virus);
            assert_eq!(
                &out["boardReceipts"][2],
                if full { &attributed } else { &virus }
            );
        }
        // A repeated power change cannot stand in for the second virus.
        // A placement on a different physical copy cannot fill a missing one.
        seats[1]["boardReceipts"][0] = power;
        seats[1]["advancements"][1]["uid"] = "other".into();
        let mut out = json!({});
        project(&mut out, &seats, false);
        for key in ["receipts", "boardReceipts", "advancements"] {
            assert!(out.get(key).is_none());
        }
    }

    #[test]
    fn observer_pairs_equal_debits_by_journal_identity_and_keeps_private_banks_separate() {
        let debit = |id: &str| {
            json!({"transactionId": id, "kind":"storedCredits",
            "side":"runner", "amount":-1, "owner":8, "fundingEvent":"boost",
            "sourceMessage":{"key":"Ability"}, "source":"Ability"})
        };
        let mut a = debit("first");
        a["sourceId"] = "first-action".into();
        let b = debit("second");
        let bank = |id: &str, uid: &str| {
            let mut row = debit(id);
            row["bankUid"] = uid.into();
            row["bankMessage"] = json!({"key":"Same title"});
            row["source"] = "Capacité".into();
            row
        };
        let mut views = [
            json!({"resources":[a,b]}),
            json!({"resources":[bank("second","copy-b"), bank("first","copy-a")]}),
        ];
        let full = resources(&views, true).unwrap();
        assert_eq!(full[0]["bankUid"], "copy-a");
        assert_eq!(full[0]["sourceId"], "first-action");
        assert_eq!(full[1]["bankUid"], "copy-b");
        let public = resources(&views, false).unwrap();
        assert_eq!(public[1]["sourceMessage"]["key"], "Ability");
        for row in public.as_array().unwrap() {
            assert!(row.get("bankUid").is_none() && row.get("bankMessage").is_none());
            assert!(row.get("sourceId").is_none());
        }
        for field in ["transactionId", "fundingEvent"] {
            let mut broken = views.clone();
            broken[1]["resources"][0][field] = "other".into();
            assert!(resources(&broken, false).is_none());
            assert!(resources(&broken, true).is_none());
        }
        views[1]["resources"][0]["transactionId"] = "first".into();
        assert!(resources(&views, true).is_none());
    }

    #[test]
    fn full_receipt_keeps_the_action_and_the_other_seats_private_bank_name() {
        let bank = json!({"bank":"Nico Campaign",
            "bankMessage":{"key":"@card","args":{"0":"Nico Campaign"}}});
        let action = json!({"sourceId":"source","source":"Source",
            "sourceMessage":{"key":"@card","args":{"0":"Source"}}});
        for (a, b) in [(&bank, &action), (&action, &bank)] {
            let full = resource(a, b, true);
            assert_eq!(full["sourceId"], action["sourceId"]);
            assert_eq!(full["sourceMessage"], action["sourceMessage"]);
            assert_eq!(full["bank"], bank["bank"]);
            assert_eq!(full["bankMessage"], bank["bankMessage"]);
            assert!(full.get("bankUid").is_none());
            let public = resource(a, b, false);
            for field in ["sourceId", "bank", "bankMessage", "bankUid"] {
                assert!(public.get(field).is_none());
            }
        }
    }

    #[test]
    fn public_payout_has_its_owner_but_no_link_to_a_concealed_copy() {
        let mut public = json!({"log":["Decision"]});
        let mut full = public.clone();
        let concealed = json!({"kind":"hidden"});
        let hidden = json!({
            "logCount":14, "eventCount":12,
            "logMessages":[{"raw":"corp gains 1 credit","cause":concealed}],
            "events":[{"kind":"effect","type":"gain","at":14,"eventId":"payout","cause":concealed}],
            "resources":[{"kind":"credits","side":"corp","owner":14,"amount":1,"cause":{"kind":"event","event":"payout"},
                "source":"Card ability","sourceMessage":{"key":"Card ability"}}]
        });
        let mut disclosed = hidden.clone();
        let action = json!({"kind":"ability","uid":"secret-copy","id":"secret-print","key":"secret-activation"});
        for k in ["events", "logMessages", "resources"] {
            disclosed[k][0]["action"] = action.clone();
        }
        for k in ["events", "logMessages"] {
            disclosed[k][0]["cause"] =
                json!({"kind":"card","uid":"secret-copy","id":"secret-print"});
        }
        disclosed["resources"][0]["source"] = "secret-card".into();
        disclosed["resources"][0]["sourceId"] = "secret-print".into();
        disclosed["resources"][0]["sourceUid"] = "secret-copy".into();
        disclosed["resources"][0]["sourceMessage"] =
            json!({"key":"@card","args":{"0":"secret-card"}});
        let views = [disclosed, hidden];
        project(&mut public, &views, false);
        project(&mut full, &views, true);
        assert_eq!(full["resources"][0]["action"], action);
        assert_eq!(public["resources"][0]["owner"], 14);
        assert_eq!(public["events"][0]["eventId"], "payout");
        assert_eq!(
            public["resources"][0]["cause"]["event"],
            public["events"][0]["eventId"]
        );
        assert_eq!(public["events"][0]["cause"], concealed);
        assert_eq!(public["events"][0]["type"], "gain");
        assert!(!public.to_string().contains("secret"));
    }
}
