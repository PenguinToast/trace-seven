//! Boundary prices and temporary effects through the end of a run or turn.
use super::*;

#[test]
fn window_of_opportunity_installs_from_grip_but_the_corp_can_skip_the_free_rez() {
    let mut b = opening();
    let t = hand(&mut b, "corroder");
    let ice = live(&mut b, "ice_wall", "hq");
    start(&mut b, Runner);
    launch(&mut b, "window_of_opportunity");
    b.finish_script(
        "window_of_opportunity",
        &[Card(t), Site("hq")],
        &[Card(ice), Answer(false)],
    );
    assert!(installed(&b, t));
    assert_eq!(
        b.game.runner.credits,
        30 - cost("window_of_opportunity") - cost("corroder")
    );
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
    assert!(!piece(&b, ice).rezzed);
}

#[test]
fn brute_force_hack_can_spend_the_last_credits_to_match_the_rez_cost() {
    let mut b = opening();
    let wall = live(&mut b, "wall_of_static", "rd");
    start(&mut b, Runner);
    let fee = cost("wall_of_static");
    b.game.runner.credits = fee;
    launch(&mut b, "brute_force_hack");
    b.finish_script("brute_force_hack", &[Number(fee)], &[Card(wall)]);
    assert_eq!(b.game.runner.credits, 0);
    assert!(!piece(&b, wall).rezzed);
}

#[test]
fn vamp_can_spend_more_than_the_corp_has_but_the_corp_never_goes_negative() {
    let mut b = runner();
    let atlas = hand(&mut b, "project_atlas");
    b.game.runner.credits = cost("vamp") + 4;
    b.game.corp.credits = 2;
    resolve(&mut b, "vamp", &[Number(4)]);
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.corp.credits, 0);
    assert_eq!(b.game.runner.tags, 1);
    assert!(has(&b.game.corp.hand, atlas));
}

#[test]
fn wanton_destruction_can_spend_every_remaining_click_on_a_single_hq_card() {
    let mut b = runner();
    let atlas = hand(&mut b, "project_atlas");
    // Four clicks remain at resolution in the reference position.
    b.game.runner.clicks = 5;
    resolve(&mut b, "wanton_destruction", &[Number(4)]);
    assert_eq!(b.game.runner.clicks, 0);
    assert!(has(&b.game.corp.discard, atlas));
    assert_eq!(b.game.runner.points, 0);
}

#[test]
fn run_tolls_are_paid_only_on_acceptance_including_the_optional_second_run() {
    for print in ["aircheck", "trick_shot", "chastushka", "overclock"] {
        let second = matches!(print, "aircheck" | "trick_shot");
        let accept = print == "overclock";
        let mut b = opening();
        let server = live(
            &mut b,
            "cold_site_server",
            if second { "new" } else { "hq" },
        );
        b.game.piece_mut(server).unwrap().power = 1;
        start(&mut b, Runner);
        launch(&mut b, print);
        if matches!(print, "aircheck" | "overclock") {
            answer(&mut b, Site("hq"));
        }
        if second {
            b.finish_script(print, &[Answer(true), Answer(false)], &[]);
        } else {
            b.finish_script(print, &[Answer(accept)], &[Access("leave")]);
        }
        assert_eq!(
            b.game.this_turn.successful.len(),
            usize::from(accept || second),
            "{print}"
        );
        assert_eq!(b.game.runner.clicks, 3 - u8::from(accept));
        assert_eq!(b.game.runner.credits, 30 - cost(print) - i16::from(accept));
    }
}

#[test]
fn temporary_strength_threshold_is_checked_when_each_run_starts() {
    for print in ["lean_and_mean", "pushing_the_envelope"] {
        for over in [true, false] {
            let mut b = opening();
            let breaker = install(&mut b, "corroder", "");
            for _ in 0..2 + usize::from(over) {
                if print == "pushing_the_envelope" {
                    hand(&mut b, "sure_gamble");
                } else {
                    install(&mut b, "datasucker", "");
                }
            }
            install(&mut b, "ice_wall", "hq");
            start(&mut b, Runner);
            b.hold(Runner, "approach-ice");
            launch(&mut b, print);
            answer(&mut b, Site("hq"));
            until(&mut b, |b| b.game.window() == Some("approach-ice"));
            assert_eq!(
                crate::run::strength(&b.game, breaker).unwrap(),
                if over { 2 } else { 4 }
            );
            ready(&mut b, Runner);
            assert_eq!(crate::run::strength(&b.game, breaker).unwrap(), 2);
        }
    }
}

#[test]
fn matching_black_hat_spends_the_last_credits_and_boosts_both_centrals_for_one_turn() {
    let mut b = runner();
    b.game.runner.credits = cost("black_hat") + 3;
    resolve(&mut b, "black_hat", &[Number(0), Number(3)]);
    assert_eq!(b.game.runner.credits, 0);
    for site in ["hq", "rd"] {
        let mut put = |print: &str| {
            if site == "hq" {
                hand(&mut b, print)
            } else {
                top(&mut b, print)
            }
        };
        let targets = [(); 2].map(|_| put("hostile_takeover"));
        put("hedge_fund");
        run(&mut b, site);
        assert!(
            targets.iter().all(|&uid| has(&b.game.runner.scored, uid)),
            "{site}"
        );
    }
    b.game.begin_turn(Runner).unwrap();
    b.game.resolve_forced().unwrap();
    b.present();
    ready(&mut b, Runner);
    let next = top(&mut b, "project_atlas");
    top(&mut b, "hedge_fund");
    run(&mut b, "rd");
    assert!(has(&b.game.corp.deck, next));
    assert_eq!(b.game.runner.points, 4);
}

