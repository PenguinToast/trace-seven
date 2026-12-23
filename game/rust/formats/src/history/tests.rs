//! Edition, restriction and interchange regressions from formatHistory,
//! historyLegality and rebootLegality. Exercise the same compiled rules
//! that admit real registrations, including editions that share a pool.
use super::*;
use crate::{Deck, Rules, fixed_list, known_format, printed};

fn publication(id: &str) -> &'static crate::data::Pool<'static> {
    HISTORY.original.pools.iter().find(|p| p.id == id).unwrap()
}

fn list(id: &str) -> &'static List<'static> {
    HISTORY.original.lists.iter().find(|p| p.id == id).unwrap()
}

fn rules(format: &str) -> Rules<'_> {
    assert!(known_format(format), "{format}");
    Rules {
        format,
        catalog: &CATALOG,
        edition: Edition::open(format),
    }
}

fn permits(format: &str, id: &str) -> bool {
    let rules = rules(format);
    rules.card(id).is_some_and(|card| rules.eligible(card))
}

#[test]
fn release_membership_uses_published_sets_and_excludes_scenario_cards() {
    let core = Edition::open("history:standard-core_set:").unwrap();
    assert_eq!(core.members.len(), 113);
    for (pool, id, expected) in [
        ("standard-core_set", "account_siphon", true),
        ("standard-core_set", "braintrust", false),
        ("standard-what_lies_ahead", "braintrust", true),
        ("standard-revised_core_set", "account_siphon", false),
        ("standard-revised_core_set", "sure_gamble", true),
        ("standard-system_gateway", "deep_dive", false),
        ("standard-midnight_sun_booster_pack", "deep_dive", true),
        ("eternal-magnum_opus", "account_siphon", true),
        ("eternal-magnum_opus", "deep_dive", false),
        (
            "eternal-vantage_point",
            "the_syndicate_profit_over_principle",
            false,
        ),
        (
            "eternal-vantage_point",
            "cyber_bureau_keeping_the_peace",
            false,
        ),
    ] {
        let format = legacy_id(pool, "")
            .map(str::to_owned)
            .unwrap_or_else(|| format!("history:{pool}:"));
        assert_eq!(permits(&format, id), expected, "{pool}/{id}");
    }
}

#[test]
fn later_updates_keep_prior_lists_and_never_default_to_sunset() {
    assert_eq!(
        publication("standard-kala_ghoda").lists,
        ["napd_mwl_1_0", ""]
    );
    let automata = publication("standard-the_automata_initiative");
    assert_eq!(automata.list, "standard_ban_list_23_09");
    assert!(automata.lists.contains(&"sunset_ban_list_24_01"));
    assert!(known_format(
        "history:standard-the_automata_initiative:sunset_ban_list_24_01"
    ));
    assert!(!known_format(
        "history:standard-rebellion_without_rehearsal:sunset_ban_list_24_01"
    ));
    assert_eq!(
        publication("startup-rebellion_without_rehearsal").lists,
        ["startup_ban_list_24_09", ""]
    );
    assert_eq!(
        list("startup_balance_update_26_03").max_big_agendas,
        Some(3)
    );
    assert_eq!(
        list("startup_balance_update_26_05").max_big_agendas,
        Some(4)
    );
}

#[test]
fn historical_lists_retain_their_printed_bans_points_and_copy_limits() {
    assert!(list("eternal_mwl_1_0").banned.contains("museum_of_history"));
    assert!(!list("eternal_mwl_1_1").banned.contains("museum_of_history"));
    let old = list("eternal_points_list_23_11");
    let current = list("eternal_points_list_26_03");
    for (edition, max) in [(old, 1), (current, 3)] {
        assert_eq!(edition.copy_limits["astroscript_pilot_program"], max);
        assert!(edition.within_limit("astroscript_pilot_program", max));
        assert!(!edition.within_limit("astroscript_pilot_program", max + 1));
    }
    assert_eq!(current.points["ritual"], 1);
    assert_eq!(current.point_limit, Some(7));
    let mut charges = Charges::default();
    assert!(charges.include(current, "kabonesa_wu_netspace_thrillseeker", 1));
    assert!(!charges.include(current, "rumor_mill", 3));
    assert_eq!(charges.points, 8);
}

