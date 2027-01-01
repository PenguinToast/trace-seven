//! Timing-sensitive contest rulings. Replay each choice and interruption
//! through a second board restored from the previous decision.
use super::*;
use crate::test_support::board::identity::exact;

#[test]
fn passing_the_innermost_ice_orders_the_ice_and_server_before_movement() {
    let mut b = table();
    let caprice = live(&mut b, "caprice_nisei", "rd");
    let ice = live(&mut b, "kakugo", "rd");
    install(&mut b, "corroder", "");
    attack(&mut b, ice);
    let grip = b.game.runner.hand.len();
    during(&mut b, |a| {
        a["id"] == "corroder" && a["dynamic"] == "auto-pump-and-break"
    });
    through(&mut b, |b| !b.game.trigger_order().is_empty());
    assert_eq!(b.game.side, Corp);
    assert_eq!(b.game.runner.hand.len(), grip);
    assert_eq!(b.game.trigger_order(), [ice, caprice]);
    let menu = b.game.actions();
    assert_eq!(b.game.order_subject(&menu[0]), Some(ice));
    assert_eq!(b.game.order_subject(&menu[1]), None);
    for ice_first in [true, false] {
        let mut branch = b.reopen();
        let trigger = if ice_first { "passIce" } else { "passAllIce" };
        branch.choose(|a| a["trigger"] == trigger);
        assert!(branch.game.actions().contains(&Action::Bid(0)));
        assert_eq!(branch.game.runner.hand.len(), grip - usize::from(ice_first));
        bids(&mut branch, 0, 0);
        assert_eq!(branch.game.runner.hand.len(), grip - 1);
    }
}

#[test]
fn only_the_first_secret_bid_is_refunded_but_fumiko_hits_both_times() {
    let mut b = table();
    live(&mut b, "hyoubu_research_facility", "new");
    live(&mut b, "fumiko_yamamori", "new");
    live(&mut b, "caprice_nisei", "rd");
    runner(&mut b);
    let credits = b.game.corp.credits;
    let grip = b.game.runner.hand.len();
    for n in 0..2 {
        b.run("rd");
        bid(&mut b, 2, 0);
        if n == 0 {
            b.card("hyoubu_research_facility");
        }
        finish(&mut b);
        assert_eq!(b.game.corp.credits, credits - 2 * n);
        assert_eq!(b.game.runner.hand.len(), grip - n as usize - 1);
    }
}

#[test]
fn chilo_ignores_bernice_failure_then_tags_with_ash_protecting_the_deck() {
    let mut b = table();
    let grid = live(&mut b, "chilo_city_grid", "rd");
    let bernice = live(&mut b, "bernice_mai", "rd");
    top(&mut b, "hedge_fund");
    b.game.corp.credits = 0;
    attack(&mut b, bernice);
    through(&mut b, |b| b.game.actions().contains(&Action::Bid(5)));
    exact(&mut b, Action::Bid(5));
    assert!(has(&b.game.corp.discard, bernice));
    assert_eq!(b.game.runner.tags, 0);
    finish_access(&mut b, grid);
    let ash = live(&mut b, "ash_2x3zb9cy", "rd");
    finish(&mut b);
    b.run("rd");
    through(&mut b, |b| b.game.trigger_order().contains(&ash));
    b.card("ash_2x3zb9cy");
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.run.as_ref().unwrap().breach.access_only, [ash]);
    finish(&mut b);
}

// NRDB 178. Paying to avoid a tag needs two credits at the time of the hit.
#[test]
fn ordering_aryabhata_before_virgo_can_price_city_hall_out_of_prevention() {
    let mut b = table();
    let tech = live(&mut b, "aryabhata_tech", "new");
    let ice = live(&mut b, "virgo", "rd");
    let hall = install(&mut b, "new_angeles_city_hall", "");
    b.game.runner.credits = 2;
    attack(&mut b, ice);
    bid(&mut b, 0, 0);
    assert!(b.game.trigger_order().contains(&tech));
    assert!(b.game.trigger_order().contains(&ice));
    for drain_first in [true, false] {
        let mut branch = b.reopen();
        let handle = branch.game.uid(if drain_first { tech } else { ice });
        branch.choose(|a| a["card"] == handle);
        if !drain_first {
            assert_eq!(branch.game.runner.credits, 2);
            amount(&mut branch, hall, 1);
        }
        let r = &branch.game.runner;
        assert_eq!(r.tags, u16::from(drain_first));
        assert_eq!(r.credits, i16::from(drain_first));
    }
}

// NRDB 107. The prevention window is still inside the run.
#[test]
fn fumiko_damage_is_preventable_before_caprice_ends_the_run() {
    let mut b = table();
    live(&mut b, "fumiko_yamamori", "new");
    let caprice = live(&mut b, "caprice_nisei", "rd");
    let armor = install(&mut b, "plascrete_carapace", "");
    attack(&mut b, caprice);
    bid(&mut b, 1, 0);
    assert!(b.game.run.is_some());
    assert_eq!(b.game.side, Runner);
    assert!(b.game.actions().contains(&Action::Prevent(1)));
    for prevent in [0, 1] {
        let mut branch = b.reopen();
        exact(&mut branch, Action::Prevent(prevent));
        finish(&mut branch);
        assert!(branch.game.run.is_none());
        assert_eq!(piece(&branch, armor).power, 4 - prevent as i16);
        assert_eq!(branch.game.runner.hand.len(), 4 + prevent);
    }
}
