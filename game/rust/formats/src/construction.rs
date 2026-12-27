//! Deck construction regressions from tests/engine/auditDeckbuilding.test.ts.
mod current;
use super::*;

fn unlimited() -> Rules<'static> {
    Rules {
        catalog: &CATALOG,
        format: "unlimited",
        edition: Some(Edition::open("unlimited").unwrap()),
    }
}

fn build(id: &'static str, choices: &[(&'static str, u8)], size: Option<u32>) -> Deck<'static> {
    let rules = unlimited();
    let home = rules.card(id).unwrap();
    let mut deck = Deck {
        name: "Constructed".into(),
        format: "unlimited".into(),
        identity: id.into(),
        side: home.side.into(),
        plan: "".into(),
        cards: choices.iter().map(|&(k, n)| (k.into(), n)).collect(),
    };
    let size = size.unwrap_or(home.min_size);
    let mut fillers: Vec<_> = history::unlimited()
        .map(|id| rules.card(id).unwrap())
        .filter(|card| {
            rules.eligible(card)
                && card.side == home.side
                && card.kind != "identity"
                && (home.id != CUSTOM || card.faction != "jinteki")
                && !deck.cards.contains_key(card.id)
                && (!card.outside(home.faction) || card.influence == Some(0))
        })
        .collect();
    fillers.sort_unstable_by_key(|card| card.id);
    if home.side == "corp" {
        let mut points: u32 = choices
            .iter()
            .map(|&(key, n)| rules.card(key).unwrap().points.unwrap_or(0) * u32::from(n))
            .sum();
        for card in fillers.iter().filter(|card| card.points == Some(2)) {
            if points >= 2 + size / 5 * 2 {
                break;
            }
            deck.cards.insert(card.id.into(), 1);
            points += 2;
        }
    }
    let initial: u32 = deck.cards.values().copied().map(u32::from).sum();
    for card in fillers
        .into_iter()
        .filter(|card| card.kind != "agenda")
        .take((size - initial) as usize)
    {
        deck.cards.insert(card.id.into(), 1);
    }
    assert_eq!(
        deck.cards.values().copied().map(u32::from).sum::<u32>(),
        size,
        "{id}"
    );
    assert!(CATALOG.accepts(&deck), "{id} {choices:?}");
    deck
}

fn spent(deck: &Deck<'_>) -> u32 {
    let rules = unlimited();
    let home = rules.card(&deck.identity).unwrap();
    deck.cards
        .iter()
        .map(|(id, &n)| {
            rules
                .influence(
                    deck,
                    rules.card(id).unwrap(),
                    n.into(),
                    home,
                    printed::identity(home.id, home.id),
                )
                .unwrap()
        })
        .sum()
}

#[test]
fn printed_limits_allow_the_last_copy_and_reject_an_extra() {
    ruling!(
        [123, 125, 127],
        "The printed six-copy limit overrides ordinary three-copy limits"
    );
    ruling!(
        [124, 126, 128],
        "Six-copy hardware limits are printed on the card"
    );
    let rules = unlimited();
    for (n, list) in [
        (
            1,
            &[
                "above_the_law",
                "longevity_serum",
                "luminal_transubstantiation",
                "tomorrows_headline",
                "15_minutes",
                "director_haas_pet_project",
                "dj_fenris",
                "eden_fragment",
                "eden_shard",
                "government_takeover",
                "hades_fragment",
                "hades_shard",
                "hired_help",
                "lady_liberty",
                "philotic_entanglement",
                "rebirth",
                "the_black_file",
                "utopia_fragment",
                "utopia_shard",
                "watch_the_world_burn",
            ][..],
        ),
        (
            6,
            &[
                "matryoshka",
                "exclusive_party",
                "fear_the_masses",
                "netchip",
                "out_of_the_ashes",
                "ramujan_reliant_550_bmi",
                "spy_camera",
            ][..],
        ),
    ] {
        for &id in list {
            let card = rules.card(id).unwrap();
            let home = match card.faction {
                "haas_bioroid" | "neutral_corp" => "leo_construction_labor_solutions",
                "jinteki" => "a_teia_ip_recovery",
                "weyland_consortium" => "bangun_when_disaster_strikes",
                "nbn" => "editorial_division_ad_nihilum",
                "shaper" | "neutral_runner" => "arissana_rocha_nahu_street_artist",
                "criminal" => "az_mccaffrey_mechanical_prodigy",
                "anarch" => "esa_afontov_eco_insurrectionist",
                other => panic!("{other}: {id}"),
            };
            let mut deck = build(home, &[(id, n)], None);
            assert_eq!(card.copy_limit(printed::identity(home, home)), n, "{id}");
            deck.cards.insert(id.into(), n + 1);
            assert!(!CATALOG.accepts(&deck), "{id}");
        }
    }
}

