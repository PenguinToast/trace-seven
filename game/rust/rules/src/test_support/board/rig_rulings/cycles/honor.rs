use super::*;

#[test]
fn logos_tutors_after_a_score_before_window_and_delivery_choose_exact_copies() {
    let mut g = setup();
    rig(&mut g, "logos");
    let window = rig(&mut g, "window");
    let desired = top(&mut g, "legwork");
    assert_eq!(g.hand_limit(Runner), 6);
    assert_eq!(runner::max_memory(&g), 5);
    started(&mut g);
    settle(&mut g);
    assert_eq!(g.runner.credits, 30);
    let agenda = put(&mut g, "hostile_takeover", "new");
    score(&mut g, agenda);
    let previous = g.uid(desired);
    g.begin_recording();
    play(&mut g, |g, m| target(g, m, desired).or_else(|| yes(m)));
    assert!(has(&g.runner.hand, desired));
    assert_ne!(g.uid(desired), previous);
    let fetched = crate::Source::from(piece(&g, desired));
    assert!(g.activity().events.iter().any(|e| matches!(&e.fact,
        crate::Occurrence::ToHand { card, from:crate::Location::Deck,
            public:false, revealed:false } if *card == fetched)));
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(&e.fact, crate::Occurrence::Reveal { .. }))
    );
    back_to_runner(&mut g);
    started(&mut g);
    settle(&mut g);
    assert_eq!(g.runner.credits, 32);
    let bottom = g.runner.deck.last().unwrap().uid;
    activate(&mut g, window);
    settle(&mut g);
    assert!(has(&g.runner.hand, bottom));
    let fourth = g.runner.deck[3].uid;
    cast(&mut g, "express_delivery");
    play(&mut g, |g, m| target(g, m, fourth));
    assert!(has(&g.runner.hand, fourth));
}

#[test]
fn planned_assault_spends_the_double_click_and_terminal_discount_before_legwork() {
    let mut g = game("ken_express_tenma_disappeared_clone");
    rig(&mut g, "public_terminal");
    let run = top(&mut g, "running_interference");
    g.runner.clicks = 2;
    let plan = cast(&mut g, "planned_assault");
    drive(&mut g, done, |g, m| target(g, m, run).or_else(|| skip(m)));
    assert_eq!(g.runner.clicks, 0);
    assert!(has(&g.runner.discard, run));
    let price = |p| piece(&g, p).id.card().cost.unwrap();
    assert_eq!(g.runner.credits, 32 - price(plan) - price(run));
    assert_eq!(g.runner_state.this_turn.played_run, Some(g.serial));
    back_to_runner(&mut g);
    g.runner.clicks = 2;
    for _ in 0..3 {
        add(&mut g, "hedge_fund");
    }
    g.begin_recording();
    cast(&mut g, "legwork");
    pass(&mut g);
    assert_eq!(access_count(&g), 3);
}

#[test]
fn feint_bypasses_two_without_breach_and_allows_the_pistol_and_bug() {
    let mut g = game("silhouette_stealth_operative");
    let bug = add(&mut g, "bug");
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a,Action::Install{uid,..} if *uid==bug))
    );
    let pistol = rig(&mut g, "unregistered_s_w_35");
    for _ in 0..2 {
        rez(&mut g, "ice_wall", "hq");
    }
    let ash = put(&mut g, "ash_2x3zb9cy", "new");
    cast(&mut g, "feint");
    drive(&mut g, done, |g, m| {
        target(g, m, ash)
            .filter(|a| matches!(a, Action::Select(_)))
            .or_else(|| skip(m))
    });
    assert!(g.this_turn.successful.servers().iter().any(|s| s == "hq"));
    assert!(!g.this_turn.breached.iter().any(|s| s == "hq"));
    runner::install_free(&mut g, bug).unwrap();
    settle(&mut g);
    g.rez(ash, 0).unwrap();
    settle(&mut g);
    g.runner.clicks = 4;
    activate(&mut g, pistol);
    play(&mut g, |g, m| target(g, m, ash));
    assert!(has(&g.corp.discard, ash));
    assert_eq!(g.runner.clicks, 2);
    let before = g.runner.credits;
    g.draw(Corp, 2).unwrap();
    play(&mut g, |_, m| yes(m));
    assert_eq!(g.runner.credits, before - 4);
}

