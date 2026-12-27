use super::*;

// Legacy:325
#[test]
fn data_breach_and_doppelganger_allow_either_follow_up_order() {
    ruling!(
        [79],
        "Data Breach and Doppelgänger allow both orders of additional runs"
    );
    for first in ["rd", "hq"] {
        let mut b = runner_board();
        let console = put(&mut b, "doppelganger");
        let event = launch(&mut b, "data_breach");
        let mut runs = vec![];
        for _ in 0..64 {
            for e in &b.game.activity().events {
                if let Occurrence::RunStarted { ref server, .. } = e.fact {
                    runs.push(server.clone());
                }
            }
            if done(&b) {
                break;
            }
            let order = if first == "rd" { event } else { console };
            step(
                &mut b,
                &[Card(order), Site("hq"), Answer(true), Branch(true)],
            );
        }
        assert_eq!(runs, ["rd", first, if first == "rd" { "hq" } else { "rd" }]);
    }
}

// Legacy:345
#[test]
fn beth_checks_the_pool_before_the_sales_team_pays_out() {
    ruling!(
        [80],
        "Beth reads the pool at turn start before Corporate Sales Team pays out"
    );
    let mut b = runner_board();
    put(&mut b, "beth_kilrain_chang");
    let sales = scored(&mut b, "corporate_sales_team", Corp);
    edit(&mut b, sales).credits = 10;
    b.game.corp.credits = 9;
    // Isolate start-of-turn triggers from Iain’s separate behind-on-points bonus.
    b.game.runner.points = b.game.corp.points;
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!((b.game.runner.credits, b.game.corp.credits), (31, 10));
}

// Legacy:358
#[test]
fn net_mercur_credit_survives_pool_loss_and_funds_an_install() {
    ruling!(
        [91],
        "Net Mercur credits survive pool losses and can still pay an install cost"
    );
    let mut b = runner_board();
    let net = put(&mut b, "net_mercur");
    edit(&mut b, net).credits = 2;
    b.game.gain(Runner, -30).unwrap();
    assert_eq!(piece(&b, net).credits, 2);
    let target = hand(&mut b, "corroder");
    let a = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..} if *uid==target))
        .unwrap();
    exact(&mut b, a);
    complete(&mut b, &[]);
    assert_eq!((b.game.runner.credits, piece(&b, net).credits), (0, 0));
    assert!(installed(&b, target));
}

// Legacy:369
#[test]
fn adam_skips_opening_reveals_for_find_the_truth_and_reveals_subsequent_draws() {
    ruling!(
        [92],
        "Adam hides the opening hand but reveals subsequent draws with Find the Truth"
    );
    use crate::test_support::board::identity::deal;
    let mut b = deal("setup", "adam_compulsive_hacker", "starter");
    let skip = Action::Name(crate::id("always_be_running").unwrap());
    assert!(b.game.actions().contains(&skip));
    exact(&mut b, skip);
    let reveals = |b: &Board| {
        b.game
            .activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Reveal { side: Runner, .. }))
            .count()
    };
    until(&mut b, &[], |b| {
        assert_eq!(reveals(b), 0);
        done(b)
    });
    assert!(b.game.rig.iter().any(|p| p.id.name() == "find_the_truth"));
    b.game.begin_recording();
    b.game.draw(Runner, 1).unwrap();
    settle(&mut b);
    assert_eq!(reveals(&b), 1);
}

// Legacy:384
#[test]
fn en_passant_trashes_passed_ice_after_emergency_shutdown() {
    ruling!(
        [101],
        "En Passant trashes ice passed rezzed then derezzed by Emergency Shutdown"
    );
    let mut b = runner_board();
    let breaker = put(&mut b, "corroder");
    let event = hand(&mut b, "en_passant");
    let wall = live(&mut b, "ice_wall", "hq");
    attack(&mut b, "hq", &[Want::BreakWith(breaker)]);
    assert!(piece(&b, wall).rezzed);
    cast(&mut b, "emergency_shutdown", &[Card(wall)]);
    assert!(!piece(&b, wall).rezzed);
    play(&mut b, event);
    complete(&mut b, &[Card(wall)]);
    assert!(has(&b.game.corp.discard, wall));
}