#[test]
fn matching_white_hat_can_shuffle_exactly_two_of_three_revealed_cards() {
    let mut b = runner();
    let a = hand(&mut b, "project_atlas");
    let h = hand(&mut b, "hedge_fund");
    let ice = hand(&mut b, "ice_wall");
    run(&mut b, "archives");
    b.game.runner.credits = cost("white_hat") + 2;
    resolve(
        &mut b,
        "white_hat",
        &[Number(0), Number(2), Card(a), Card(h)],
    );
    assert_eq!(b.game.runner.credits, 0);
    assert!(has(&b.game.corp.deck, a) && has(&b.game.corp.deck, h));
    assert_eq!(hand_ids(&b.game.corp.hand), [ice]);
}

#[test]
fn another_day_another_paycheck_pays_out_on_a_tie_with_both_pools_empty() {
    let mut b = runner();
    resolve(&mut b, "another_day_another_paycheck", &[]);
    let a = hand(&mut b, "project_atlas");
    b.game.runner.credits = 2;
    b.game.corp.credits = 3;
    b.run("hq");
    b.finish_script("another_day_another_paycheck", &[Number(3), Number(2)], &[]);
    assert!(has(&b.game.runner.scored, a));
    assert_eq!(b.game.runner.credits, 2);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn direct_access_can_shuffle_back_even_if_the_run_fails() {
    let mut b = opening();
    live(&mut b, "ice_wall", "hq");
    start(&mut b, Runner);
    let p = resolve(&mut b, "direct_access", &[Site("hq"), Answer(true)]);
    assert!(has(&b.game.runner.deck, p));
    assert!(b.game.this_turn.successful.is_empty());
}

#[test]
fn reprise_can_remove_ice_and_end_without_a_second_run() {
    let mut b = runner();
    top(&mut b, "project_atlas");
    run(&mut b, "rd");
    let ice = live(&mut b, "ice_wall", "hq");
    ready(&mut b, Runner);
    launch(&mut b, "reprise");
    b.finish_script("reprise", &[], &[Card(ice), Answer(false)]);
    assert!(has(&b.game.corp.hand, ice));
    assert_eq!(b.game.this_turn.ran.len(), 1);
}

#[test]
fn recon_can_jack_out_before_the_first_subroutine() {
    let mut b = opening();
    let atlas = hand(&mut b, "project_atlas");
    live(&mut b, "pop_up_window", "hq");
    start(&mut b, Runner);
    resolve(&mut b, "recon", &[Site("hq"), Answer(true)]);
    assert!(b.game.this_turn.successful.is_empty());
    assert!(has(&b.game.corp.hand, atlas));
    assert_eq!(b.game.runner.credits, 30 - cost("recon"));
}

#[test]
fn insight_can_reveal_an_agenda_from_below_the_top_of_rd() {
    let mut b = runner();
    let agenda = top(&mut b, "project_atlas");
    top(&mut b, "ice_wall");
    let order = hand_ids(&b.game.corp.deck[..4]);
    launch(&mut b, "insight");
    b.finish_script(
        "insight",
        &[Answer(true), Card(agenda)],
        &[Card(order[0]), Card(order[2])],
    );
    assert_eq!(b.game.corp.deck[0].uid, agenda);
    assert_eq!(reveals(&b).first(), Some(&piece(&b, agenda).id));
}

#[test]
fn kraken_can_target_the_just_breached_server_or_another_after_a_cyber_threat_steal() {
    for stay in [true, false] {
        let mut b = opening();
        let atlas = if stay {
            discard(&mut b, "project_atlas")
        } else {
            top(&mut b, "project_atlas")
        };
        let ice = ["hq", "rd", "archives"].map(|s| install(&mut b, "ice_wall", s));
        start(&mut b, Runner);
        launch(&mut b, "cyber_threat");
        let attack = if stay { "archives" } else { "rd" };
        exact(
            &mut b,
            Action::Runner(crate::runner::Choice::Assign(Some(attack.into()))),
        );
        b.finish_script("cyber_threat", &[Branch(false)], &[]);
        assert!(has(&b.game.runner.scored, atlas));
        let target = if stay { 2 } else { 0 };
        launch(&mut b, "kraken");
        b.finish_script(
            "kraken",
            &[Site(if stay { "archives" } else { "hq" })],
            &[Card(ice[target])],
        );
        for (i, uid) in ice.into_iter().enumerate() {
            assert_eq!(installed(&b, uid), i != target);
            assert_eq!(has(&b.game.corp.discard, uid), i == target);
        }
    }
}
