//! GameNET counts payments demanded by Corp cards. A payment with
//! multiple components still earns just one credit.
use super::*;
use crate::run::Choice::{CreditBreak, Steal, Sub};

fn gamenet() -> Board {
    let mut b = table();
    identity(&mut b, "gamenet_where_dreams_are_real");
    b
}

// NRDB 438
#[test]
fn paying_an_ice_ability_trace_or_psi_bid_rewards_the_corp_once() {
    ruling!(
        [438],
        "GameNET sees Runner payment to F2P, trace and Psi ice once per payment"
    );
    for print in ["f2p", "trebuchet", "konjin"] {
        let mut b = gamenet();
        let uid = install(&mut b, print, "rd");
        b.game.rez(uid, 0).unwrap();
        b.game.settle().unwrap();
        run(&mut b, "rd");
        if print == "f2p" {
            until(&mut b, |b| {
                b.game
                    .actions()
                    .contains(&Action::Encounter(CreditBreak(2)))
            });
            exact(&mut b, Action::Encounter(CreditBreak(2)));
            exact(&mut b, Action::Encounter(Sub(0)));
            ready(&mut b, Runner);
            assert_eq!(b.game.runner.credits, 3);
        } else {
            bids(&mut b, 0, 1);
        }
        assert_eq!(b.game.corp.credits, 6, "{print}");
    }
}

fn steal(b: &mut Board) {
    until(b, |b| b.game.actions().contains(&Action::Encounter(Steal)));
    exact(b, Action::Encounter(Steal));
    ready(b, Runner);
}

// NRDB 439
#[test]
fn paying_bellonas_steal_cost_during_a_run_rewards_the_corp() {
    ruling!([439], "paying Bellona on a run triggers GameNET");
    let mut b = gamenet();
    let agenda = top(&mut b, "bellona");
    run(&mut b, "rd");
    steal(&mut b);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.corp.credits, 6);
}

fn taxed_bellona() -> (Board, Uid, Uid) {
    let mut b = gamenet();
    b.game.runner.credits = 20;
    b.game.corp.credits = 20;
    hand(&mut b, "napd_cordon");
    let agenda = install(&mut b, "bellona", "new");
    let asset = install(&mut b, "nanoetching_matrix", "new");
    start(&mut b, Corp);
    b.choose(|a| a["kind"] == "play" && a["id"] == "napd_cordon");
    for _ in 0..2 {
        exact(&mut b, Action::Advance(agenda));
    }
    ready(&mut b, Runner);
    (b, agenda, asset)
}

// NRDB 451
#[test]
fn napd_cordon_and_bellona_form_one_thirteen_credit_demand() {
    ruling!(
        [451],
        "NAPD Cordon and Bellona impose one combined 13-credit demand"
    );
    let (mut b, agenda, _) = taxed_bellona();
    let before = b.game.corp.credits;
    b.run("remote1");
    steal(&mut b);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.runner.credits, 7);
    assert_eq!(b.game.corp.credits, before + 1);
}

// NRDB 438. The reference uses a stand-in asset for a forced loss and
// payment plus an eight-credit steal tax. Exercise the two instructions
// directly and use the equivalent published tax from NAPD Cordon.
#[test]
fn only_actual_corp_demands_during_a_run_reward_gamenet() {
    ruling!(
        [438],
        "GameNET sees only actual Corp-caused losses or payments during the run (fixture)"
    );
    fn instructions(g: &mut crate::Game) {
        g.lose_to_corp(1);
        if crate::pay::ordinary(g) >= 4 {
            crate::pay::demand(g, 4).unwrap();
        }
    }

    let (mut b, _, asset) = taxed_bellona();
    b.game.corp.credits = 5;
    b.run("remote1");
    until(&mut b, |b| {
        b.game.actions().contains(&Action::Encounter(Steal))
    });
    b.game.runner.credits = 0;
    instructions(&mut b.game);
    assert_eq!(b.game.corp.credits, 5);
    b.game.runner.credits = 5;
    instructions(&mut b.game);
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.corp.credits, 7);
    b.game.runner.credits = 20;
    steal(&mut b);
    assert_eq!(b.game.corp.credits, 8);
    assert_eq!(b.game.runner.credits, 7);
    b.run("remote2");
    trash_accessed(&mut b);
    assert!(has(&b.game.corp.discard, asset));
    assert_eq!(b.game.corp.credits, 8);
    assert!(b.game.run.is_none());
    instructions(&mut b.game);
    assert_eq!(b.game.corp.credits, 8);
}