#[test]
fn legacy_names_still_designate_the_exact_set_and_list_intersection() {
    for (short, pool, restrictions) in [
        (
            "standard",
            "standard-vantage_point",
            "standard_balance_update_26_08",
        ),
        (
            "startup",
            "startup-vantage_point",
            "startup_balance_update_26_09",
        ),
        ("open", "standard-vantage_point", ""),
        ("unlimited", "eternal-vantage_point", ""),
    ] {
        assert_eq!(legacy_id(pool, restrictions), Some(short));
        assert!(!known_format(&format!("history:{pool}:{restrictions}")));
        let edition = rules(short);
        let members: Designs = publication(pool)
            .sets
            .iter()
            .flat_map(|s| HISTORY.original.sets[s].iter().copied())
            .collect();
        let banned = (!restrictions.is_empty()).then(|| &list(restrictions).banned);
        for card in CATALOG.cards.values().chain(HISTORY.cards.values()) {
            let expected =
                members.contains(card.id) && banned.is_none_or(|set| !set.contains(card.id));
            assert_eq!(edition.eligible(card), expected, "{short} {}", card.id);
        }
    }
    for name in ["core", "system_gateway", "starter", "boosted"] {
        assert!(known_format(name));
        assert!(Edition::open(name).is_none());
        assert_eq!(fixed_list(name), matches!(name, "starter" | "boosted"));
    }
}

fn trial<'a>(format: &'a str, identity: &'a str, copies: &[(&'a str, u8)]) -> Deck<'a> {
    Deck {
        format: format.into(),
        name: "History".into(),
        identity: identity.into(),
        side: rules(format).card(identity).unwrap().side.into(),
        plan: "".into(),
        cards: copies.iter().map(|&(id, n)| (id.into(), n)).collect(),
    }
}

fn cost(deck: &Deck<'_>, card: &str) -> Option<u32> {
    let rules = rules(&deck.format);
    let home = rules.card(&deck.identity).unwrap();
    let original = rules
        .edition
        .as_ref()
        .map_or(home.id, |ed| ed.original(home.id));
    rules.import_cost(
        deck,
        rules.card(card).unwrap(),
        deck.cards[card].into(),
        home,
        printed::identity(home.id, original),
    )
}

#[test]
fn penalties_reduce_the_limit_but_universal_charges_include_free_imports() {
    let early = "history:standard-station_one:napd_mwl_1_1";
    let late = "history:standard-crimson_dust:napd_mwl_1_2";
    let kate = "kate_mac_mccaffrey_digital_tinker";
    let professor = "the_professor_keeper_of_knowledge";
    let mut charges = Charges::default();
    let kate_deck = trial(early, kate, &[("clone_chip", 3)]);
    assert_eq!(cost(&kate_deck, "clone_chip"), Some(0));
    assert!(charges.include(rules(early).edition.unwrap().list.unwrap(), "clone_chip", 3));
    assert_eq!(charges.penalty, 3);
    for (id, limit) in [(kate, 12), (professor, 1)] {
        let printed = rules(early).card(id).unwrap().limit;
        assert!(charges.within_limit(printed, limit));
        assert!(!charges.within_limit(printed, limit + 1));
    }
    let deck = trial(late, professor, &[("clone_chip", 2), ("faust", 2)]);
    let mut charges = Charges::default();
    let rules = rules(late);
    let list = rules.edition.as_ref().unwrap().list.unwrap();
    for (id, &n) in &deck.cards {
        assert!(charges.include(list, id, n.into()));
    }
    assert_eq!(charges.universal, 8);
    let spent = cost(&deck, "faust").unwrap() + cost(&deck, "clone_chip").unwrap();
    assert_eq!(spent, rules.card("faust").unwrap().influence.unwrap());
    assert!(!charges.within_limit(rules.card(professor).unwrap().limit, spent));
}