#[test]
fn security_testing_replaces_only_the_first_success_and_early_bird_is_first_action_only() {
    let mut g = setup();
    rig(&mut g, "security_testing");
    started(&mut g);
    play(&mut g, |_, m| central(m, "hq"));
    g.runner.clicks = 5;
    let bird = cast(&mut g, "early_bird");
    drive(&mut g, done, |_, m| central(m, "hq"));
    assert_eq!(g.runner.clicks, 5);
    assert_eq!(
        g.runner.credits,
        32 - piece(&g, bird).id.card().cost.unwrap()
    );
    assert!(!g.this_turn.breached.iter().any(|s| s == "hq"));
    approach(&mut g, "hq");
    pass(&mut g);
    assert!(g.this_turn.breached.iter().any(|s| s == "hq"));
    let next = add(&mut g, "early_bird");
    ready(&mut g);
    assert!(legal_play(&g, next).is_none());
}

#[test]
fn push_your_luck_hides_seven_until_the_corp_commits_to_parity() {
    for correct in [false, true] {
        let mut g = setup();
        let e = cast(&mut g, "push_your_luck");
        let balance = 30 - piece(&g, e).id.card().cost.unwrap();
        g.apply(Action::Bid(7)).unwrap();
        assert_eq!(g.side, Corp);
        assert_eq!(g.runner.credits, balance);
        let v = view::view(&g, Corp, &g.actions());
        assert!(!v["promptMessage"].to_string().contains('7'));
        assert!(v["psiBid"].is_null());
        g.apply(Answer(correct)).unwrap();
        settle(&mut g);
        assert_eq!(g.runner.credits, balance + if correct { -7 } else { 7 });
    }
}

#[test]
fn grappling_hook_leaves_only_the_second_subroutine_and_also_loses_coherence_chip() {
    let mut g = setup();
    rez(&mut g, "rototurret", "hq");
    let chip = rig(&mut g, "q_coherence_chip");
    let hook = add(&mut g, "grappling_hook");
    let virus = add(&mut g, "medium");
    cast(&mut g, "mass_install");
    play(&mut g, |g, m| targets(g, m, &[hook, virus]));
    assert!(has(&g.rig, hook));
    approach(&mut g, "hq");
    let keep = Encounter(Choice::KeepSub {
        uid: hook,
        except: 1,
    });
    drive(&mut g, |g| g.actions().contains(&keep), |_, _| None);
    g.apply(keep).unwrap();
    settle(&mut g);
    let subs = &g.run.as_ref().unwrap().subs;
    assert_eq!(subs.iter().filter(|s| s.broken).count(), 1);
    assert!(subs[0].broken && !subs[1].broken);
    pass(&mut g);
    for p in [chip, hook] {
        assert!(has(&g.runner.discard, p));
    }
    assert!(has(&g.rig, virus));
    assert!(g.this_turn.successful.is_empty());
}

#[test]
fn oracle_prediction_bagbiters_hand_size_and_donut_affect_both_sides() {
    let mut g = setup();
    let oracle = rig(&mut g, "oracle_may");
    let contact = rig(&mut g, "tri_maf_contact");
    let predicted = top(&mut g, "legwork");
    activate(&mut g, oracle);
    play(&mut g, |_, m| {
        prefer(m, Action::Runner(runner::Choice::Type(crate::Kind::Event)))
    });
    assert!(has(&g.runner.hand, predicted));
    assert_eq!(g.runner.credits, 32);
    rig(&mut g, "theophilius_bagbiter");
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.hand_limit(Runner), 0);
    activate(&mut g, contact);
    settle(&mut g);
    ready(&mut g);
    assert_eq!(g.hand_limit(Runner), 2);
    assert!(ability(&g, contact).is_none());
    rig(&mut g, "donut_taganes");
    let call = add(&mut g, "calling_in_favors");
    let price = piece(&g, call).id.card().cost.unwrap() + 1;
    assert_eq!(event_cost(&g, call), price);
    let hedge = add(&mut g, "hedge_fund");
    g.active = Corp;
    g.side = Corp;
    assert_eq!(event_cost(&g, hedge), 6);
    back_to_runner(&mut g);
    let n = g
        .rig
        .iter()
        .filter(|p| p.id.card().has_subtype("connection"))
        .count() as i16;
    use_event(&mut g, call);
    settle(&mut g);
    assert_eq!(g.runner.credits, 2 + n - price);
    let spare = add(&mut g, "tri_maf_contact");
    g.trash(spare).unwrap();
    settle(&mut g);
    g.draw(Runner, 2).unwrap();
    settle(&mut g);
    g.trash(contact).unwrap();
    settle(&mut g);
    assert!(g.runner.hand.is_empty());
}
