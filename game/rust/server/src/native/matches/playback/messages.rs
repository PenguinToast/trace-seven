//! Restore compact server captions for finished boards, legacy replay files,
//! and plain log requests. v2/v3 keep the language-independent messages.
mod disclosure;
use super::INCOMPLETE;
use serde_json::{Value, json};

type Result<T> = std::result::Result<T, String>;

// engine/messageFormat.ts. Interpolate exactly once. A card title or player
// name containing braces must not become another template.
pub(in crate::native::matches) fn english(message: &Value) -> Result<String> {
    let key = message["key"].as_str().ok_or(INCOMPLETE)?;
    let Some(args) = message.get("args") else {
        return Ok(key.into());
    };
    let args = args.as_object().ok_or(INCOMPLETE)?;
    match key {
        "@legacy" | "@card" => {
            return args
                .get("0")
                .and_then(Value::as_str)
                .map(String::from)
                .ok_or_else(|| INCOMPLETE.into());
        }
        "@join" => {
            let sep = args
                .get("separator")
                .and_then(Value::as_str)
                .ok_or(INCOMPLETE)?;
            let mut parts = Vec::new();
            for i in 0..args.len() - 1 {
                parts.push(english(args.get(&i.to_string()).ok_or(INCOMPLETE)?)?);
            }
            return Ok(parts.join(sep));
        }
        _ => (),
    }
    let mut out = String::new();
    let mut rest = key;
    while let Some((prefix, tail)) = rest.split_once('{') {
        out.push_str(prefix);
        if let Some((name, suffix)) = tail.split_once('}')
            && let Some(value) = args.get(name)
        {
            match value {
                Value::String(text) => out.push_str(text),
                Value::Number(n) => out.push_str(&n.to_string()),
                Value::Object(_) => out.push_str(&english(value)?),
                _ => return Err(INCOMPLETE.into()),
            }
            if out.len() > 32 * 1024 {
                return Err(INCOMPLETE.into());
            }
            rest = suffix;
        } else {
            out.push('{');
            rest = tail;
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// Native and archived seat projections meet here. Only turn dividers
/// need an English rendering to check their ordinal and side on the wire.
pub(super) fn canonical(entry: &mut Value) -> Result<()> {
    trace7_archive::board_fields::transcript_row(entry).map_err(|_| INCOMPLETE)?;
    if !disclosure::valid(entry) {
        return Err(INCOMPLETE.into());
    }
    if let Some(turn) = entry.get("turn") {
        let raw = english(&entry["message"])?;
        let n = turn.as_u64().ok_or(INCOMPLETE)?;
        let side = super::seat(&entry["side"])?;
        if !raw.eq_ignore_ascii_case(&format!("Turn {n} · {side}")) {
            return Err(INCOMPLETE.into());
        }
    }
    Ok(())
}

/// Expanded views and plain text derive their companion from the same
/// message. A compact input cannot supply a competing English caption.
pub(in crate::native::matches) fn line(mut entry: Value) -> Result<Value> {
    if entry.get("raw").is_some() {
        return Err(INCOMPLETE.into());
    }
    canonical(&mut entry)?;
    entry["raw"] = Value::String(english(&entry["message"])?);
    Ok(entry)
}

#[cfg(test)]
#[test]
fn native_and_browser_readers_agree_on_transcript_rows() {
    let cases: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/engine/transcriptRows.json"
    )))
    .unwrap();
    for case in cases["valid"].as_array().unwrap() {
        let expanded = line(case["row"].clone()).unwrap();
        assert_eq!(expanded["raw"], case["english"]);
        let mut expected = case["row"].clone();
        expected.as_object_mut().unwrap().remove("variant");
        let mut view = json!({"log":[case["english"]],"logMessages":[expanded]});
        super::super::wire::live(&mut view).unwrap();
        assert_eq!(view, json!({"logMessages":[expected]}));
        assert_eq!(super::log_rows(&view).unwrap()[0], expected);
    }
    for row in cases["invalid"].as_array().unwrap() {
        assert!(line(row.clone()).is_err(), "{row}");
        let mut view = json!({"logMessages":[row]});
        if row.get("raw").is_some() {
            view["log"] = json!(["Keep hand"]);
        }
        assert!(super::super::wire::live(&mut view).is_err(), "{row}");
        assert!(super::log_rows(&view).is_err(), "{row}");
    }
}

