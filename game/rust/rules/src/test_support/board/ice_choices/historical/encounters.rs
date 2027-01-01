//! tests/rulings/historicalEncounters.test.ts
use super::*;

/// Exercise the actual approach, encounter and pass. Stop in movement so
/// the encounter rows and outcome remain available for the ruling checks.
fn cross(g: &mut Game, site: &str, breaker: Option<Uid>) {
    approach(g, site);
    drive(
        g,
        |g| {
            ended(g)
                || (g.phase == Phase::Run
                    && g.run.as_ref().is_some_and(|r| {
                        r.phase == Window::Movement && r.run_effects().last_encountered.is_some()
                    }))
        },
        |g, a| bids(g, a, 0, 0).or_else(|| breaker.and_then(|uid| activate(g, a, uid))),
    );
}

fn activate(g: &Game, a: &[Action], p: Uid) -> Option<Action> {
    let r = g.run.as_ref()?;
    let ice = r.ice?;
    if r.phase != Window::EncounterIce || r.subs.iter().all(|s| s.broken) {
        return None;
    }
    full(g, p).or_else(|| {
        a.iter()
            .find(|a| match a {
                Action::Encounter(Choice::Interface(uid) | Choice::Break { uid, .. }) => *uid == p,
                Action::Encounter(Choice::Pump { uid, .. }) => {
                    *uid == p && strength(g, p) < strength(g, ice)
                }
                _ => false,
            })
            .cloned()
    })
}

fn broken(g: &Game) -> bool {
    g.run.as_ref().is_some_and(|r| r.fully_broken())
}

