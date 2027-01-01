use super::*;

// historicalIce:1162,1319
#[test]
fn jua_needs_two_targets_and_the_runner_selects_the_one_to_stack() {
    let (mut g, ice) = setup("jua", 3);
    let a = put(&mut g, "corroder", "");
    let mut alone = g.clone();
    row(&mut alone, ice, 0, |_, _| panic!("no pair"));
    assert!(has(&alone.rig, a));
    let b = put(&mut g, "mimic", "");
    let c = put(&mut g, "daily_casts", "");
    g.trigger(ice, Event::Encountered).unwrap();
    play(&mut g, |_, _| None);
    row(&mut g, ice, 0, |g, actions| {
        if g.side == Corp {
            pick(actions, a).or_else(|| pick(actions, c))
        } else {
            assert!(targets(actions).contains(&a));
            assert!(!targets(actions).contains(&b));
            pick(actions, c)
        }
    });
    assert!(has(&g.rig, a) && has(&g.rig, b));
    assert_eq!(g.runner.deck[0].uid, c);
    assert!(
        g.run.as_ref().unwrap().run_effects().no_install
            || g.runner_state.turn_effects.install_prohibited == Some(g.serial)
    );
    let copy = add(&mut g, "daily_casts");
    assert!(runner::install_free(&mut g, copy).is_err());
}

// historicalIce:1172
#[test]
fn each_damage_alternative_mill_self_trash_and_toll_resolves_independently() {
    let (mut g, kamali) = setup("kamali_1_0", 6);
    let [mlinzi, aimor, mganga, endless] =
        ["mlinzi", "aimor", "mganga", "endless_eula"].map(|p| rez(&mut g, p, "hq"));
    let a = put(&mut g, "daily_casts", "");
    let deck = g.runner.deck.len();
    let grip = g.runner.hand.len();
    row(&mut g, kamali, 0, |_, a_| pick(a_, a));
    assert!(has(&g.runner.discard, a));
    first(&mut g, mlinzi, 2);
    assert_eq!(g.runner.deck.len(), deck - 4);
    first(&mut g, aimor, 0);
    assert_eq!(g.runner.deck.len(), deck - 7);
    assert!(has(&g.corp.discard, aimor));
    first(&mut g, mganga, 0);
    assert_eq!(g.runner.hand.len(), grip - 1);
    assert!(has(&g.corp.discard, mganga));
    g.runner.credits = 9;
    for i in 0..6 {
        first(&mut g, endless, i)
    }
    assert_eq!(g.runner.credits, 3);
}

// historicalIce:1196
#[test]
fn yusuf_pays_both_pump_and_break_from_musaazi_without_spending_its_own_virus() {
    let (mut g, ice) = setup("ice_wall", 4);
    let uid = put(&mut g, "yusuf", "");
    let other = put(&mut g, "musaazi", "");
    for p in [uid, other] {
        g.trigger(p, Event::SuccessfulRun).unwrap();
        play(&mut g, |_, _| Some(Action::Answer(true)));
    }
    g.piece_mut(other).unwrap().virus += 1;
    g.apply(Action::Ability { uid, index: 1 }).unwrap();
    pick_one(&mut g, other);
    g.apply_break(Action::Ability { uid, index: 0 }, &g.uid(ice), vec![0])
        .unwrap();
    pick_one(&mut g, other);
    assert!(g.run.as_ref().unwrap().subs[0].broken);
    assert_eq!(piece(&g, uid).virus, 1);
    assert_eq!(piece(&g, other).virus, 0);
}

// historicalIce:1209
#[test]
fn each_painter_can_independently_add_one_type_and_pay_once() {
    let mut g = table();
    grip(&mut g, 5);
    let a = put(&mut g, "laamb", "");
    let b = put(&mut g, "engolo", "");
    let ice = rez(&mut g, "tithe", "hq");
    g.runner.credits = 6;
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| {
            g.phase == Phase::Run
                && g.run
                    .as_ref()
                    .is_some_and(|r| r.phase == Window::EncounterIce)
        },
        |_, menu| {
            menu.contains(&Action::Answer(true))
                .then_some(Action::Answer(true))
        },
    );
    for kind in ["barrier", "code gate"] {
        assert!(g.ice_has_type(piece(&g, ice), kind))
    }
    assert_eq!(g.runner.credits, 2);
    assert_eq!(piece(&g, a).used, piece(&g, b).used);
}

