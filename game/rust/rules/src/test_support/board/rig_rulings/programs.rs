//! tests/rulings/historicalProgramRulings.test.ts
use super::*;

#[test]
fn femme_and_cyberfeeder_bypass_tollbooth_only_with_both_original_installations() {
    ruling!(
        [2, 3, 4, 567],
        "Femme bypasses stronger ice with Cyberfeeder but both installations must still match"
    );
    for reinstall in ["none", "ice", "program"] {
        let mut g = table();
        let ice = rez(&mut g, "tollbooth", "hq");
        let alt = rez(&mut g, "bastion", "rd");
        rig(&mut g, "cyberfeeder");
        let femme = add(&mut g, "femme_fatale");
        install_on(&mut g, femme, ice);
        assert!(g.runner_state.marked_ice.contains(&(femme, Some(ice))));
        match reinstall {
            "ice" => {
                g.return_to_hand(ice).unwrap();
                g.install_corp(ice, "hq".into(), 0).unwrap();
                settle(&mut g);
                g.rez(ice, 0).unwrap();
                settle(&mut g);
            }
            "program" => {
                g.return_to_hand(femme).unwrap();
                install_on(&mut g, femme, alt);
                assert!(g.runner_state.marked_ice.contains(&(femme, Some(alt))));
            }
            _ => {}
        }
        g.runner.credits = 0;
        approach(&mut g, "hq");
        drive(&mut g, ended, |_, m| prefer(m, Answer(true)));
        assert_eq!(!g.successful.is_empty(), reinstall == "none", "{reinstall}");
    }
}

#[test]
fn tollbooth_requires_full_payment_and_inside_job_skips_tollbooth_or_funhouse() {
    ruling!(
        [6, 7, 583],
        "Tollbooth forces full payment or ends the run except on bypass"
    );
    for n in 2..=4 {
        let mut g = table();
        rez(&mut g, "tollbooth", "hq");
        g.runner.credits = n;
        approach(&mut g, "hq");
        drive(&mut g, ended, |_, _| None);
        assert_eq!(g.runner.credits, if n < 3 { n } else { n - 3 });
        assert!(g.successful.is_empty());
    }
    for print in ["tollbooth", "funhouse"] {
        let mut g = table();
        rez(&mut g, print, "hq");
        cast(&mut g, "inside_job");
        pass(&mut g);
        assert_eq!(
            g.runner.credits,
            30 - id("inside_job").unwrap().card().cost.unwrap()
        );
        assert_eq!(g.runner.tags, 0);
        assert!(!g.successful.is_empty());
    }
}

#[test]
fn mother_goddess_gains_other_ice_subtypes_only_after_rez() {
    ruling!([13], "Unrezzed Mother Goddess only has Mythic");
    let mut g = table();
    let ice = put(&mut g, "mother_goddess", "hq");
    rez(&mut g, "vanilla", "rd");
    assert!(g.ice_has_type(piece(&g, ice), "mythic"));
    assert!(!g.ice_has_type(piece(&g, ice), "barrier"));
    g.rez(ice, 0).unwrap();
    assert!(g.ice_has_type(piece(&g, ice), "barrier"));
}

#[test]
fn wormhole_puts_the_trace_counter_on_data_raven() {
    ruling!([24], "Wormhole resolves Data Raven’s trace on Data Raven");
    let mut g = table();
    let w = rez(&mut g, "wormhole", "hq");
    let raven = rez(&mut g, "data_raven", "rd");
    encounter(&mut g, w);
    arrow(&mut g, w, 0);
    assert_eq!(piece(&g, raven).power, 1);
    assert_eq!(piece(&g, w).power, 0);
}

#[test]
fn eater_reveals_archives_and_charges_aumakua_without_stealing() {
    ruling!(
        [30, 967],
        "Eater still flips Archives and triggers Aumakua without stealing"
    );
    let mut g = table();
    let agenda = discard(&mut g, "hostile_takeover");
    let eater = rig(&mut g, "eater");
    let turtle = rig(&mut g, "aumakua");
    rez(&mut g, "vanilla", "archives");
    approach(&mut g, "archives");
    drive(&mut g, ended, |_, m| breaking(m, eater));
    assert_eq!(piece(&g, turtle).virus, 1);
    assert!(piece(&g, agenda).faceup);
    assert!(has(&g.corp.discard, agenda));
}

#[test]
fn fester_taxes_macrophage_purge_without_viruses() {
    ruling!(
        [121],
        "Fester taxes a successful Macrophage purge even if there are no viruses"
    );
    let mut g = table();
    let ice = rez(&mut g, "macrophage", "hq");
    rig(&mut g, "fester");
    encounter(&mut g, ice);
    arrow(&mut g, ice, 0);
    assert_eq!(g.corp.credits, 28);
}

