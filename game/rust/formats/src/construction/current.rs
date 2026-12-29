//! Real registrations at the boundary between the list picker and admission.
use super::*;
use serde_json::Value;

fn starters() -> HashMap<&'static str, Deck<'static>> {
    serde_json::from_str(include_str!("../../../../data/decks.json")).unwrap()
}

fn series(books: &[&str], formats: &[&str]) -> BTreeMap<String, String> {
    let mut by_faction = BTreeMap::new();
    for book in books {
        let templates: HashMap<String, Value> = serde_json::from_str(book).unwrap();
        for (name, mut entry) in templates {
            let fields = entry.as_object_mut().unwrap();
            for key in ["opening", "watch", "counter"] {
                fields.remove(key);
            }
            let bytes = serde_json::to_vec(&entry).unwrap();
            let mut deck: Deck = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(deck.format, formats[0]);
            for &format in formats {
                deck.format = format.into();
                assert!(CATALOG.accepts(&deck), "{name} in {format}");
            }
            let identity = &CATALOG.cards[deck.identity.as_ref()];
            assert!(
                by_faction
                    .insert(identity.faction.to_owned(), deck.identity.into_owned())
                    .is_none()
            );
        }
    }
    by_faction
}

#[test]
fn sparring_lists_cover_every_faction_and_offer_distinct_identities() {
    let main = series(
        &[
            include_str!("../../../../data/sparringCorp.json"),
            include_str!("../../../../data/sparringRunner.json"),
        ],
        &["standard", "core", "startup"],
    );
    assert_eq!(
        main.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "anarch",
            "criminal",
            "haas_bioroid",
            "jinteki",
            "nbn",
            "shaper",
            "weyland_consortium"
        ]
    );
    let advanced = series(
        &[include_str!("../../../../data/advancedSparring.json")],
        &["standard"],
    );
    assert!(advanced.keys().eq(main.keys()));
    assert!(advanced.values().all(|id| !main.values().any(|v| v == id)));
    let startup = series(
        &[include_str!("../../../../data/startupSparring.json")],
        &["startup"],
    );
    assert!(startup.keys().eq(main.keys()));
    for (faction, id) in startup {
        assert_ne!(main[&faction], id);
        assert_ne!(advanced[&faction], id);
    }
}

fn current(format: &str) -> Rules<'_> {
    Rules {
        catalog: &CATALOG,
        format,
        edition: None,
    }
}

#[test]
fn competitive_bans_cover_identities_and_leave_the_open_pool_intact() {
    let lists: Value =
        serde_json::from_str(include_str!("../../../../data/banLists.json")).unwrap();
    for format in ["startup", "standard"] {
        let scope = current(format);
        assert!(scope.eligible(scope.card("nbn_reality_plus").unwrap()));
        for value in lists[format]["banned"].as_array().unwrap() {
            let id = value.as_str().unwrap();
            let print = scope.card(id).unwrap();
            assert!(current("open").eligible(print), "{id}");
            assert!(!scope.eligible(print), "{format} {id}");
            let key = if print.side == "runner" {
                "conduit"
            } else {
                "built"
            };
            let mut deck = starters().remove(key).unwrap();
            deck.format = format.into();
            if print.kind == "identity" {
                deck.identity = id.to_owned().into();
            } else {
                deck.cards.insert(id.to_owned().into(), 1);
            }
            assert!(!CATALOG.accepts(&deck), "{format} {id}");
            let Err(Rejection::Banned { title, list }) = Registration::check(deck) else {
                panic!("missing private ban reason for {format} {id}");
            };
            assert_eq!(list, lists[format]["name"]);
            assert!(lists[format]["banned"].as_array().unwrap().iter().any(|v| {
                scope
                    .card(v.as_str().unwrap())
                    .is_some_and(|card| card.title == title)
            }));
        }
    }
    let is_legal = |format, id| current(format).eligible(current(format).card(id).unwrap());
    for format in ["system_gateway", "core"] {
        for card in ["offworld_office", "cleaver"] {
            assert!(is_legal(format, card));
        }
    }
    for format in ["standard", "startup"] {
        assert!(!is_legal(format, "hoshiko_shiro_untold_protagonist"));
    }
    assert!(!is_legal("startup", "seamless_launch"));
    assert!(is_legal("standard", "seamless_launch"));
}

#[test]
fn editing_a_registration_rechecks_influence_size_singletons_and_faction_agendas() {
    let mut decks = starters();
    let mut runner = decks.remove("conduit").unwrap();
    assert!(CATALOG.accepts(&runner));
    *runner.cards.get_mut("conduit").unwrap() += 1;
    let limit = CATALOG.cards[runner.identity.as_ref()].limit.unwrap();
    assert!(spent(&runner) > limit);
    assert!(!CATALOG.accepts(&runner));
    let mut corp = decks.remove("built").unwrap();
    let points =
        |deck: &Deck| required_agenda_points(deck.cards.values().copied().map(u32::from).sum());
    assert_eq!(points(&corp), 18);
    *corp.cards.entry("tithe".into()).or_default() += 1;
    corp.cards.insert("longevity_serum".into(), 1);
    corp.cards.insert("urtica_cipher".into(), 3);
    assert_eq!(points(&corp), 20);
    let rules = current("open");
    let serum = rules.card("longevity_serum").unwrap();
    let cost = |deck: &Deck| {
        let home = rules.card(&deck.identity).unwrap();
        rules.influence(deck, serum, 1, home, printed::identity(home.id, home.id))
    };
    assert_eq!(cost(&corp), None);
    assert!(!CATALOG.accepts(&corp));
    corp.identity = "ampere_cybernetics_for_anyone".into();
    corp.format = "open".into();
    assert_eq!(cost(&corp), Some(0));
    assert_eq!(
        rules
            .card("urtica_cipher")
            .unwrap()
            .copy_limit(printed::identity(&corp.identity, &corp.identity)),
        1
    );
    assert!(!CATALOG.accepts(&corp));
}
