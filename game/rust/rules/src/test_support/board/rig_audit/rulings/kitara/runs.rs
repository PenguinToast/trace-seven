use super::*;

fn start_run(b: &mut Board, server: &str) {
    complete(b, &[]);
    run::start(&mut b.game, server, None, trace7_cards::Run::ANY).unwrap();
}

fn attach(b: &mut Board, hardware: Uid, program: Uid) {
    ability(b, hardware);
    complete(b, &[Card(program)]);
    assert_eq!(piece(b, hardware).host, Some(program));
}

// Kitara:457
#[test]
fn code_replicator_reapproaches_the_same_ice_and_slipstream_crosses_at_that_depth() {
    let mut b = turn(Runner);
    let ice = live(&mut b, "eli_1_0", "rd");
    let target = live(&mut b, "enigma", "hq");
    let q = live(&mut b, "code_replicator", "rd");
    let slip = put(&mut b, "slipstream");
    start_run(&mut b, "rd");
    b.game.run.as_mut().unwrap().ice = Some(ice);
    b.game.trigger_on(q, Event::PassedHere, Some(ice)).unwrap();
    settle(&mut b);
    until(&mut b, &[Branch(true), Answer(true)], |b| {
        has(&b.game.corp.discard, q)
    });
    assert_eq!(b.game.run.as_ref().unwrap().position, 1);
    b.game
        .trigger_on(slip, Event::PassedRezzedAtCentralDepth, Some(ice))
        .unwrap();
    settle(&mut b);
    until(&mut b, &[Card(target), Branch(false), Answer(false)], |b| {
        b.game.run.as_ref().is_some_and(|r| r.server == "hq")
    });
    assert_eq!(b.game.run.as_ref().unwrap().position, 1);
}

// Kitara:477
#[test]
fn mti_inserts_innermost_after_a_rezzed_ice_and_permits_a_jack_out() {
    mti(true);
}

// Kitara:589
#[test]
fn mti_restores_the_innermost_install_after_passing_an_unrezzed_ice() {
    mti(false);
}

fn mti(rezzed: bool) {
    let mut b = turn(Runner);
    identity(&mut b, "mti_mwekundu_life_improved");
    let outer = if rezzed {
        live(&mut b, "eli_1_0", "rd")
    } else {
        install(&mut b, "eli_1_0", "rd")
    };
    let next = hand(&mut b, "enigma");
    complete(&mut b, &[]);
    if rezzed {
        meet(&mut b, "rd");
        for row in 0..2 {
            let pay = Action::Encounter(AccessChoice::ClickBreak(1));
            until(&mut b, &[], |b| b.game.actions().contains(&pay));
            exact(&mut b, pay);
            let select = Action::Encounter(AccessChoice::Sub(row));
            if b.game.actions().contains(&select) {
                exact(&mut b, select);
            }
        }
    } else {
        exact(&mut b, Action::Credit);
        b.run("rd");
    }
    until(&mut b, &[], |b| offered(b, next).is_some());
    take(&mut b, next);
    exact(&mut b, Action::Answer(false));
    exact(&mut b, Action::Answer(true));
    assert!(b.game.run.is_none());
    let network = &b.game.server("rd").unwrap().ice;
    assert_eq!(
        network.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [next, outer]
    );
}

// Kitara:492
#[test]
fn rogue_trading_empties_after_three_tagged_payments_and_corp_can_trash_pad_tap() {
    let mut b = turn(Runner);
    let rogue = put(&mut b, "rogue_trading");
    let tap = put(&mut b, "pad_tap");
    b.game.corp.credits = 15;
    b.game.runner.clicks = 7;
    let n = b.game.runner.credits;
    for _ in 0..3 {
        ability(&mut b, rogue);
        complete(&mut b, &[]);
    }
    assert!(has(&b.game.runner.discard, rogue));
    assert_eq!(b.game.runner.tags, 3);
    assert_eq!(b.game.runner.credits, n + 18);
    action(&mut b, Corp);
    ability(&mut b, tap);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, tap));
    assert_eq!(b.game.corp.credits, 12);
}

