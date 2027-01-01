use super::*;

fn accept(menu: &[Action]) -> Option<Action> {
    menu.iter()
        .find(|a| matches!(a, Action::Answer(true)))
        .cloned()
}

// historicalIce:868,883
#[test]
fn kitsune_preserves_the_hq_choice_across_restore_and_only_shiro_earns_a_virus() {
    let mut g = table();
    let kitsune = rez(&mut g, "kitsune", "hq");
    let root = rez(&mut g, "crisium_grid", "hq");
    let virus = put(&mut g, "aumakua", "");
    let agenda = add(&mut g, "offworld_office");
    add(&mut g, "hedge_fund");
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| g.actions().contains(&Action::Select(agenda)),
        |_, _| None,
    );
    assert_eq!(g.side, Corp);
    pick_one(&mut g, agenda);
    assert_eq!(g.side, Runner);
    assert_eq!(g.run.as_ref().unwrap().breach.access, Some(agenda));
    assert!(!targets(&g.actions()).contains(&root));
    let mut g = restore(&g);
    g.apply(Action::Encounter(Choice::Steal)).unwrap();
    assert!(has(&g.corp.discard, kitsune));
    assert!(has(&g.runner.scored, agenda));
    assert_eq!(piece(&g, virus).virus, 0);
    let shiro = rez(&mut g, "shiro", "rd");
    let op = zone(&mut g, "hedge_fund", "deck");
    g.run.as_mut().unwrap().ice = Some(shiro);
    row(&mut g, shiro, 0, |_, a| pick(a, op).or_else(|| decline(a)));
    row(&mut g, shiro, 1, |_, a| pick(a, op).or_else(|| decline(a)));
    assert_eq!(piece(&g, virus).virus, 1);
    drive(
        &mut g,
        |g| {
            g.run
                .as_ref()
                .is_some_and(|r| r.breach.access == Some(root))
        },
        |_, a| pick(a, root),
    );
}

// historicalIce:899
#[test]
fn advanced_hortum_excludes_ai_and_searches_for_two_before_ending_the_run() {
    let (mut g, ice) = setup("hortum", 3);
    let program = put(&mut g, "aumakua", "");
    g.piece_mut(program).unwrap().virus = 10;
    assert!(full(&g, program).is_some());
    g.piece_mut(ice).unwrap().advancement = 3;
    assert!(full(&g, program).is_none());
    let credits = g.corp.credits;
    first(&mut g, ice, 0);
    assert_eq!(g.corp.credits, credits + 4);
    let q = g.corp.deck[2].uid;
    let r = g.corp.deck[3].uid;
    row(&mut g, ice, 1, |g, a| {
        assert!(!ended(g));
        pick(a, q).or_else(|| pick(a, r))
    });
    assert!(ended(&g));
    assert!(has(&g.corp.hand, q) && has(&g.corp.hand, r));
    assert!(has(&g.rig, program));
}

// historicalIce:910
#[test]
fn ice_moves_the_chosen_copies_even_among_identical_cards() {
    let (mut g, watch) = setup("watchtower", 5);
    let tapestry = rez(&mut g, "tapestry", "hq");
    let nerine = rez(&mut g, "nerine_2_0", "hq");
    let q = g.corp.deck[2].uid;
    row(&mut g, watch, 0, |_, a| pick(a, q));
    assert!(has(&g.corp.hand, q));
    row(&mut g, tapestry, 2, |_, a| pick(a, q));
    assert_eq!(g.corp.deck[0].uid, q);
    row(&mut g, nerine, 0, |_, a| accept(a));
    assert!(has(&g.corp.hand, q));
    let grip = ids(&g.runner.hand);
    let data = rez(&mut g, "data_loop", "hq");
    g.run.as_mut().unwrap().ice = Some(data);
    g.trigger(data, Event::Encountered).unwrap();
    play(&mut g, |_, a| pick(a, grip[1]).or_else(|| pick(a, grip[0])));
    assert_eq!(ids(&g.runner.deck[..2]), [grip[1], grip[0]]);
    let weir = rez(&mut g, "weir", "hq");
    let hail = rez(&mut g, "hailstorm", "hq");
    row(&mut g, weir, 1, |_, a| pick(a, grip[2]));
    assert!(has(&g.runner.discard, grip[2]));
    row(&mut g, hail, 0, |_, a| pick(a, grip[2]));
    assert!(!has(&g.runner.discard, grip[2]));
}

// historicalIce:934
#[test]
fn program_and_resource_trash_offer_the_victim_to_the_printed_player() {
    let (mut g, blood) = setup("bloodletter", 4);
    let holm = rez(&mut g, "holmegaard", "hq");
    let mach = rez(&mut g, "machicolation_b", "hq");
    let mimic = put(&mut g, "mimic", "");
    let corroder = put(&mut g, "corroder", "");
    let casts = put(&mut g, "daily_casts", "");
    for (ice, i, side, victim) in [
        (blood, 0, Runner, mimic),
        (holm, 1, Corp, corroder),
        (mach, 0, Corp, casts),
    ] {
        row(&mut g, ice, i, |g, a| {
            pick(a, victim).inspect(|_| assert_eq!(g.side, side))
        });
        assert!(has(&g.runner.discard, victim));
    }
}

