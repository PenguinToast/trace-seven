//! Older replay captions can arrive as literal English, partially localized
//! messages or complete templates. The client owns promotion. The server must
//! preserve each authorized representation and never infer private move data.
use super::*;

fn checked(raw: &str, message: Value) {
    for perspective in ["runner", "omni"] {
        let saved = playback_move("runner", perspective, "choice", raw, Some(message.clone()));
        assert_eq!(
            saved,
            json!({"kind":"legacy","actor":"runner","message":message})
        );
        assert_eq!(messages::english(&saved["message"]).unwrap(), raw);
        assert_eq!(
            playback_move(
                "runner",
                perspective,
                "choice",
                raw,
                saved.get("message").cloned()
            ),
            saved
        );
    }
    assert_eq!(
        playback_move("runner", "corp", "choice", raw, Some(message)),
        json!({"kind":"private","actor":"runner"})
    );
}

fn card(name: &str) -> Value {
    json!({"key":"@card","args":{"0":name}})
}

fn joined(a: Value, b: Value) -> Value {
    json!({"key":"@join","args":{"0":a,"1":b,"separator":" · "}})
}

// historicalActions:7
#[test]
fn replay_action_prices_targets_and_nested_captions_keep_their_recorded_spelling() {
    for text in [
        "Shuffle a card from HQ into R&D?",
        "Shuffle a card from Archives into R&D?",
        "Prevent 1 net damage for 3 credits and a power counter?",
        "Both · gain then draw",
        "Both · draw then gain",
    ] {
        checked(text, json!({"key":text}));
    }
    checked(
        "Choose · Both · gain then draw",
        joined(
            json!({"key":"Choose"}),
            json!({"key":"Both · gain then draw"}),
        ),
    );
    for name in ["Freedom of Information", "End of the Line"] {
        checked(
            &format!("Access · {name}"),
            json!({"key":"Access · {0}","args":{"0":card(name)}}),
        );
    }
    checked(
        "Draw a card before your mandatory draw?",
        json!({"key":"Draw {0} before your mandatory draw?","args":{"0":{"key":"a card"}}}),
    );
    for (amount, name) in [(3, "Cerebral Overwriter"), (4, "Byte!")] {
        checked(
            &format!("Pay {amount} credits to trigger {name}?"),
            json!({"key":"Pay {0} to trigger {1}?","args":{"0":{"key":"{n} credits","args":{"n":amount}},"1":card(name)}}),
        );
    }
    checked(
        "Resolve 2 net damage",
        json!({"key":"Resolve {0}","args":{"0":{"key":"{0} net damage","args":{"0":"2"}}}}),
    );
    for n in ["0", "3"] {
        checked(
            &format!("Trash · {n} cr"),
            joined(
                json!({"key":"Trash"}),
                json!({"key":"{0} cr","args":{"0":n}}),
            ),
        );
    }
    checked(
        "Bypass Palisade? Spending the last counter removes Malandragem from the game.",
        json!({"key":"Bypass {0}?{1}","args":{"0":card("Palisade"),"1":{"key":" {0}","args":{"0":{"key":"Spending the last counter removes {0} from the game.","args":{"0":card("Malandragem")}}}}}}),
    );
    checked(
        "Access · Manegarm Skunkworks · trash 2 cards from grip to trash this card",
        json!({"key":"@join","args":{"0":{"key":"Access"},"1":card("Manegarm Skunkworks"),"2":{"key":"trash 2 cards from grip to trash this card"},"separator":" · "}}),
    );
}

// historicalActions:38
#[test]
fn unknown_prices_private_targets_and_literal_slots_never_become_move_arguments() {
    for raw in [
        "Access · Name of Player",
        "Pay 4 credits to trigger Cerebral Overwriter?",
        "Pay 3 credits to trigger unknown target?",
        "Resolve secret net damage",
        "Both · custom ordering",
        "Shuffle a card from another private zone into R&D?",
    ] {
        let expected = json!({"key":"@legacy","args":{"0":raw}});
        assert_eq!(
            playback_move("runner", "runner", "choice", raw, None)["message"],
            expected
        );
        checked(raw, expected);
    }
    checked(
        "Prevent 1 net damage for 3 credits and a power counter?",
        json!({"key":"Prevent {0}","args":{"0":"1 net damage for 3 credits and a power counter?"}}),
    );
    let raw = "Access · Freedom of Information";
    let message = literal(raw);
    let line = json!({"kind":"text","raw":raw,"message":message});
    let mut saved = log_rows(&json!({"log":[raw],"logMessages":[line]}), false).unwrap();
    assert_eq!(messages::line(saved[0].take()).unwrap(), line);
}

// historicalActions:51
#[test]
fn older_partial_and_promoted_breaker_prices_render_the_same_without_changing_the_payload() {
    let raw = "Break any number · 2 cr";
    let price = json!({"key":"{0} cr","args":{"0":"2"}});
    checked(raw, literal(raw));
    checked(
        raw,
        json!({"key":"Break {0} · {1}","args":{"0":literal("any number"),"1":price}}),
    );
    checked(raw, joined(json!({"key":"Break any number"}), price));
}
