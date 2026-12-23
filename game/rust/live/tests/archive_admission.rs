//! The workshop includes special products and patched printings that cannot
//! be registered in Unlimited. Resolve each list against its original prints.
#![cfg(feature = "manual")]
use serde::Deserialize;
use serde_json::Value;
use trace7_formats::{PublicEdition, Registration};
use trace7_rules::{definition, id};

#[derive(Deserialize)]
struct Printing<'a> {
    id: &'a str,
    set: &'a str,
}

#[test]
fn unlimited_admits_every_constructed_print_and_excludes_special_products_and_reboot() {
    let unlimited = PublicEdition::open("unlimited").unwrap();
    for (cards, reboot) in [
        (include_str!("../../../data/cards.json"), false),
        (include_str!("../../../data/historicalCards.json"), false),
        (include_str!("../../../data/rebootCards.json"), true),
    ] {
        for p in serde_json::from_str::<Vec<Printing<'_>>>(cards).unwrap() {
            if matches!(
                p.id,
                "the_catalyst_convention_breaker" | "the_syndicate_profit_over_principle"
            ) {
                continue;
            }
            let special = matches!(
                p.set,
                "terminal_directive_campaign" | "draft" | "napd_multiplayer"
            );
            assert_eq!(unlimited.includes(p.id), !reboot && !special, "{}", p.id);
            if !reboot && !special {
                assert!(definition(id(p.id).unwrap()).is_some(), "{}", p.id);
            }
        }
    }
}

fn accepts(deck: &Value) -> bool {
    serde_json::from_slice::<Registration>(&serde_json::to_vec(deck).unwrap()).is_ok()
}

#[test]
fn core_set_factions_are_unlimited_decks_even_when_a_print_has_been_replaced() {
    let lists: Value =
        serde_json::from_str(include_str!("../../../data/originalDecks.json")).unwrap();
    let sets: Value = serde_json::from_str(include_str!("../../../data/setIndex.json")).unwrap();
    for (name, deck) in lists.as_object().unwrap() {
        assert!(accepts(deck), "{name}");
        let mut open = deck.clone();
        open["format"] = "open".into();
        assert!(!accepts(&open), "{name}");
        for name in std::iter::once(deck["identity"].as_str().unwrap()).chain(
            deck["cards"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str),
        ) {
            let printed = id(name).unwrap().card();
            assert!(
                printed.set == "core_set"
                    || sets["reprints"][name]
                        .as_array()
                        .is_some_and(|sets| sets.iter().any(|s| s == "core_set")),
                "{name}"
            );
        }
    }
    // Isolate Custom Biotics’ faction ban from the size and influence checks.
    let mut biotics = lists["original-haas-bioroid"].clone();
    biotics["identity"] = "custom_biotics_engineered_for_success".into();
    assert!(accepts(&biotics));
    biotics["cards"]["snare"] = 1.into();
    assert!(!accepts(&biotics));
}