// historicalEncounters:42
#[test]
fn complete_encounter_prices_and_card_specific_aftereffects() {
    let cases = [
        ("aurora", "wall_of_static", 4),
        ("ninja", "sherlock_1_0", 5),
        ("battering_ram", "eli_2_0", 5),
        ("pipeline", "caduceus", 6),
        ("morning_star", "spiderweb", 1),
        ("peacock", "viper", 6),
        ("zu_13_key_master", "datapike", 3),
        ("snowball", "battlement", 3),
        ("force_of_nature", "viktor_2_0", 6),
        ("creeper", "uroboros", 6),
        ("faerie", "janus_1_0", 6),
        ("inti", "najja_1_0", 4),
        ("leviathan", "little_engine", 6),
        ("torch", "hudson_1_0", 3),
        ("garrote", "vikram_1_0", 6),
        ("omega", "whirlpool", 1),
        ("alias", "veritas", 5),
        ("passport", "lotus_field", 3),
        ("cerberus_cuj_0_h3", "assassin", 5),
        ("cerberus_rex_h2", "sandman", 2),
        ("cerberus_lady_h1", "envelope", 0),
        ("sage", "quandary", 2),
        ("spike", "self_adapting_code_wall", 0),
        ("crowbar", "quandary", 0),
        ("shiv", "cobra", 0),
        ("gs_striker_m1", "conundrum", 4),
        ("black_orchestra", "free_lunch", 3),
        ("mkultra", "caduceus", 3),
        ("sunya", "zed_1_0", 4),
        ("adept", "negotiator", 4),
        ("maven", "vanilla", 2),
        ("nanotk", "sapper", 1),
        ("amina", "aiki", 2),
        ("peregrine", "gyri_labyrinth", 1),
        ("cradle", "inazuma", 2),
        ("tycoon", "pachinko", 3),
    ];
    let mut failures = Vec::new();
    for (program, target, cost) in cases {
        let mut g = table();
        rez(&mut g, target, "hq");
        let p = put(&mut g, program, "");
        let before = g.runner.credits;
        let corp = g.corp.credits;
        cross(&mut g, "hq", Some(p));
        if !broken(&g) || ended(&g) || g.runner.credits != before - cost {
            failures.push((
                program,
                target,
                cost,
                before - g.runner.credits,
                broken(&g),
                ended(&g),
            ));
            continue;
        }
        match program {
            "sunya" => assert_eq!(piece(&g, p).power, 1),
            "cerberus_cuj_0_h3" | "cerberus_rex_h2" | "cerberus_lady_h1" => {
                assert_eq!(piece(&g, p).power, 3)
            }
            "spike" | "crowbar" | "shiv" | "faerie" => {
                assert!(has(&g.runner.discard, p), "{program}")
            }
            "amina" => assert_eq!(g.corp.credits, corp - 1),
            "tycoon" => assert_eq!(g.corp.credits, corp + 2),
            "snowball" => assert_eq!(strength(&g, p), Some(3)),
            _ => (),
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

// historicalEncounters:60
#[test]
fn stealth_requirements_survive_a_large_credit_pool() {
    for (program, target, cost) in [
        ("dagger", "nebula", 1),
        ("refractor", "red_tape", 1),
        ("houdini", "viktor_2_0", 3),
        ("blackstone", "fire_wall", 3),
    ] {
        for stealth in [false, true] {
            let mut g = table();
            rez(&mut g, target, "hq");
            let p = put(&mut g, program, "");
            if stealth {
                put(&mut g, "mantle", "");
            }
            let credits = g.runner.credits;
            cross(&mut g, "hq", Some(p));
            assert_eq!(broken(&g), stealth, "{program}");
            assert_eq!(
                g.runner.credits,
                credits - if stealth { cost } else { 0 },
                "{program}"
            );
        }
    }
}

// historicalEncounters:73
#[test]
fn position_and_server_restrictions_prevent_the_wrong_breaker_from_interfacing() {
    for (program, target) in [
        ("alias", "caduceus"),
        ("passport", "datapike"),
        ("omega", "bastion"),
    ] {
        let mut g = table();
        let p = put(&mut g, program, "");
        let site = if program == "omega" {
            rez(&mut g, "vanilla", "hq");
            "hq"
        } else {
            "new"
        };
        let ice = rez(&mut g, target, site);
        let site = g
            .servers
            .iter()
            .find(|s| has(&s.ice, ice))
            .unwrap()
            .id
            .clone();
        approach(&mut g, &site);
        drive(&mut g, |g| g.run.is_none(), |g, a| activate(g, a, p));
        assert!(g.this_turn.successful.is_empty(), "{program}");
    }
}

// historicalEncounters:87
#[test]
fn the_same_print_changes_pricing_with_server_and_breaker_types() {
    for (program, target, site, credits) in [
        ("corroder", "meru_mati", "hq", 3),
        ("corroder", "meru_mati", "rd", 1),
        ("garrote", "gutenberg", "rd", 5),
        ("garrote", "gutenberg", "hq", 2),
        ("ninja", "rainbow", "hq", 4),
        ("peacock", "rainbow", "hq", 4),
        ("aurora", "rainbow", "hq", 4),
        ("corroder", "orion", "hq", 9),
        ("corroder", "wraparound", "hq", 1),
        ("omega", "wraparound", "hq", 7),
    ] {
        let mut g = table();
        rez(&mut g, target, site);
        let p = put(&mut g, program, "");
        cross(&mut g, site, Some(p));
        assert!(broken(&g), "{program} {target} {site}");
        assert_eq!(g.runner.credits, 30 - credits, "{program} {target} {site}");
    }
}

// historicalEncounters:93
#[test]
fn changeling_alternates_its_defense_class_on_every_advancement() {
    for n in 0..=2 {
        let mut g = table();
        let ice = rez(&mut g, "changeling", "hq");
        let p = put(&mut g, "morning_star", "");
        g.piece_mut(ice).unwrap().advancement = n;
        cross(&mut g, "hq", Some(p));
        assert_eq!(ended(&g), n == 1);
    }
}

// historicalEncounters:101
#[test]
fn even_an_unrezzed_outer_card_changes_the_price_of_curtain_wall() {
    for outer in [false, true] {
        let mut g = table();
        rez(&mut g, "curtain_wall", "hq");
        let p = put(&mut g, "corroder", "");
        if !outer {
            put(&mut g, "vanilla", "hq");
        }
        cross(&mut g, "hq", Some(p));
        assert!(broken(&g));
        assert_eq!(g.runner.credits, if outer { 19 } else { 23 });
    }
}

// historicalEncounters:110
#[test]
fn additional_power_before_each_quicksand_encounter_eventually_requires_a_pump() {
    let mut g = table();
    rez(&mut g, "quicksand", "hq");
    let p = put(&mut g, "corroder", "");
    for left in [29, 28, 26] {
        cross(&mut g, "hq", Some(p));
        assert!(broken(&g));
        assert_eq!(g.runner.credits, left);
        drive(&mut g, |g| g.run.is_none(), |_, _| None);
    }
}

// historicalEncounters:118
#[test]
fn chiyashi_mills_per_row_even_when_the_installed_ai_never_breaks() {
    let mut g = table();
    rez(&mut g, "chiyashi", "hq");
    let p = put(&mut g, "corroder", "");
    put(&mut g, "omega", "");
    cross(&mut g, "hq", Some(p));
    assert!(broken(&g));
    assert_eq!(g.runner.deck.len(), 2);
}

// historicalEncounters:134
#[test]
fn unboosted_encounters_apply_each_hit_and_interaction_once() {
    for (print, tags, hand, core, credits, ends) in [
        ("muckraker", 3, 5, 0, 30, true),
        ("fenris", 0, 4, 1, 30, true),
        ("turnpike", 1, 5, 0, 29, false),
        ("news_hound", 1, 5, 0, 30, false),
        ("surveyor", 2, 5, 0, 30, true),
        ("ip_block", 2, 5, 0, 30, true),
        ("thoth", 2, 3, 0, 28, false),
        ("universal_connectivity_fee", 1, 5, 0, 0, false),
        ("woodcutter", 0, 3, 0, 30, false),
        ("cortex_lock", 0, 2, 0, 30, false),
        ("komainu", 0, 0, 0, 30, false),
        ("brainstorm", 0, 0, 5, 30, false),
        ("janus_1_0", 0, 1, 4, 30, false),
        ("ireress", 0, 5, 0, 28, false),
        ("veritas", 1, 5, 0, 28, false),
        ("resistor", 0, 5, 0, 30, true),
    ] {
        let mut g = table();
        let ice = rez(&mut g, print, "hq");
        match print {
            "woodcutter" => g.piece_mut(ice).unwrap().advancement = 2,
            "ireress" => g.bad_pub = 2,
            "thoth" | "universal_connectivity_fee" => g.runner.tags = 1,
            "ip_block" => {
                put(&mut g, "omega", "");
            }
            "cortex_lock" => {
                put(&mut g, "corroder", "");
            }
            _ => (),
        }
        grip(&mut g, 5);
        approach(&mut g, "hq");
        g.run.as_mut().unwrap().credits = 0;
        drive(
            &mut g,
            |g| ended(g) || g.run.as_ref().is_some_and(|r| r.phase == Window::Movement),
            |g, a| bids(g, a, 0, 0),
        );
        assert_eq!(
            (
                g.runner.tags,
                g.runner.hand.len(),
                g.runner.core,
                g.runner.credits,
                ended(&g)
            ),
            (tags, hand, core, credits, ends),
            "{print}"
        );
        if print == "universal_connectivity_fee" {
            assert!(has(&g.corp.discard, ice))
        }
        if matches!(print, "muckraker" | "fenris") {
            assert_eq!(g.bad_pub, 1)
        }
    }
}

// historicalEncounters:149
#[test]
fn psi_only_changes_the_conditional_row_when_bids_differ() {
    for print in ["snowflake", "chetana", "mamba"] {
        for differ in [false, true] {
            let mut g = table();
            let ice = rez(&mut g, print, "hq");
            grip(&mut g, 2);
            approach(&mut g, "hq");
            drive(
                &mut g,
                |g| ended(g) || g.run.as_ref().is_some_and(|r| r.phase == Window::Movement),
                |g, a| bids(g, a, i16::from(differ), 0),
            );
            match print {
                "snowflake" => assert_eq!(ended(&g), differ),
                "chetana" => {
                    assert_eq!(g.runner.credits, 32);
                    assert_eq!(g.runner.hand.len(), if differ { 0 } else { 2 });
                }
                "mamba" => {
                    assert_eq!(g.runner.hand.len(), 1);
                    assert_eq!(piece(&g, ice).power, i16::from(differ));
                }
                _ => unreachable!(),
            }
        }
    }
}

// historicalEncounters:169
#[test]
fn trash_rows_obey_their_target_type_and_number_of_targets() {
    for (print, losses) in [
        ("tribunal", 3),
        ("grim", 1),
        ("information_overload", 2),
        ("zed_2_0", 1),
        ("machicolation_a", 3),
    ] {
        let mut g = table();
        rez(&mut g, print, "hq");
        let rig = ["mimic", "corroder", "cyberfeeder"].map(|card| put(&mut g, card, ""));
        if print == "information_overload" {
            g.runner.tags = 1;
        }
        cross(&mut g, "hq", None);
        assert_eq!(
            rig.iter()
                .filter(|uid| has(&g.runner.discard, **uid))
                .count(),
            losses,
            "{print}"
        );
        match print {
            "grim" => {
                assert_eq!(g.bad_pub, 1);
                assert!(has(&g.rig, rig[2]));
            }
            "zed_2_0" => assert!(has(&g.runner.discard, rig[2])),
            "machicolation_a" => {
                assert_eq!(g.runner.credits, 27);
                assert!(ended(&g));
            }
            _ => (),
        }
    }
}

// historicalEncounters:186
#[test]
fn blockchain_counts_only_complete_pairs_of_faceup_transactions() {
    let mut g = table();
    rez(&mut g, "blockchain", "hq");
    for i in 0..4 {
        let uid = zone(&mut g, "hedge_fund", "discard");
        g.piece_mut(uid).unwrap().faceup = i != 3;
    }
    cross(&mut g, "hq", None);
    assert!(ended(&g));
    assert_eq!((g.corp.credits, g.runner.credits), (32, 28));
}

// historicalEncounters:193
#[test]
fn special_offer_pays_five_then_trashes_itself() {
    let mut g = table();
    let ice = rez(&mut g, "special_offer", "hq");
    cross(&mut g, "hq", None);
    assert_eq!(g.corp.credits, 35);
    assert!(has(&g.corp.discard, ice));
}

// historicalEncounters:200
#[test]
fn excalibur_prevents_further_runs_after_a_successful_run() {
    let mut g = table();
    rez(&mut g, "excalibur", "hq");
    approach(&mut g, "hq");
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
    assert!(g.runner.clicks > 0 && !g.actions().iter().any(|a| matches!(a, Action::Run(_))));
}

// historicalEncounters:207
#[test]
fn susanoo_redirects_to_the_outermost_archives_defender() {
    let mut g = table();
    rez(&mut g, "susanoo_no_mikoto", "hq");
    let inner = rez(&mut g, "quicksand", "archives");
    approach(&mut g, "hq");
    drive(&mut g, |g| g.run.is_none(), |_, _| None);
    assert_eq!(piece(&g, inner).power, 1);
    assert!(g.this_turn.successful.is_empty());
}

// historicalEncounters:217
#[test]
fn later_ice_break_costs_respond_to_previous_unbroken_rows() {
    for (print, cost) in [("marker", 4), ("tl_dr", 6), ("red_tape", 6)] {
        let mut g = table();
        let p = put(&mut g, "corroder", "");
        let spider = rez(&mut g, "spiderweb", "hq");
        rez(&mut g, print, "hq");
        approach(&mut g, "hq");
        drive(
            &mut g,
            |g| g.run.is_none(),
            |g, a| {
                (g.run.as_ref()?.ice == Some(spider))
                    .then(|| activate(g, a, p))
                    .flatten()
            },
        );
        assert_eq!(g.this_turn.successful.servers(), ["hq"]);
        assert_eq!(g.runner.credits, 30 - cost, "{print}");
    }
}

// historicalEncounters:225
#[test]
fn checkpoint_damage_and_bandwidth_tag_removal_require_success() {
    for stop in [false, true] {
        let mut g = table();
        grip(&mut g, 4);
        if stop {
            rez(&mut g, "vanilla", "hq");
        }
        rez(&mut g, "bandwidth", "hq");
        rez(&mut g, "checkpoint", "hq");
        approach(&mut g, "hq");
        drive(&mut g, |g| g.run.is_none(), |g, a| bids(g, a, 0, 0));
        assert_eq!(g.runner.tags, u16::from(stop));
        assert_eq!(g.runner.hand.len(), if stop { 4 } else { 1 });
    }
}

// historicalEncounters:239
#[test]
fn variable_ice_generate_two_rows_from_their_respective_live_counts() {
    for (print, program, cost) in [
        ("ashigaru", "corroder", 4),
        ("next_opal", "torch", 2),
        ("tour_guide", "mimic", 2),
    ] {
        let mut g = table();
        rez(&mut g, print, "hq");
        let p = put(&mut g, program, "");
        match print {
            "next_opal" => {
                rez(&mut g, "next_bronze", "rd");
                put(&mut g, "next_silver", "archives");
            }
            "tour_guide" => {
                rez(&mut g, "pad_campaign", "new");
                rez(&mut g, "pad_campaign", "new");
                put(&mut g, "pad_campaign", "new");
            }
            _ => {
                add(&mut g, "hedge_fund");
                add(&mut g, "hedge_fund");
            }
        }
        cross(&mut g, "hq", Some(p));
        assert!(broken(&g));
        assert_eq!(g.run.as_ref().unwrap().subs.len(), 2);
        assert_eq!(g.runner.credits, 30 - cost, "{print}");
    }
}