// Only visit reversible caption pairs. A server's label, a card's title
// and the physical source of a receipt are independent fields.
fn captions(value: &mut Value) -> Result<()> {
    match value {
        Value::Object(fields) => {
            for (msg, key) in [
                ("labelMessage", "label"),
                ("valueMessage", "value"),
                ("effectMessage", "effect"),
                ("sourceMessage", "source"),
                ("bankMessage", "bank"),
                ("matchMessage", "match"),
                ("differMessage", "differ"),
                ("summaryMessage", "summary"),
                ("consequenceMessage", "consequence"),
            ] {
                if let Some(data) = fields.get(msg) {
                    fields.insert(key.into(), Value::String(english(data)?));
                }
            }
            for (key, item) in fields {
                if !key.ends_with("Message") && key != "message" {
                    captions(item)?;
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                captions(item)?;
            }
        }
        _ => (),
    }
    Ok(())
}

fn ordinal<'a>(entries: &'a Value, count: Option<u64>, at: &Value) -> Option<&'a Value> {
    let rows = entries.as_array()?;
    let offset = count?.checked_sub(at.as_u64()?)?;
    rows.get(
        rows.len()
            .checked_sub(usize::try_from(offset).ok()?)?
            .checked_sub(1)?,
    )
}

// Opaque event IDs survive omissions and rewinds. Only a legacy event
// without an ID can be addressed by an ordinal. Never resolve an absent
// or ambiguous reference using the position of another visible card.
fn event<'a>(entries: &'a Value, count: Option<u64>, reference: &Value) -> Option<&'a Value> {
    if let Some(id) = reference.as_str() {
        let mut matches = entries.as_array()?.iter().filter(|e| e["eventId"] == id);
        let found = matches.next()?;
        return (!id.is_empty() && matches.next().is_none()).then_some(found);
    }
    ordinal(entries, count, reference).filter(|e| e.get("eventId").is_none())
}