// historicalIce:1227
#[test]
fn hosted_blade_grants_the_break_to_baba_yaga_and_keeps_the_boost_for_this_run() {
    use run::Grant;
    let (mut g, _) = setup("enigma", 4);
    let uid = put(&mut g, "baba_yaga", "");
    let from = put(&mut g, "gordian_blade", "");
    g.piece_mut(from).unwrap().host = Some(uid);
    g.runner.credits = 10;
    let granted = |grant| Action::Encounter(Choice::Granted { uid, from, grant });
    let brk = granted(Grant::Break {
        cost: 1,
        count: trace7_cards::ice::BreakLimit::Fixed(1),
    });
    assert!(!g.actions().contains(&brk));
    for _ in 0..2 {
        g.apply(granted(Grant::Boost { cost: 1, amount: 1 }))
            .unwrap();
    }
    g.apply(brk.clone()).unwrap();
    g.apply(Action::Encounter(Choice::Sub(0))).unwrap();
    assert_eq!(g.runner.credits, 7);
    assert_eq!(g.run.as_ref().unwrap().subs[0].by, Some(uid));
    assert_eq!(strength(&g, uid), Some(2));
    // Break the remaining stop so the same run reaches movement.
    g.apply(brk).unwrap();
    play(&mut g, |_, a| pick_sub(a, 1));
    enter(&mut g, Window::Movement);
    assert_eq!(strength(&g, uid), Some(2));
}

// historicalIce:1242
#[test]
fn swapping_ice_preserves_the_paid_host_and_only_its_sentry_can_be_broken() {
    let mut g = table();
    grip(&mut g, 4);
    let ika = put(&mut g, "ika", "");
    let swap = rez(&mut g, "thimblerig", "rd");
    let host = rez(&mut g, "tithe", "hq");
    g.runner.credits = 6;
    g.phase = Phase::Response;
    ability(&mut g, ika);
    pick_one(&mut g, host);
    assert_eq!(piece(&g, ika).host, Some(host));
    g.trigger(swap, Event::PassedIce).unwrap();
    play(&mut g, |_, menu| pick(menu, host));
    assert_eq!(piece(&g, ika).host, Some(host));
    assert_eq!(ice_row(&g, "rd"), [host]);
    assert_eq!(g.runner.credits, 4);
}

// historicalIce:1253
#[test]
fn meridian_scores_negative_and_gatekeeper_shuffles_both_revealed_agendas() {
    let (mut g, ice) = setup("meridian", 4);
    let gate = rez(&mut g, "gatekeeper", "rd");
    row(&mut g, ice, 0, |_, _| Some(Action::Answer(true)));
    assert!(has(&g.runner.scored, ice));
    assert_eq!(g.runner.points, -1);
    assert_eq!(strength(&g, gate), Some(6));
    let a = zone(&mut g, "offworld_office", "discard");
    let b = add(&mut g, "offworld_office");
    row(&mut g, gate, 0, |_, menu| {
        pick(menu, a)
            .or_else(|| pick(menu, b))
            .or_else(|| {
                menu.contains(&Action::CorpChoice(Order::Amount(2)))
                    .then_some(Action::CorpChoice(Order::Amount(2)))
            })
            .or_else(|| decline(menu))
    });
    assert!(has(&g.corp.deck, a) && has(&g.corp.deck, b));
}

// historicalIce:1267
#[test]
fn otoroshi_allows_a_runner_to_pay_then_force_access_when_unaffordable() {
    let (mut g, ice) = setup("otoroshi", 4);
    let agenda = put(&mut g, "offworld_office", "new");
    g.runner.credits = 5;
    for n in [3, 1] {
        row(&mut g, ice, 0, |g, a| {
            if g.side == Corp {
                return pick(a, agenda).or(Some(Action::CorpChoice(Order::Amount(n))));
            }
            if n == 3 {
                return Some(Action::Answer(true));
            }
            let steal = Action::Encounter(Choice::Steal);
            a.contains(&steal).then_some(steal)
        });
        if n == 3 {
            assert_eq!(piece(&g, agenda).advancement, 3);
            assert_eq!(g.runner.credits, 2);
            assert!(g.installed().any(|p| p.uid == agenda));
        }
    }
    assert!(has(&g.runner.scored, agenda));
}

// historicalIce:1278
#[test]
fn matching_grip_types_add_tolls_and_the_first_tag_immediately_boosts_hydra() {
    let mut g = table();
    grip(&mut g, 3);
    add(&mut g, "corroder");
    let p = rez(&mut g, "peeping_tom", "rd");
    let hydra = rez(&mut g, "hydra", "hq");
    approach(&mut g, "rd");
    let kind = Action::CorpChoice(Order::Type(crate::Kind::Event));
    drive(
        &mut g,
        |g| {
            g.phase == Phase::Run
                && g.run
                    .as_ref()
                    .is_some_and(|r| r.phase == Window::EncounterIce)
        },
        |_, a| a.contains(&kind).then_some(kind.clone()),
    );
    assert_eq!(run::live_subroutines(&g, piece(&g, p)).count(), 3);
    row(&mut g, p, 0, |_, _| Some(Action::Answer(true)));
    assert_eq!(g.runner.tags, 1);
    let credits = g.corp.credits;
    first(&mut g, hydra, 1);
    assert_eq!(g.corp.credits, credits + 5);
}