// Kitara:510
#[test]
fn freedom_splits_the_trash_cost_and_a_fifth_virus_trashes_the_host_ice() {
    let mut b = turn(Runner);
    let freedom = identity(&mut b, "freedom_khumalo_crypto_anarchist");
    let a = put(&mut b, "consume");
    let c = put(&mut b, "friday_chip");
    let op = hand(&mut b, "hedge_fund");
    edit(&mut b, a).virus = 2;
    edit(&mut b, c).virus = 3;
    b.run("hq");
    let select = Action::Encounter(AccessChoice::TrashWithVirus(freedom));
    until(&mut b, &[], |b| b.game.actions().contains(&select));
    exact(&mut b, select);
    complete(&mut b, &[Card(a), Card(c), Branch(false), Answer(false)]);
    assert_eq!(piece(&b, a).virus + piece(&b, c).virus, 0);
    assert!(has(&b.game.corp.discard, op));
    let host = live(&mut b, "eli_1_0", "rd");
    let x = put(&mut b, "trypano");
    assert_eq!(piece(&b, x).host, Some(host));
    edit(&mut b, x).virus = 4;
    fire(&mut b, x, Event::TurnStarted, &[Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.discard, host));
}

// Kitara:529
#[test]
fn overseer_observes_root_trash_and_jackpot_can_claim_from_a_scoring_kasi_string() {
    let mut b = turn(Runner);
    let matrix = live(&mut b, "overseer_matrix", "new");
    let server = site(&b, matrix);
    let q = live(&mut b, "pad_campaign", &server);
    start_run(&mut b, &server);
    b.game.trash_corp_group(Runner, vec![q], true).unwrap();
    settle(&mut b);
    complete(&mut b, &[Branch(true), Answer(true), Access("leave")]);
    assert_eq!(b.game.runner.tags, 1);
    let kasi = put(&mut b, "kasi_string");
    let jackpot = put(&mut b, "jackpot");
    fire(
        &mut b,
        jackpot,
        Event::TurnStarted,
        &[Branch(true), Answer(true)],
    );
    edit(&mut b, kasi).power = 3;
    let n = b.game.runner.credits;
    fire(
        &mut b,
        kasi,
        Event::FirstRemoteBreachEndedWithoutSteal,
        &[Branch(true), Answer(true), Number(1)],
    );
    assert!(has(&b.game.runner.scored, kasi));
    assert!(has(&b.game.runner.discard, jackpot));
    assert_eq!(b.game.runner.credits, n + 1);
}

// Kitara:550
#[test]
fn because_i_can_returns_the_root_and_marathon_returns_itself_but_blocks_that_server() {
    let mut b = turn(Runner);
    let pad = live(&mut b, "pad_campaign", "new");
    let server = site(&b, pad);
    let other = install(&mut b, "pad_campaign", "new");
    let second = site(&b, other);
    cast(
        &mut b,
        "because_i_can",
        &[Site(&server), Branch(true), Answer(true)],
    );
    assert!(b.accesses.is_empty());
    assert!(has(&b.game.corp.deck, pad));
    let event = cast(&mut b, "marathon", &[Site(&second), Access("leave")]);
    assert!(has(&b.game.runner.hand, event));
    assert!(!b.game.actions().contains(&Action::Run(second)));
}

// Kitara:610
#[test]
fn run_events_choose_a_distinct_remote_and_marathon_bars_its_repeat() {
    for name in ["marathon", "because_i_can", "compile"] {
        let mut b = turn(Runner);
        let q = install(&mut b, "pad_campaign", "new");
        let server = site(&b, q);
        let t = install(&mut b, "pad_campaign", "new");
        let other = site(&b, t);
        let p = launch(&mut b, name);
        let a = choose_preferred(&b, &[Site(&server)]).unwrap();
        let c = choose_preferred(&b, &[Site(&other)]).unwrap();
        assert_ne!(a, c);
        b.choose_index(a, None);
        complete(&mut b, &[Access("leave")]);
        assert!(b.game.run.is_none());
        if name == "marathon" {
            assert!(has(&b.game.runner.hand, p));
            assert!(!b.game.actions().contains(&Action::Run(server)));
            assert!(b.game.actions().contains(&Action::Run(other)));
        } else {
            assert!(has(&b.game.runner.discard, p));
        }
    }
}