// Links are meaningful only in their own audience's window. A missing
// source must never be recovered from another board or a later disclosure.
fn source(row: &mut Value, id: &str, cause: &Value) -> Result<()> {
    if row.get("via").is_none() {
        return Ok(());
    }
    let uid = if id == "id" { "uid" } else { "sourceUid" };
    if cause["kind"] != "card"
        || !cause["id"].is_string()
        || row.get(id).is_some()
        || row.get(uid).is_some()
        || row.get("identity").is_some()
    {
        return Err(INCOMPLETE.into());
    }
    row[id] = cause["id"].clone();
    match row["via"].as_str() {
        Some("card") => (),
        Some("identity") => row["identity"] = cause["id"].clone(),
        Some("copy") if cause["uid"].is_string() => row[uid] = cause["uid"].clone(),
        Some("bank") if cause["uid"].is_string() && row.get("bankUid").is_none() => {
            row["bankUid"] = cause["uid"].clone()
        }
        _ => return Err(INCOMPLETE.into()),
    }
    row.as_object_mut().ok_or(INCOMPLETE)?.remove("via");
    Ok(())
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Links {
    Pack,
    Expand,
}

fn compact_source(row: &mut Value, id: &str, cause: &Value) {
    let uid = if id == "id" { "uid" } else { "sourceUid" };
    if row.get("via").is_some()
        || cause["kind"] != "card"
        || !cause["id"].is_string()
        || row[id] != cause["id"]
        || row.get(uid).is_some() && (!row[uid].is_string() || row[uid] != cause["uid"])
        || row.get("identity").is_some()
            && (row["identity"] != cause["id"] || row.get(uid).is_some())
    {
        return;
    }
    let via = if row.get("identity").is_some() {
        "identity"
    } else if row.get(uid).is_some() {
        "copy"
    } else if cause["uid"].is_string() && row["bankUid"] == cause["uid"] {
        "bank"
    } else {
        "card"
    };
    if let Some(fields) = row.as_object_mut() {
        fields.insert("via".into(), via.into());
        fields.remove(id);
        fields.remove(uid);
        fields.remove("identity");
        if via == "bank" {
            fields.remove("bankUid");
        }
    }
}

pub(super) fn compact_links(view: &mut Value) -> Result<()> {
    links(view, Links::Pack)
}

fn links(view: &mut Value, mode: Links) -> Result<()> {
    let map = |row: &mut Value, id: &str, cause: &Value| match mode {
        Links::Expand => source(row, id, cause),
        Links::Pack => {
            compact_source(row, id, cause);
            Ok(())
        }
    };
    let log_count = view["logCount"].as_u64();
    let count = view["eventCount"].as_u64();
    let mut resources = view.get_mut("resources").map(Value::take);
    if let Some(rows) = resources.as_mut().and_then(Value::as_array_mut) {
        for row in rows {
            if (mode == Links::Expand && row.get("via").is_none())
                || (mode == Links::Pack && row.get("sourceId").is_none())
            {
                continue;
            }
            let cause = if row["cause"]["kind"] == "event" {
                event(&view["events"], count, &row["cause"]["event"]).map(|e| &e["cause"])
            } else if let Some(cause) = row.get("cause") {
                Some(cause)
            } else if row.get("transactionId").is_none() && row["fundingEvent"].is_null() {
                // Only pre-journal tapes used the caption number as evidence
                // of a source. A native payment with no visible cause must
                // carry its authorized source independently.
                ordinal(&view["logMessages"], log_count, &row["owner"]).map(|e| &e["cause"])
            } else {
                None
            };
            let Some(cause) = cause else {
                if mode == Links::Expand {
                    return Err(INCOMPLETE.into());
                }
                continue;
            };
            let cause = cause.clone();
            map(row, "sourceId", &cause)?;
        }
    }
    if let Some(rows) = resources {
        view["resources"] = rows;
    }
    let mut events = view.get_mut("events").map(Value::take);
    if let Some(rows) = events.as_mut().and_then(Value::as_array_mut) {
        for e in rows {
            let cause = if count.is_some() || !e["offset"].is_null() {
                &e["cause"]
            } else {
                ordinal(&view["logMessages"], log_count, &e["at"])
                    .map_or(&Value::Null, |line| &line["cause"])
            }
            .clone();
            let id = if matches!(e["kind"].as_str(), Some("prevent" | "psi" | "trace")) {
                "id"
            } else {
                "source"
            };
            map(e, id, &cause)?;
            if e["kind"] == "run" {
                if let Some(start) = e.get_mut("start") {
                    map(start, "sourceId", &cause)?;
                }
                for key in ["break", "replacement"] {
                    if let Some(detail) = e.get_mut(key).and_then(|d| d.get_mut("source")) {
                        map(detail, "id", &cause)?;
                    }
                }
            }
            if matches!(e["kind"].as_str(), Some("run" | "successfulRun"))
                && let Some(outcome) = e.get_mut("outcome")
            {
                map(outcome, "sourceId", &cause)?;
            }
            if e["kind"] == "trash"
                && e["role"].is_string()
                && cause["kind"] == "entry"
                && cause["at"].is_u64()
            {
                if mode == Links::Pack && e["owner"] == cause["at"] {
                    e.as_object_mut().ok_or(INCOMPLETE)?.remove("owner");
                } else if mode == Links::Expand && e.get("owner").is_none() {
                    e["owner"] = cause["at"].clone();
                }
            }
        }
    }
    if let Some(rows) = events {
        view["events"] = rows;
    }
    Ok(())
}

pub(in crate::native::matches) fn expand(view: &mut Value) -> Result<()> {
    let lines = view
        .get_mut("logMessages")
        .and_then(Value::as_array_mut)
        .ok_or(INCOMPLETE)?;
    let mut text = Vec::with_capacity(lines.len());
    for entry in lines {
        *entry = line(entry.take())?;
        text.push(entry["raw"].clone());
    }
    view["log"] = Value::Array(text);
    view["actions"] = json!([]);
    captions(view)?;
    links(view, Links::Expand)
}

#[cfg(all(test, feature = "replay-audit"))]
#[test]
#[ignore = "requires a private offline snapshot and verifyFacts.mjs --expanded proofs on stdin"]
fn expanded_archive_disclosures() {
    trace7_archive::verify_replay_expansion(expand);
}