// Legacy:397
#[test]
fn paige_piper_shuffle_stops_frantic_coding_from_tracking_the_stack() {
    ruling!(
        [102],
        "Paige Piper shuffles and ends Frantic Coding’s ability to track the remainder"
    );
    let mut b = runner_board();
    put(&mut b, "paige_piper");
    fresh_install(&mut b);
    let other = top(&mut b, "corroder");
    let program = top(&mut b, "corroder");
    let before = b.game.runner.deck.len();
    cast(
        &mut b,
        "frantic_coding",
        &[Card(program), Number(1), Answer(true), Branch(true)],
    );
    assert!(installed(&b, program));
    assert!(has(&b.game.runner.discard, other));
    assert_eq!(b.game.runner.deck.len(), before - 2);
}

// Legacy:410
#[test]
fn joshua_tags_an_untagged_runner_too_late_for_citadel_sanctuary() {
    ruling!(
        [105],
        "Joshua B. tags an untagged Runner too late for Citadel Sanctuary"
    );
    let mut b = runner_board();
    put(&mut b, "joshua_b");
    put(&mut b, "citadel_sanctuary");
    start(&mut b);
    complete(&mut b, &[Answer(true), Branch(true)]);
    assert_eq!(b.game.runner.clicks, 5);
    end_effects(&mut b, &[]);
    assert_eq!(b.game.runner.tags, 1);
}

// Legacy:420
#[test]
fn on_the_lam_is_a_condition_so_wasteland_does_not_pay_out() {
    ruling!(
        [110],
        "On the Lam is a hosted condition and its trash gives no Wasteland income"
    );
    let mut b = runner_board();
    let host = put(&mut b, "wasteland");
    let event = cast(&mut b, "on_the_lam", &[Card(host)]);
    let before = b.game.runner.credits;
    b.game.tag(3).unwrap();
    settle(&mut b);
    complete(&mut b, &[Number(3), Card(event)]);
    assert!(has(&b.game.runner.discard, event));
    assert_eq!((b.game.runner.tags, b.game.runner.credits), (0, before));
    let other = top(&mut b, "on_the_lam");
    let peddler = put(&mut b, "street_peddler");
    assert_eq!(piece(&b, other).host, Some(peddler));
    assert!(!runner::installable_hosted(&b.game, peddler).any(|p| p.uid == other));
}

// Legacy:436
#[test]
fn cold_read_counts_the_program_whose_credit_funded_an_ability() {
    ruling!(
        [111],
        "Spending a Cloak credit counts as using that program during Cold Read"
    );
    let mut b = runner_board();
    let cloak = put(&mut b, "cloak");
    let breaker = put(&mut b, "corroder");
    launch(&mut b, "cold_read");
    until(&mut b, &[Site("hq")], |b| b.game.run.is_some());
    assert!(pay::pay_and_check_stealth(&mut b.game, breaker, 5).unwrap());
    assert_eq!(piece(&b, cloak).credits, 0);
    complete(&mut b, &[Card(cloak)]);
    assert!(has(&b.game.runner.discard, cloak));
    assert!(installed(&b, breaker));
}

// Legacy:453
#[test]
fn aaron_removes_a_tag_even_on_an_empty_stack_and_draws_even_untagged() {
    ruling!(
        [115],
        "Aaron Marrón resolves as much as possible after spending a power counter"
    );
    for tags in [0, 1] {
        for empty in [false, true] {
            let mut b = runner_board();
            let aaron = put(&mut b, "aaron_marron");
            edit(&mut b, aaron).power = 1;
            b.game.runner.tags = tags;
            if empty {
                b.game.runner.deck.clear()
            }
            ability(&mut b, aaron);
            complete(&mut b, &[]);
            assert_eq!(b.game.runner.hand.len(), usize::from(!empty));
            assert_eq!((b.game.runner.tags, piece(&b, aaron).power), (0, 0));
        }
    }
}

// Legacy:468
#[test]
fn two_encores_queue_two_complete_extra_turns() {
    ruling!([116], "Two Encores queue two extra turns");
    let mut b = runner_board();
    b.game.runner.clicks = 5;
    for site in ["rd", "hq", "archives"] {
        attack(&mut b, site, &[])
    }
    for _ in 0..2 {
        let p = hand(&mut b, "encore");
        assert!(playable(&b, p));
        play(&mut b, p);
        complete(&mut b, &[]);
        assert!(has(&b.game.runner.removed, p));
    }
    for left in [2, 1] {
        assert_eq!(b.game.runner_state.extra_turns, left);
        b.game.runner.clicks = 0;
        exact(&mut b, Action::EndTurn);
        complete(&mut b, &[]);
        assert_eq!(b.game.active, Runner);
    }
    assert_eq!(b.game.runner_state.extra_turns, 0);
}
