//! Historical English is data at this boundary. Promotion of older English
//! strings to today's translated templates belongs to the browser importer.
use super::*;

fn roundtrip(raw: &str, message: Value, kind: &str, side: Option<&str>) -> Value {
    let mut line = json!({"kind":kind,"raw":raw,"message":message});
    if let Some(side) = side {
        line["side"] = side.into();
    }
    let mut saved = playback::log_rows(&json!({"log":[raw],"logMessages":[line]})).unwrap();
    let restored = playback::messages::line(saved[0].take()).unwrap();
    line["raw"] = playback::messages::english(&line["message"])
        .unwrap()
        .into();
    assert_eq!(restored, line);
    restored
}

// replayLogPhrases:8
#[test]
fn historical_puzzles_scouting_and_outcomes_use_the_authorized_messages() {
    for (raw, parts) in [
        (
            "Puzzle · Open Pit",
            json!([{"key":"Puzzle"},{"key":"Open Pit"}]),
        ),
        (
            "Puzzle · Third from the Top",
            json!([{"key":"Puzzle"},{"key":"Third from the Top"}]),
        ),
        (
            "Scouted HQ · Skunkworks",
            json!([{"key":"Scouted {server}","args":{"server":{"key":"HQ"}}},{"key":"Skunkworks"}]),
        ),
        (
            "Scouted R&D · Main ice · sentry",
            json!([{"key":"Scouted {server}","args":{"server":{"key":"R&D"}}},{"key":"Main ice"},{"key":"sentry"}]),
        ),
        (
            "runner wins · Mission complete",
            json!([{"key":"{0} wins","args":{"0":{"key":"Runner"}}},{"key":"Mission complete"}]),
        ),
        (
            "corp wins · Agenda points",
            json!([{"key":"{0} wins","args":{"0":{"key":"Corp"}}},{"key":"Agenda points"}]),
        ),
        (
            "corp wins · Project scored",
            json!([{"key":"{0} wins","args":{"0":{"key":"Corp"}}},{"key":"Project scored"}]),
        ),
    ] {
        let mut message = json!({"key":"@join","args":{"separator":" · "}});
        for (i, part) in parts.as_array().unwrap().iter().enumerate() {
            message["args"][i.to_string()] = part.clone();
        }
        roundtrip(
            raw,
            message,
            if raw.contains(" wins · ") {
                "result"
            } else {
                "other"
            },
            None,
        );
    }
    for raw in [
        "Open Pit",
        "Player supplied title",
        "Palisade · Bankhar · 1 net damage instead.",
        "Hedge Fund · Bankhar · 1 net damage instead.",
    ] {
        assert_eq!(
            playback::literal(raw),
            json!({"key":"@legacy","args":{"0":raw}})
        );
    }
}

// replayLogPhrases:38
#[test]
fn historical_singular_credit_spelling_is_preserved_in_both_message_formats() {
    let raw = "Pantograph · gain 1 credits";
    let old = playback::literal(raw);
    assert_eq!(old["key"], "@legacy");
    let line = roundtrip(raw, old, "economy", Some("runner"));
    let promoted = json!({"key":"@join","args":{"separator":" · ","0":{"key":"@card","args":{"0":"Pantograph"}},"1":{"key":"gain 1 credits"}}});
    let restored = roundtrip(raw, promoted, "economy", Some("runner"));
    for field in ["raw", "kind", "side"] {
        assert_eq!(line[field], restored[field])
    }
    let custom = "Player supplied title · gain 1 credits";
    assert_eq!(
        playback::literal(custom),
        json!({"key":"@legacy","args":{"0":custom}})
    );
}