#[test]
fn neutral_identities_restrict_duplicates_and_agenda_factions_independently() {
    let mut ampere = build(
        "ampere_cybernetics_for_anyone",
        &[
            ("project_atlas", 1),
            ("hostile_takeover", 1),
            ("project_vitruvius", 1),
            ("global_food_initiative", 1),
        ],
        None,
    );
    assert_eq!(spent(&ampere), 1);
    ampere.cards.insert("oaktown_renovation".into(), 1);
    assert!(!CATALOG.accepts(&ampere));
    ampere.cards.remove("oaktown_renovation");
    ampere.cards.insert("project_atlas".into(), 2);
    assert!(!CATALOG.accepts(&ampere));
    let mut nova = build(
        "nova_initiumia_catalyst_impetus",
        &[("rebirth", 1), ("matryoshka", 1), ("corroder", 1)],
        None,
    );
    assert_eq!(
        spent(&nova),
        unlimited().card("corroder").unwrap().influence.unwrap() + 1
    );
    for id in ["corroder", "matryoshka"] {
        nova.cards.insert(id.into(), 2);
        assert!(!CATALOG.accepts(&nova));
        nova.cards.insert(id.into(), 1);
    }
}

const CUSTOM: &str = "custom_biotics_engineered_for_success";

#[test]
fn faction_bans_apply_even_at_the_influence_limit() {
    let mut d = build(
        CUSTOM,
        &[("scorched_earth", 3), ("tollbooth", 3), ("data_raven", 2)],
        None,
    );
    assert_eq!(unlimited().card(CUSTOM).unwrap().limit, Some(22));
    assert_eq!(spent(&d), 22);
    d.cards.insert("marked_accounts".into(), 1);
    assert_eq!(spent(&d), 23);
    assert!(!CATALOG.accepts(&d));
    d.cards.remove("marked_accounts");
    d.cards.insert("data_raven".into(), 1);
    d.cards.insert("snare".into(), 1);
    assert_eq!(spent(&d), 22);
    assert!(!CATALOG.accepts(&d));
}

#[test]
fn only_the_first_copy_of_each_imported_program_is_free() {
    // Cost an incomplete, over-limit list before checking complete deck legality.
    let programs = Deck {
        identity: "the_professor_keeper_of_knowledge".into(),
        side: "runner".into(),
        ..pool(&[
            ("corroder", 1),
            ("datasucker", 2),
            ("cyberfeeder", 1),
            ("magnum_opus", 3),
        ])
    };
    let rules = unlimited();
    assert_eq!(
        spent(&programs),
        rules.card("datasucker").unwrap().influence.unwrap()
            + rules.card("cyberfeeder").unwrap().influence.unwrap()
    );
    let mut d = build(
        "the_professor_keeper_of_knowledge",
        &[("corroder", 1), ("mimic", 1), ("datasucker", 2)],
        None,
    );
    assert_eq!(spent(&d), 1);
    d.cards.insert("datasucker".into(), 3);
    assert_eq!(spent(&d), 2);
    assert!(!CATALOG.accepts(&d));
    d.cards.insert("datasucker".into(), 1);
    d.cards.insert("cyberfeeder".into(), 1);
    assert_eq!(
        spent(&d),
        unlimited().card("cyberfeeder").unwrap().influence.unwrap()
    );
    assert!(CATALOG.accepts(&d));
    d.cards.insert("cyberfeeder".into(), 2);
    assert_eq!(spent(&d), 2);
    assert!(!CATALOG.accepts(&d));
}

