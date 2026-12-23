use serde::Deserialize;
use serde_json::{Value, json};
use trace7_formats::Registration;

fn valid(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Registration>(bytes).is_ok()
}

fn decks() -> Value {
    serde_json::from_str(include_str!("../../../data/decks.json")).unwrap()
}

fn accepts(deck: &Value) -> bool {
    valid(&serde_json::to_vec(deck).unwrap())
}

#[test]
fn every_starter_side_requires_the_published_counts_even_after_renaming() {
    for (id, template) in decks().as_object().unwrap() {
        assert!(accepts(template), "{id}");
        if matches!(template["format"].as_str(), Some("starter" | "boosted")) {
            let mut draft = template.clone();
            draft["name"] = json!("Learning");
            assert!(accepts(&draft));
            *draft["cards"]
                .as_object_mut()
                .unwrap()
                .values_mut()
                .next()
                .unwrap() = json!(6);
            assert!(!accepts(&draft));
        }
    }
}

#[test]
fn the_fifth_three_pointer_is_only_illegal_in_startup() {
    // Same legal swap as the deck builder's current-format checks.
    let mut deck = decks()["built"].take();
    deck["format"] = json!("startup");
    deck["identity"] = json!("nbn_reality_plus");
    let cards = deck["cards"].as_object_mut().unwrap();
    cards.remove("offworld_office");
    cards.remove("seamless_launch");
    cards.insert("next_big_thing".into(), json!(2));
    cards.insert("tithe".into(), json!(3));
    cards.insert("amaze_amusements".into(), json!(3));
    assert!(accepts(&deck));
    for (id, change) in [
        ("orbital_superiority", -1),
        ("superconducting_hub", -1),
        ("send_a_message", 1),
        ("predictive_planogram", 1),
    ] {
        deck["cards"][id] = json!(deck["cards"][id].as_i64().unwrap() + change);
    }
    assert!(!accepts(&deck));
    deck["format"] = json!("standard");
    assert!(accepts(&deck));
    deck["cards"]["seamless_launch"] = json!(1);
    deck["cards"]["offworld_office"] = json!(1);
    assert!(!accepts(&deck));
}

fn singleton(side: &str, identity: &str, fillers: usize) -> Value {
    let pool: Vec<Value> = serde_json::from_str(include_str!("../../../data/cards.json")).unwrap();
    let mut deck =
        json!({"format":"open", "name":"Singleton", "side":side, "identity":identity, "cards":{}});
    for card in pool
        .iter()
        .filter(|card| {
            card["side"] == side
                && card["influence"].is_number()
                && card["type"] != "agenda"
                && card["type"] != "identity"
        })
        .take(fillers)
    {
        deck["cards"][card["id"].as_str().unwrap()] = json!(1);
    }
    deck
}

#[test]
fn singleton_limits_and_two_distinct_agendas_per_faction() {
    let mut nova = singleton("runner", "nova_initiumia_catalyst_impetus", 40);
    assert!(accepts(&nova));
    *nova["cards"]
        .as_object_mut()
        .unwrap()
        .values_mut()
        .next()
        .unwrap() = json!(2);
    assert!(!accepts(&nova));

    let mut deck = singleton("corp", "ampere_cybernetics_for_anyone", 35);
    for id in [
        "above_the_law",
        "azef_protocol",
        "architect_deployment_test",
        "lightning_laboratory",
        "artificial_cryptocrash",
        "embedded_reporting",
        "blood_in_the_water",
        "flower_sermon",
        "cyberdex_sandbox",
        "offworld_office",
    ] {
        deck["cards"][id] = json!(1);
    }
    assert!(accepts(&deck));
    deck["cards"]
        .as_object_mut()
        .unwrap()
        .remove("offworld_office");
    deck["cards"]["longevity_serum"] = json!(1);
    assert!(!accepts(&deck));
}

#[test]
fn raw_and_preparsed_submissions_both_require_a_single_deck_object() {
    let deck = decks()["starter-runner"].take();
    let tuple = json!([
        deck["name"],
        deck["format"],
        deck["side"],
        deck["identity"],
        deck["cards"],
        deck["plan"]
    ]);
    assert!(accepts(&deck));
    assert!(Registration::deserialize(&deck).is_ok());
    assert!(!accepts(&tuple));
    assert!(Registration::deserialize(&tuple).is_err());
    assert!(!valid(format!("{deck} {deck}").as_bytes()));
}

#[test]
fn malformed_quantities_and_escaped_duplicate_keys_cannot_override_a_legal_list() {
    let mut deck = decks()["docklands"].take();
    let raw = deck.to_string();
    let count = r#""sure_gamble":3"#;
    for invalid in [
        raw.replace(count, r#""sure_gamble":4,"\u0073ure_gamble":3"#),
        raw.replace(count, r#""sure_gamble":2.5"#),
        raw.replace(count, r#""sure_gamble":"3""#),
        raw.replace(r#""name":"#, r#""\u006eame":"first","name":"#),
        raw.replace("On Foot", r#"\ud800"#),
    ] {
        assert!(!valid(invalid.as_bytes()));
    }
    assert!(valid(
        raw.replace(count, r#""\u0073ure_gamble":3e0"#).as_bytes()
    ));
    deck["name"] = json!("🂡".repeat(60));
    assert!(accepts(&deck));
    deck["name"] = json!("🂡".repeat(61));
    assert!(!accepts(&deck));
    deck["name"] = json!("\u{feff}\t ");
    assert!(!accepts(&deck));
}

#[test]
fn influence_and_the_requested_pool_are_independent_of_the_format_label() {
    let mut deck = decks()["conduit"].take();
    deck["cards"]["conduit"] = json!(deck["cards"]["conduit"].as_u64().unwrap() + 1);
    assert!(!accepts(&deck));
    let mut deck = decks()["built"].take();
    for format in [
        "startup",
        "standard",
        "history:standard-vantage_point:",
        "reboot",
        "unknown",
    ] {
        deck["format"] = json!(format);
        assert!(!accepts(&deck), "{format}");
    }
    for format in ["core", "system_gateway", "open", "unlimited"] {
        deck["format"] = json!(format);
        assert!(accepts(&deck), "{format}");
    }
}
