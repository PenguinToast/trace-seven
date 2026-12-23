//! Rendering translations belongs to the browser. The replay boundary
//! must retain the original text and interpolate a literal at most once.
use super::*;
use crate::native::matches::playback::messages::english;

#[test]
fn recovered_captions_preserve_literal_tokens_and_card_identity() {
    let file =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/legacyCardCaptions.json");
    let captions: serde_json::Map<String, Value> =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let literal = "Conduit $& {1}";
    const CONDUIT: &str = "Add a virus counter to Conduit? Each counter adds 1 access when you use Conduit to run R&D.";
    for key in captions.keys().map(String::as_str).chain([CONDUIT]) {
        let mut old = json!({"key":key});
        let mut expected = key.to_string();
        for name in ["credits", "0"] {
            let field = format!("{{{name}}}");
            if key.contains(&field) {
                old["args"][name] = literal.into();
                expected = expected.replace(&field, literal);
            }
        }
        assert_eq!(english(&old).unwrap(), expected);
    }
    let message = json!({"key":"Choose {0} for {1}","args":{"0":{"key":"@card","args":{"0":"Tithe"}},"1":"Draw · $& {0}"}});
    let restored: Value = serde_json::from_slice(&serde_json::to_vec(&message).unwrap()).unwrap();
    assert_eq!(
        english(&restored).unwrap(),
        "Choose Tithe for Draw · $& {0}"
    );
    assert_eq!(restored["args"]["0"]["key"], "@card");
    for (message, expected) in [
        (json!({"key":"@legacy","args":{"0":"2 cr"}}), "2 cr"),
        (json!({"key":"gain 1 credits"}), "gain 1 credits"),
        (json!({"key":"earn {0} cr","args":{"0":"2"}}), "earn 2 cr"),
        (
            json!({"key":"Add a virus to {card}?","args":{"card":{"key":"@card","args":{"0":"Conduit"}}}}),
            "Add a virus to Conduit?",
        ),
        (
            json!({"key":"Break {0} · {1}₡","args":{"0":{"key":"@legacy","args":{"0":"any number"}},"1":"3"}}),
            "Break any number · 3₡",
        ),
    ] {
        assert_eq!(english(&message).unwrap(), expected);
    }
}