fn pool(entries: &[(&'static str, u8)]) -> Deck<'static> {
    Deck {
        name: "Influence".into(),
        format: "unlimited".into(),
        identity: CUSTOM.into(),
        side: "corp".into(),
        cards: entries.iter().map(|&(name, n)| (name.into(), n)).collect(),
        plan: "".into(),
    }
}

#[test]
fn alliance_counts_only_other_non_alliance_copies_in_faction() {
    let rules = unlimited();
    for (id, first, second) in [
        ("consulting_visit", "ice_wall", "scorched_earth"),
        ("executive_search_firm", "ice_wall", "scorched_earth"),
        ("heritage_committee", "snare", "chum"),
        ("raman_rai", "snare", "chum"),
        ("ibrahim_salem", "tollbooth", "data_raven"),
        ("salems_hospitality", "tollbooth", "data_raven"),
        ("jeeves_model_bioroids", "eli_1_0", "adonis_campaign"),
        ("product_recall", "eli_1_0", "adonis_campaign"),
    ] {
        let card = rules.card(id).unwrap();
        let mut deck = pool(&[(first, 3), (second, 2), (id, 3), ("hedge_fund", 3)]);
        assert!(!rules.discounted(&deck, card), "{id}");
        deck.cards.insert(second.into(), 3);
        assert!(rules.discounted(&deck, card), "{id}");
    }
}

#[test]
fn alliance_deck_size_and_ice_thresholds_count_copies() {
    let rules = unlimited();
    let mut ice = pool(&[
        ("wall_of_static", 3),
        ("ice_wall", 3),
        ("eli_1_0", 3),
        ("enigma", 3),
        ("tollbooth", 3),
    ]);
    let temple = rules.card("mumba_temple").unwrap();
    assert_eq!(temple.influence, Some(2));
    assert!(rules.discounted(&ice, temple));
    ice.cards.insert("chum".into(), 1);
    assert!(!rules.discounted(&ice, temple));
    let mut museum = build(CUSTOM, &[("museum_of_history", 1)], Some(49));
    assert_eq!(spent(&museum), 2);
    museum.cards.insert("museum_of_history".into(), 2);
    assert_eq!(spent(&museum), 0);
}

#[test]
fn alliance_named_copy_and_asset_thresholds_are_independent() {
    let rules = unlimited();
    let mut deck = pool(&[
        ("pad_factory", 3),
        ("pad_campaign", 2),
        ("mumbad_virtual_tour", 3),
        ("adonis_campaign", 1),
    ]);
    let factory = rules.card("pad_factory").unwrap();
    let tour = rules.card("mumbad_virtual_tour").unwrap();
    for card in [factory, tour] {
        assert_eq!(card.influence, Some(2));
        assert!(!rules.discounted(&deck, card));
    }
    deck.cards.insert("adonis_campaign".into(), 2);
    assert!(rules.discounted(&deck, tour));
    assert!(!rules.discounted(&deck, factory));
    deck.cards.insert("adonis_campaign".into(), 1);
    deck.cards.insert("pad_campaign".into(), 3);
    assert!(rules.discounted(&deck, tour));
    assert!(rules.discounted(&deck, factory));
}

// outcomesShared.test.ts:31. Check eligibility separately so a list-size
// violation cannot hide an introductory identity in a constructed format.
#[test]
fn introductory_identities_require_exact_starter_or_boosted_lists() {
    for side in ["corp", "runner"] {
        for format in ["starter", "boosted"] {
            let list = &CATALOG.templates[format!("{format}-{side}").as_str()];
            let mut deck = Deck {
                name: "Introductory".into(),
                side: side.into(),
                format: format.into(),
                identity: list.identity.into(),
                cards: list
                    .cards
                    .iter()
                    .map(|(&name, &n)| (name.into(), n))
                    .collect(),
                plan: "".into(),
            };
            assert!(CATALOG.accepts(&deck));
            if format == "starter" && side == "runner" {
                *deck.cards.get_mut("mayfly").unwrap() -= 1;
                assert!(!CATALOG.accepts(&deck));
                *deck.cards.get_mut("mayfly").unwrap() += 1;
            }
            for constructed in [
                "system_gateway",
                "core",
                "startup",
                "standard",
                "open",
                "unlimited",
            ] {
                let rules = Rules {
                    catalog: &CATALOG,
                    format: constructed,
                    edition: Edition::open(constructed),
                };
                deck.format = constructed.into();
                let identity = rules.card(list.identity).unwrap();
                assert!(
                    !rules.eligible(identity),
                    "{} in {constructed}",
                    identity.id
                );
                assert!(!CATALOG.accepts(&deck));
            }
        }
    }
}

#[test]
fn alliance_influence_stays_with_the_registered_list() {
    ruling!(
        [
            55, 129, 130, 131, 132, 133, 134, 136, 137, 138, 139, 1081, 1084, 1086, 1087, 1088,
            1089, 1091, 1092, 1269, 1270, 1271
        ],
        "Alliance influence stays with the original list and HQ or R&D access does not disclose it"
    );
    let rules = unlimited();
    for name in [
        "consulting_visit",
        "salems_hospitality",
        "executive_search_firm",
        "heritage_committee",
        "ibrahim_salem",
        "jeeves_model_bioroids",
        "mumba_temple",
        "museum_of_history",
        "pad_factory",
        "product_recall",
        "raman_rai",
    ] {
        let card = rules.card(name).unwrap();
        for discounted in [false, true] {
            let mut list = if discounted {
                pool(&[
                    ("pad_campaign", 3),
                    ("hedge_fund", 31),
                    ("hostile_takeover", 6),
                    ("snare", 6),
                    ("breaking_news", 6),
                    ("eli_1_0", 6),
                ])
            } else {
                pool(&[("wall_of_static", 20)])
            };
            list.cards.insert(name.into(), 1);
            assert!(card.influence.unwrap() > 0, "{name}");
            assert_eq!(rules.discounted(&list, card), discounted, "{name}");
        }
    }
}

// Keep the point value, deck size, singleton count and neutral
// fillers constant while exceeding each faction's limit independently.
#[test]
fn singleton_beats_a_six_copy_allowance_and_all_four_agenda_caps_are_independent() {
    ruling!(
        [780, 781, 824],
        "neutral is factionless, singleton overrides copy limits and Ampère caps faction agendas"
    );
    let rules = unlimited();
    let nova = "nova_initiumia_catalyst_impetus";
    let printed = rules.card("matryoshka").unwrap();
    assert_eq!(printed.copies, 6);
    assert_eq!(printed.copy_limit(printed::identity(nova, nova)), 1);

    let mut factions = std::collections::BTreeMap::new();
    for card in history::unlimited().map(|id| rules.card(id).unwrap()) {
        if rules.eligible(card)
            && card.kind == "agenda"
            && card.points == Some(2)
            && !card.faction.starts_with("neutral_")
        {
            factions
                .entry(card.faction)
                .or_insert_with(Vec::new)
                .push(card.id);
        }
    }
    assert_eq!(factions.len(), 4);
    let choices: Vec<_> = factions
        .values()
        .flat_map(|ids| ids.iter().take(2).map(|&id| (id, 1)))
        .collect();
    let mut starter = build("ampere_cybernetics_for_anyone", &choices, Some(50));
    let replace = starter
        .cards
        .keys()
        .find(|id| {
            let card = rules.card(id).unwrap();
            card.kind == "agenda" && card.faction.starts_with("neutral_") && card.points == Some(2)
        })
        .unwrap()
        .clone();
    starter.cards.remove(&replace);
    for (faction, ids) in factions {
        starter.cards.insert(ids[2].into(), 1);
        assert!(!CATALOG.accepts(&starter), "{faction}");
        starter.cards.remove(ids[2]);
    }
}