// historicalIce:948
#[test]
fn counter_payments_expire_at_turn_end_and_tagged_bypass_adds_a_second_tag() {
    let mut g = table();
    let war = put(&mut g, "god_of_war", "");
    let mammon = put(&mut g, "mammon", "");
    g.runner.credits = 5;
    g.trigger(war, Event::TurnStarted).unwrap();
    play(&mut g, |_, a| accept(a));
    assert_eq!(piece(&g, war).virus, 2);
    g.trigger(mammon, Event::TurnStarted).unwrap();
    play(&mut g, |_, a| {
        a.iter()
            .find(|a| matches!(a, Action::Runner(runner::Choice::Amount(2))))
            .cloned()
    });
    assert_eq!(g.runner.credits, 3);
    assert_eq!(piece(&g, mammon).power, 2);
    g.trigger(mammon, Event::DiscardEnded).unwrap();
    play(&mut g, |_, _| None);
    assert_eq!(piece(&g, mammon).power, 0);
    let ice = rez(&mut g, "authenticator", "hq");
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| g.run.as_ref().is_some_and(|r| r.bypassed == Some(ice)),
        |_, a| accept(a),
    );
    assert_eq!(g.runner.tags, 2);
}

// historicalIce:964
#[test]
fn three_disposable_bypasses_work_below_strength_while_flashbang_derezzes_for_six() {
    for (print, target) in [
        ("demara", "palisade"),
        ("lustig", "tithe"),
        ("abagnale", "diviner"),
        ("flashbang", "tithe"),
    ] {
        let (mut g, ice) = setup(target, 4);
        let card = put(&mut g, print, "");
        let derez = print == "flashbang";
        g.run
            .as_mut()
            .unwrap()
            .break_history_mut()
            .strengthen(card, if derez { 5 } else { -10 })
            .unwrap();
        g.runner.credits = 10;
        ability(&mut g, card);
        play(&mut g, |_, _| None);
        if derez {
            assert!(!piece(&g, ice).rezzed);
            assert_eq!(g.runner.credits, 4);
        } else {
            assert!(has(&g.runner.discard, card));
            assert_eq!(g.run.as_ref().unwrap().bypassed, Some(ice));
        }
    }
}

// historicalIce:977
#[test]
fn swapping_a_fully_broken_gate_then_passing_a_sentry_mills_only_for_fired_rows() {
    let mut g = table();
    grip(&mut g, 4);
    let inv = put(&mut g, "inversificator", "");
    let per = put(&mut g, "persephone", "");
    let gate = rez(&mut g, "diviner", "rd");
    let sentry = rez(&mut g, "tithe", "hq");
    approach(&mut g, "rd");
    enter(&mut g, Window::EncounterIce);
    g.apply(full(&g, inv).unwrap()).unwrap();
    drive(
        &mut g,
        |g| g.run.is_none(),
        |_, a| pick(a, sentry).or_else(|| accept(a)),
    );
    assert_eq!(ice_row(&g, "hq"), [gate]);
    assert_eq!(ice_row(&g, "rd"), [sentry]);
    let rd = g.corp.deck[0].uid;
    let stack = g.runner.deck[0].uid;
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.phase == Window::Movement),
        |_, a| accept(a),
    );
    assert!(has(&g.corp.discard, rd));
    assert!(has(&g.runner.discard, stack));
    assert!(has(&g.rig, per));
}

// historicalIce:993
#[test]
fn stacked_access_reductions_exhaust_a_multiaccess_but_a_blocked_breach_never_starts() {
    for prevent in [false, true] {
        let (mut g, sync) = setup("sync_bre", 3);
        let holm = rez(&mut g, "holmegaard", "hq");
        for _ in 0..2 {
            row(&mut g, sync, 1, |g, a| bids(g, a, 0, 0));
        }
        assert_eq!(g.run.as_ref().unwrap().run_effects().access_penalty, 2);
        g.turn_effects.central_extra_access = 1;
        if prevent {
            row(&mut g, holm, 0, |g, a| bids(g, a, 0, 0));
            assert!(g.run.as_ref().unwrap().access_blocked());
        }
        g.begin_recording();
        drive(&mut g, |g| g.run.is_none(), |_, _| None);
        assert_eq!(g.this_turn.breached.iter().any(|s| s == "hq"), !prevent);
        assert!(
            !g.activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, crate::Occurrence::Accessed { .. }))
        );
    }
}

// historicalIce:1009
#[test]
fn mass_driver_suppresses_the_next_encounter_then_enigma_stops_the_run() {
    let mut g = table();
    let mass = put(&mut g, "mass_driver", "");
    let inner = rez(&mut g, "enigma", "rd");
    let middle = rez(&mut g, "enigma", "rd");
    rez(&mut g, "enigma", "rd");
    approach(&mut g, "rd");
    enter(&mut g, Window::EncounterIce);
    g.apply(full(&g, mass).unwrap()).unwrap();
    for target in [middle, inner] {
        enter(&mut g, Window::Movement);
        enter(&mut g, Window::EncounterIce);
        assert_eq!(g.run.as_ref().unwrap().ice, Some(target));
    }
    drive(&mut g, |g| g.run.is_none(), |_, _| None);
    assert!(g.this_turn.successful.is_empty());
}