// Kitara:569
#[test]
fn a_pump_lasts_into_the_next_run_and_spending_from_flame_out_trashes_the_hosted_program() {
    let mut b = turn(Runner);
    let host = put(&mut b, "flame_out");
    let breaker = hand(&mut b, "corroder");
    play(&mut b, breaker);
    complete(&mut b, &[Card(host), Branch(true)]);
    assert_eq!(piece(&b, breaker).host, Some(host));
    let hw = put(&mut b, "gebrselassie");
    attach(&mut b, hw, breaker);
    let base = strength(&b, breaker);
    start_run(&mut b, "rd");
    run::boost(&mut b.game, breaker, 3);
    settle(&mut b);
    complete(&mut b, &[]);
    start_run(&mut b, "hq");
    assert_eq!(strength(&b, breaker), base + 3);
    b.game.runner.credits = 0;
    pay::ability_pay(&mut b.game, breaker, 1).unwrap();
    assert_eq!(piece(&b, host).credits, 8);
    settle(&mut b);
    complete(&mut b, &[]);
    runner::turn_end(&mut b.game).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, breaker));
}

// Kitara:629
#[test]
fn rehosting_gebrselassie_expires_only_the_extended_bonus_and_never_restores_it() {
    ruling!(gebrselassie_new_host);
    let mut b = turn(Runner);
    let hw = put(&mut b, "gebrselassie");
    let a = put(&mut b, "corroder");
    let c = put(&mut b, "mimic");
    attach(&mut b, hw, a);
    b.game.runner_state.turn_effects.strength.push((a, 2));
    let base = strength(&b, a);
    start_run(&mut b, "rd");
    run::boost(&mut b.game, a, 3);
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(strength(&b, a), base + 3);
    attach(&mut b, hw, c);
    assert_eq!(strength(&b, a), base);
    attach(&mut b, hw, a);
    assert_eq!(strength(&b, a), base);
}

// Kitara:650
#[test]
fn mandatory_net_prevention_blocks_zer0_and_the_formicary_damage_option() {
    ruling!(zer0_mandatory_prevention);
    let mut b = turn(Runner);
    let p = put(&mut b, "zer0");
    let guru = put(&mut b, "guru_davinder");
    live(&mut b, "formicary", "rd");
    grip(&mut b, "sure_gamble", 4);
    complete(&mut b, &[]);
    assert!(offered(&b, p).is_none());
    b.run("rd");
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert!(!successful(&b, "rd"));
    assert_eq!(b.game.runner.hand.len(), 4);
    assert!(installed(&b, guru));
}

// Kitara:667
#[test]
fn gebrselassie_retains_both_berserker_and_takobi_until_the_turn_ends() {
    ruling!(gebrselassie_encounter_bonus);
    let mut b = turn(Runner);
    let hw = put(&mut b, "gebrselassie");
    let blade = put(&mut b, "berserker");
    let takobi = put(&mut b, "takobi");
    attach(&mut b, hw, blade);
    let base = strength(&b, blade);
    live(&mut b, "eli_1_0", "rd");
    edit(&mut b, takobi).power = 2;
    meet(&mut b, "rd");
    reach_ability(&mut b, takobi);
    complete(&mut b, &[Card(blade)]);
    assert_eq!(strength(&b, blade), base + 5);
    b.game.begin_turn(Corp).unwrap();
    assert_eq!(strength(&b, blade), base);
}

#[test]
fn seizure_keeps_the_first_encounter_gain_and_later_increases_on_its_recipient() {
    let mut b = turn(Runner);
    let blade = put(&mut b, "berserker");
    let other = put(&mut b, "corroder");
    let takobi = put(&mut b, "takobi");
    edit(&mut b, takobi).power = 2;
    cast(&mut b, "system_seizure", &[]);
    live(&mut b, "eli_1_0", "rd");
    let base = strength(&b, blade);
    meet(&mut b, "rd");
    reach_ability(&mut b, takobi);
    until(&mut b, &[Card(blade)], |b| {
        b.game.phase == Phase::Run && piece(b, takobi).power == 0
    });
    assert_eq!(strength(&b, blade), base + 5);
    // Berserker's trigger claimed the first increase before Takobi resolved.
    assert_eq!(
        b.game.pump_duration(other),
        crate::run::BoostDuration::Encounter
    );
    until(&mut b, &[Want::BreakWith(blade)], |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::Movement)
    });
    assert_eq!(strength(&b, blade), base + 5);
    complete(&mut b, &[]);
    assert_eq!(strength(&b, blade), base);
}
