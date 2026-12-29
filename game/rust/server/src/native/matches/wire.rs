//! Live caption pairs follow engine/recordedMessages.ts::visitCaptions.
//! Do this only on seat-filtered data. Never guess what an arbitrary
//! "label", "source" or "value" means from its spelling.
use serde_json::Value;

#[cfg(test)]
mod fixtures;
#[cfg(test)]
pub(super) use fixtures::{capture, checkpoint, compact, interactive, transitions};

fn omit(row: &mut Value, pairs: &[(&str, &str)]) {
    if let Some(fields) = row.as_object_mut() {
        for &(text, message) in pairs {
            if fields.get(message).is_some_and(Value::is_object) {
                fields.remove(text);
            }
        }
    }
}

fn each(value: &mut Value, key: &str, f: impl FnMut(&mut Value)) {
    if let Some(rows) = value.get_mut(key).and_then(Value::as_array_mut) {
        rows.iter_mut().for_each(f);
    }
}

fn label(row: &mut Value) {
    omit(row, &[("label", "labelMessage")]);
}

fn offer(row: &mut Value) {
    label(row);
    omit(
        row,
        &[
            ("triggerText", "triggerMessage"),
            ("pickVerb", "pickVerbMessage"),
            ("playWarning", "playWarningMessage"),
        ],
    );
    if let Some(cost) = row.get_mut("breakQuote") {
        omit(cost, &[("otherCost", "otherCostMessage")]);
    }
}

fn face(card: &mut Value) {
    each(card, "subs", label);
    each(card, "hosted", face);
}

/// Rewind points carry the same viewer-safe event as the journal. Neither
/// labels nor their consequences need a second, pre-rendered transcript.
pub(super) fn history_event(mut entry: Value) -> Value {
    omit(&mut entry, &[("raw", "message")]);
    entry
}

/// A compact history and a live board carry the same localized captions.
/// Preserve independent labels from older tapes without structured messages.
pub(super) fn history(view: &mut Value) {
    each(view, "cascades", |c| each(c, "rows", label));
    each(view, "events", |event| match event["kind"].as_str() {
        Some("psi" | "prevent") => omit(event, &[("effect", "effectMessage")]),
        Some("trace") => omit(event, &[("consequence", "consequenceMessage")]),
        _ => (),
    });
}

/// Subscriber and RPC paths share this final step. A live board is
/// self-contained. Historical tape compression also factors out links.
pub(super) fn live(view: &mut Value) -> Result<(), String> {
    let lines = super::playback::log_rows(view)?;
    let fields = view.as_object_mut().ok_or(super::INVALID)?;
    fields.remove("log");
    fields.insert("logMessages".into(), lines);
    for key in ["corp", "runner"] {
        if let Some(player) = view.get_mut(key) {
            if let Some(id) = player.get_mut("identity") {
                face(id);
            }
            for pile in ["hand", "discard", "scored", "other"] {
                each(player, pile, face);
            }
        }
    }
    each(view, "servers", |site| {
        each(site, "root", face);
        each(site, "ice", face);
    });
    each(view, "rig", face);
    if let Some(card) = view.get_mut("focus") {
        face(card);
    }
    if let Some(card) = view.get_mut("run").and_then(|r| r.get_mut("temporaryIce")) {
        face(card);
    }
    for key in ["actions", "responses", "nextActions"] {
        each(view, key, offer);
    }
    if let Some(next) = view.get_mut("nextAction") {
        offer(next);
    }
    if let Some(plan) = view.get_mut("prepare") {
        each(plan, "actions", offer);
    }
    if let Some(menu) = view.get_mut("effectChoices") {
        each(menu, "rows", |r| {
            label(r);
            omit(r, &[("warning", "warningMessage")]);
        });
    }
    each(view, "resources", |r| {
        omit(r, &[("source", "sourceMessage"), ("bank", "bankMessage")])
    });
    each(view, "choices", |c| {
        omit(c, &[("value", "valueMessage"), ("effect", "effectMessage")])
    });
    each(view, "pickSteps", |p| {
        omit(p, &[("task", "taskMessage"), ("zone", "zoneMessage")])
    });
    history(view);
    for (key, pairs) in [
        (
            "pickGroup",
            &[
                ("commit", "commitMessage"),
                ("remainder", "remainderMessage"),
            ][..],
        ),
        (
            "psiBid",
            &[("match", "matchMessage"), ("differ", "differMessage")],
        ),
        ("funding", &[("reason", "reasonMessage")]),
        ("priorAccess", &[("summary", "summaryMessage")]),
        ("traceBid", &[("consequence", "consequenceMessage")]),
    ] {
        if let Some(row) = view.get_mut(key) {
            omit(row, pairs);
        }
    }
    Ok(())
}

#[test]
fn localized_actions_and_costs_keep_distinct_targets_and_capabilities() {
    use serde_json::json;
    let mut view = json!({
        "actions":[{"key":"sealed-a","label":"Pay","labelMessage":{"key":"Pay"},
            "creditCost":2,"target":"hand1","breakQuote":{"otherCost":"a card","otherCostMessage":{"key":"a card"}}}],
        "servers":[{"label":"Server 3","id":"remote3","root":[],"ice":[]}],
        "events":[{"kind":"damage","source":"snare"}],
        "log":["Runner pays 2 credits"],"logMessages":[{"kind":"economy","message":{"key":"Runner pays {0} credits","args":{"0":2}}}]
    });
    live(&mut view).unwrap();
    assert_eq!(
        view["actions"][0],
        json!({"key":"sealed-a","labelMessage":{"key":"Pay"},
        "creditCost":2,"target":"hand1","breakQuote":{"otherCostMessage":{"key":"a card"}}})
    );
    assert_eq!(view["servers"][0]["label"], "Server 3");
    assert_eq!(view["events"][0]["source"], "snare");
    assert!(view.get("log").is_none());
    assert!(view["logMessages"][0].get("raw").is_none());
}