#[test]
fn each_deva_can_exchange_identical_copies_at_capacity_and_loses_personal_touch() {
    ruling!(
        [164, 165, 166, 1080, 1085, 1093],
        "A Deva may swap with another copy at capacity, trashing its hardware"
    );
    for print in ["sadyojata", "vamadeva", "aghora"] {
        let mut g = table();
        let old = rig(&mut g, print);
        let new = add(&mut g, print);
        let hardware = rig(&mut g, "the_personal_touch");
        for _ in 0..4 {
            if runner::memory(&g) >= runner::max_memory(&g) {
                break;
            }
            rig(&mut g, "mimic");
        }
        assert_eq!(runner::memory(&g), runner::max_memory(&g));
        let n = g.rig.len();
        g.phase = Phase::Response;
        activate(&mut g, old);
        play(&mut g, |g, m| target(g, m, new));
        assert!(has(&g.runner.hand, old));
        assert!(has(&g.rig, new));
        assert!(has(&g.runner.discard, hardware));
        assert_eq!(g.rig.len(), n - 1);
    }
}

#[test]
fn devas_test_live_rows_distinct_subtypes_and_printed_rez_cost() {
    ruling!(
        [164, 165, 166],
        "Devas count broken subs, distinct subtypes and printed rez cost"
    );
    for (name, target, identity) in [
        ("vamadeva", "tyrant", "reina_roja_freedom_fighter"),
        ("sadyojata", "viper", "rielle_kit_peddler_transhuman"),
        ("aghora", "bastion", "reina_roja_freedom_fighter"),
    ] {
        let mut g = table();
        g.runner.identity.id = id(identity).unwrap();
        let p = rig(&mut g, name);
        let ice = rez(&mut g, target, "hq");
        g.piece_mut(ice).unwrap().advancement = 2;
        encounter(&mut g, ice);
        let source = crate::Source::from(g.piece(p).unwrap());
        let r = g.run.as_mut().unwrap();
        r.breaks.strengthen(p, 10).unwrap();
        match name {
            "vamadeva" => r.subs[0].broken = true,
            "sadyojata" => r.added_types.push((source, ice, "code gate".into())),
            _ => {}
        }
        assert!(breaking(&g.actions(), p).is_none(), "{name}");
    }
}

#[test]
fn harvester_discards_a_negative_hand_limit_with_an_empty_stack() {
    ruling!(
        [154],
        "Harvester discards even with an empty stack and a negative hand size"
    );
    let mut g = table();
    let ice = rez(&mut g, "harvester", "hq");
    g.runner.deck.clear();
    grip(&mut g, 1);
    g.runner.core = 6;
    encounter(&mut g, ice);
    arrow(&mut g, ice, 0);
    assert!(g.runner.hand.is_empty());
    assert!(g.winner.is_none());
}

#[test]
fn authenticator_cannot_use_the_tag_jesminder_must_avoid() {
    ruling!(
        [231, 1267],
        "Jesminder cannot bypass Authenticator until mandatory tag avoidance is spent"
    );
    for spent in [false, true] {
        let mut g = table();
        g.runner.identity.id = id("jesminder_sareen_girl_behind_the_curtain").unwrap();
        let ice = rez(&mut g, "authenticator", "hq");
        approach(&mut g, "hq");
        if spent {
            g.tag(1).unwrap();
            settle(&mut g);
            assert_eq!(g.runner.tags, 0);
        }
        drive(
            &mut g,
            |g| {
                at(g, Window::EncounterIce)
                    || g.run.as_ref().is_some_and(|r| r.bypassed == Some(ice))
                    || ended(g)
            },
            |_, m| prefer(m, Answer(true)),
        );
        assert_eq!(g.runner.tags, u16::from(spent));
        assert_eq!(
            g.run.as_ref().is_some_and(|r| r.bypassed == Some(ice)),
            spent
        );
    }
}

#[test]
fn flashbang_must_match_janus_strength_before_derezzing_it() {
    ruling!([251], "Flashbang cannot derez a stronger sentry");
    let mut g = table();
    let p = rig(&mut g, "flashbang");
    let ice = rez(&mut g, "janus_1_0", "hq");
    encounter(&mut g, ice);
    assert!(ability(&g, p).is_none());
    g.run.as_mut().unwrap().breaks.strengthen(p, 10).unwrap();
    activate(&mut g, p);
    settle(&mut g);
    assert!(!piece(&g, ice).rezzed);
}

#[test]
fn negative_cradle_strength_still_must_reach_quandary() {
    ruling!([331], "Negative strength still must match the ice");
    let mut g = table();
    let ice = rez(&mut g, "quandary", "hq");
    let p = rig(&mut g, "cradle");
    grip(&mut g, 6);
    assert_eq!(run::strength(&g, p), Some(-1));
    encounter(&mut g, ice);
    assert!(breaking(&g.actions(), p).is_none());
    g.run.as_mut().unwrap().ice_strength.push((ice, -1));
    assert!(breaking(&g.actions(), p).is_some());
}