#[test]
fn restricted_identity_consumes_one_slot_and_subtype_bans_are_local_to_a_list() {
    let edition = rules("history:standard-reign_and_reverie:napd_mwl_2_2");
    let list = edition.edition.unwrap().list.unwrap();
    let mut slots = Charges::default();
    assert!(slots.include(list, "jinteki_potential_unleashed", 1));
    assert_eq!(slots.restricted, 1);
    assert!(!slots.include(list, "global_food_initiative", 3));
    assert_eq!(slots.restricted, 2);
    assert!(!permits(
        "history:standard-rebellion_without_rehearsal:standard_ban_list_24_12",
        "corporate_grant"
    ));
    assert!(permits(
        "history:standard-rebellion_without_rehearsal:",
        "corporate_grant"
    ));
}

#[test]
fn reboot_swaps_designs_only_inside_the_selected_publication() {
    let format = current_format("reboot").unwrap();
    let edition = rules(format);
    let pool = edition.edition.unwrap();
    assert_eq!(format, "history:reboot-new_normal:");
    assert_eq!(pool.members.len(), 971);
    assert_eq!(
        pool.members.iter().filter(|id| permits(format, id)).count(),
        971
    );
    for name in ["sure_gamble", "reboot_account_siphon", "reboot_lab_rat"] {
        assert!(permits(format, name));
    }
    for name in [
        "reboot_consolidation",
        "reboot_blaze",
        "spin_doctor",
        "account_siphon",
    ] {
        assert!(!permits(format, name));
    }
    for &id in HISTORY.cards.keys().filter(|id| id.starts_with("reboot_")) {
        for other in [
            "standard",
            "startup",
            "unlimited",
            current_format("eternal").unwrap(),
        ] {
            assert!(!permits(other, id), "{id} in {other}");
        }
        if let Some(&original) = HISTORY.reboot.base.get(id) {
            assert!(!permits(format, original), "{original}");
            assert!(permits(format, id), "{id}");
        }
    }
}

#[test]
fn reboot_overrides_coexist_with_inherited_identity_rules() {
    let format = current_format("reboot").unwrap();
    let r = rules(format);
    let pool = r.edition.as_ref().unwrap();
    let gandiva = "reboot_gandiva_therapeutics_tailored_security";
    let professor = "reboot_the_professor_keeper_of_knowledge";
    for (home, card, limit) in [
        (gandiva, "nisei_mk_ii", 2),
        (gandiva, "philotic_entanglement", 1),
        (gandiva, "hedge_fund", 3),
        ("reboot_sizzler_igniting_the_discourse", "project_beale", 3),
        (professor, "reboot_fisk_investment_seminar", 1),
        (professor, "fisk_investment_seminar", 3),
    ] {
        assert_eq!(
            r.card(card)
                .unwrap()
                .copy_limit(printed::identity(home, pool.original(home))),
            limit,
            "{card}"
        );
    }
    let deck = trial(format, professor, &[("corroder", 2), ("mimic", 1)]);
    assert_eq!(cost(&deck, "mimic"), Some(0));
    assert_eq!(
        cost(&deck, "corroder"),
        r.card("corroder").unwrap().influence
    );
    assert_eq!(
        cost(
            &trial(
                format,
                "reboot_custom_biotics_engineered_for_success",
                &[("snare", 1)]
            ),
            "snare"
        ),
        None
    );
}

#[test]
fn either_faction_allows_a_collaboration_unless_the_identity_excludes_one() {
    let format = current_format("reboot").unwrap();
    let card = "reboot_psychomagnetic_pulse";
    for (identity, expected) in [
        ("reboot_haas_bioroid_engineering_the_future", Some(0)),
        ("reboot_gandiva_therapeutics_tailored_security", Some(0)),
        ("reboot_sizzler_igniting_the_discourse", None),
        ("reboot_custom_biotics_engineered_for_success", None),
    ] {
        assert_eq!(
            cost(&trial(format, identity, &[(card, 1)]), card),
            expected,
            "{identity}"
        );
    }
}