#[test]
fn lovegood_blanks_mammon_but_not_algernons_delayed_trash() {
    ruling!(
        [203, 338],
        "Lovegood blanks Mammon at turn end but cannot cancel Algernon’s delayed effect"
    );
    for print in ["algernon", "mammon"] {
        let mut g = table();
        let p = rig(&mut g, print);
        let doctor = rig(&mut g, "dr_lovegood");
        g.trigger(p, Event::TurnStarted).unwrap();
        play(&mut g, |_, m| {
            prefer(m, Action::Runner(runner::Choice::Amount(2))).or_else(|| prefer(m, Answer(true)))
        });
        g.trigger(doctor, Event::TurnStarted).unwrap();
        play(&mut g, |g, m| target(g, m, p));
        runner::turn_end(&mut g).unwrap();
        settle(&mut g);
        if print == "mammon" {
            assert_eq!(piece(&g, p).power, 2)
        } else {
            assert!(has(&g.runner.discard, p))
        }
    }
}

#[test]
fn decoy_cannot_avoid_the_tag_for_god_of_wars_two_counters() {
    ruling!([249], "God of War’s two counters cost an unavoidable tag");
    let mut g = table();
    let war = rig(&mut g, "god_of_war");
    let decoy = rig(&mut g, "decoy");
    runner::start(&mut g).unwrap();
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert_eq!(piece(&g, war).virus, 2);
    assert_eq!(g.runner.tags, 1);
    assert!(has(&g.rig, decoy));
}

#[test]
fn data_loop_moves_one_grip_card_but_jua_needs_two_installed_targets() {
    ruling!(
        [257, 284],
        "Data Loop moves the only grip card, whereas Jua needs two installed cards"
    );
    let mut g = table();
    let ice = rez(&mut g, "data_loop", "hq");
    let one = add(&mut g, "sure_gamble");
    let p = rig(&mut g, "mimic");
    approach(&mut g, "hq");
    drive(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
    assert_eq!(g.runner.deck[0].uid, one);
    let jua = rez(&mut g, "jua", "hq");
    assert!(piece(&g, ice).rezzed);
    arrow(&mut g, jua, 0);
    assert!(has(&g.rig, p));
}

#[test]
fn mganga_trashes_after_tied_or_distinct_bids_and_sadaka_without_hq() {
    ruling!(
        [274, 301],
        "Mganga trashes itself on either bid and Sadaka does so even without HQ"
    );
    for n in [0, 1] {
        let mut g = table();
        let ice = rez(&mut g, "mganga", "hq");
        grip(&mut g, 2);
        encounter(&mut g, ice);
        fire(&mut g, ice, 0);
        play(&mut g, |g, m| {
            prefer(m, Action::Bid(if g.side == Corp { n } else { 0 }))
        });
        assert_eq!(g.runner.hand.len(), 1 - n as usize);
        assert!(has(&g.corp.discard, ice));
        let sadaka = rez(&mut g, "sadaka", "hq");
        arrow(&mut g, sadaka, 1);
        assert!(has(&g.corp.discard, sadaka));
    }
}

#[test]
fn oduduwa_counts_its_new_advancement_and_cortez_sees_no_rows_on_unrezzed_masvingo() {
    ruling!(
        [303, 317],
        "Oduduwa counts its new advancement. Unrezzed Masvingo adds no Cortez tax"
    );
    let mut g = table();
    let ice = rez(&mut g, "oduduwa", "hq");
    let b = put(&mut g, "masvingo", "rd");
    rig(&mut g, "hernando_cortez");
    g.piece_mut(ice).unwrap().advancement = 2;
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce),
        |g, m| target(g, m, b),
    );
    assert_eq!(piece(&g, b).advancement, 3);
    let before = g.corp.credits;
    let printed = piece(&g, b).id.card().cost.unwrap();
    let quote = g.discounted_rez_cost(piece(&g, b), 0).unwrap();
    assert_eq!(quote, printed);
    g.rez(b, quote).unwrap();
    assert_eq!(g.corp.credits, before - printed);
}

#[test]
fn magnet_blanks_saci_on_rez_but_saci_and_egret_work_when_it_is_unrezzed() {
    ruling!(
        [570, 942, 943],
        "Magnet mutes Saci on rez but Saci and Egret work on unrezzed ice"
    );
    let mut g = table();
    let ice = put(&mut g, "magnet", "hq");
    rig(&mut g, "saci");
    let before = g.runner.credits;
    g.rez(ice, 0).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, before);
    rig(&mut g, "egret");
    g.derez(ice).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, before + 3);
    for typ in ["sentry", "barrier", "code gate"] {
        assert!(g.ice_has_type(piece(&g, ice), typ));
    }
}
