//! Run and approach decisions in auditUpgradeChoices.test.ts.
use super::super::roots::{activate, answer, select, through};
use super::*;
use crate::Event;

fn advanced_ice(b: &mut Board) {
    let ice = install(b, "ice_wall", "rd");
    b.game.piece_mut(ice).unwrap().advancement = 1;
}

fn approach(b: &mut Board, cost: Run) {
    for _ in 0..32 {
        if b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::ApproachCost)
        {
            assert!(run::early(&b.game).is_none());
            take(b, Encounter(cost));
            return;
        }
        explicit(b, Continue);
    }
    panic!("did not reach approach cost")
}

#[test]
fn ending_at_cayambe_lynn_or_giordano_saves_the_toll_and_denies_the_breach() {
    for print in ["cayambe_grid", "k_p_lynn", "giordano_memorial_field"] {
        let mut b = table(Runner);
        let root = live(&mut b, print, "rd");
        if print == "giordano_memorial_field" {
            scored(&mut b, "hostile_takeover", Runner);
        }
        advanced_ice(&mut b);
        let prize = top(&mut b, "vanity_project");
        start(&mut b, "rd");
        if print == "cayambe_grid" {
            approach(&mut b, Run::EndRun);
        } else {
            answer(&mut b, root, false);
        }
        finish(&mut b);
        assert!(has(&b.game.corp.deck, prize));
        assert_eq!(b.game.runner.credits, 30);
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(success(&b, "rd"), print == "giordano_memorial_field");
    }
}

#[test]
fn manegarm_charges_only_the_chosen_resource_and_denies_theft_on_end() {
    for cost in [Run::Spend(2), Run::Pay(5), Run::EndRun] {
        let mut b = table(Runner);
        live(&mut b, "manegarm_skunkworks", "rd");
        let prize = top(&mut b, "hostile_takeover");
        start(&mut b, "rd");
        through(&mut b, |b| b.game.actions().contains(&Encounter(cost)));
        take(&mut b, Encounter(cost));
        finish(&mut b);
        assert_eq!(
            b.game.runner.clicks,
            if cost == Run::Spend(2) { 2 } else { 4 }
        );
        assert_eq!(
            b.game.runner.credits,
            if cost == Run::Pay(5) { 25 } else { 30 }
        );
        assert_eq!(has(&b.game.runner.scored, prize), cost != Run::EndRun);
    }
}

#[test]
fn daruma_may_stay_or_trade_an_asset_for_a_stealable_agenda() {
    for swap in [false, true] {
        let mut b = table(Runner);
        let root = live(&mut b, "daruma", "new");
        let server = site(&b, root);
        let old = install(&mut b, "pad_campaign", &server);
        let agenda = hand(&mut b, "hostile_takeover");
        start(&mut b, &server);
        answer(&mut b, root, swap);
        if swap {
            // Either mandatory pick can resolve automatically when unique.
            for uid in [old, agenda] {
                if b.game.actions().contains(&Select(uid)) {
                    select(&mut b, root, uid);
                }
            }
            assert!(has(&b.game.corp.hand, old));
            assert_eq!(site(&b, agenda), server);
            assert_eq!(b.game.side, Runner);
            answer(&mut b, root, false);
        }
        finish(&mut b);
        assert!(if swap {
            has(&b.game.corp.discard, root)
        } else {
            installed(&b, root)
        });
        assert!(if swap {
            has(&b.game.corp.hand, old)
        } else {
            installed(&b, old)
        });
        assert_eq!(has(&b.game.runner.scored, agenda), swap);
    }
}

#[test]
fn letheia_can_decline_after_unequal_bids_or_redirect_and_allow_jack_out() {
    for redirect in [false, true] {
        let mut b = table(Runner);
        let root = live(&mut b, "letheia_nisei", "rd");
        install(&mut b, "ice_wall", "rd");
        let target = top(&mut b, "hostile_takeover");
        start(&mut b, "rd");
        through(&mut b, |b| b.game.actions().contains(&Bid(2)));
        take(&mut b, Bid(2));
        take(&mut b, Bid(0));
        answer(&mut b, root, redirect);
        if redirect {
            answer(&mut b, root, true);
        }
        finish(&mut b);
        assert_eq!(b.game.corp.credits, 28);
        assert!(if redirect {
            has(&b.game.corp.discard, root)
        } else {
            installed(&b, root)
        });
        assert_eq!(has(&b.game.runner.scored, target), !redirect);
    }
}

#[test]
fn letheia_keeps_the_jack_out_choice_when_trashing_her_removes_the_remote() {
    for (protected, jack_out, locked) in [
        (false, false, false),
        (false, true, false),
        (false, true, true),
        (true, true, false),
    ] {
        let mut b = table(Runner);
        let root = live(&mut b, "letheia_nisei", "new");
        let server = site(&b, root);
        if protected {
            install(&mut b, "ice_wall", &server);
        }
        start(&mut b, &server);
        through(&mut b, |b| b.game.actions().contains(&Bid(2)));
        b.game.run.as_mut().unwrap().run_effects_mut().no_jack_out = locked;
        take(&mut b, Bid(2));
        take(&mut b, Bid(0));
        answer(&mut b, root, true);
        assert!(has(&b.game.corp.discard, root));
        assert_eq!(b.game.server(&server).is_some(), protected);
        assert_eq!(
            b.game.activity().events.iter().any(|e| matches!(
                &e.fact,
                crate::Occurrence::Redirected { server: to, outside: true, .. } if to == &server
            )),
            protected
        );
        assert_eq!(b.game.side, Runner);
        assert!(matches!(
            b.game.prompt.map(|p| p.effect),
            Some(Effect::OfferJackOut { named: true })
        ));
        answer(&mut b, root, jack_out);
        // Only paid windows may remain. Neither answer counts as a
        // failed run if the attacked server has disappeared.
        through(&mut b, |b| b.game.phase == Phase::Action);
        assert!(b.game.run.is_none());
        assert!(!success(&b, &server));
        assert_eq!(b.game.failed_run, protected.then_some(b.game.serial));
    }
}

#[test]
fn batty_trashes_and_charges_both_equal_bids_without_firing_ice_wall() {
    let mut b = table(Runner);
    let root = live(&mut b, "marcus_batty", "rd");
    live(&mut b, "ice_wall", "rd");
    start(&mut b, "rd");
    paid_during_run(&mut b, root);
    explicit(&mut b, Bid(2));
    explicit(&mut b, Bid(2));
    assert!(has(&b.game.corp.discard, root));
    assert!(b.game.run.is_some());
    assert_eq!(b.game.corp.credits, 28);
    assert_eq!(b.game.runner.credits, 28);
}

#[test]
fn drone_screen_does_not_trace_an_untagged_runner_or_damage_on_a_tie() {
    let mut b = table(Runner);
    let grip = hand(&mut b, "diesel");
    live(&mut b, "drone_screen", "rd");
    start(&mut b, "rd");
    assert_eq!(trace(&b), None);
    assert!(has(&b.game.runner.hand, grip));
    b.game.runner.tags = 1;
    b.game.trigger_attacked_roots(Event::RunStarted).unwrap();
    b.game.settle().unwrap();
    assert_eq!(trace(&b), Some(3));
    explicit(&mut b, Bid(0));
    explicit(&mut b, Bid(3));
    assert!(has(&b.game.runner.hand, grip));
    assert_eq!(b.game.runner.credits, 27);
}

#[test]
fn georgia_must_move_then_damages_only_for_a_failed_run_at_the_new_server() {
    let mut b = table(Corp);
    let root = live(&mut b, "georgia_emelyov", "hq");
    activate(&mut b, root);
    let choices = b.offers();
    let mut destinations = choices
        .iter()
        .map(|a| a["server"].as_str().or_else(|| a["mode"].as_str()).unwrap())
        .collect::<Vec<_>>();
    destinations.sort();
    assert_eq!(destinations, ["archives", "rd"]);
    b.choose(|a| a["server"] == "archives" || a["mode"] == "archives");
    assert_eq!(site(&b, root), "archives");
    assert_eq!(b.game.corp.credits, 28);
    let grip = hand(&mut b, "diesel");
    b.game.active = Runner;
    b.game.side = Runner;
    for server in ["hq", "archives"] {
        start(&mut b, server);
        run::finish(&mut b.game).unwrap();
        b.game.settle().unwrap();
        finish(&mut b);
        assert!(has(
            if server == "hq" {
                &b.game.runner.hand
            } else {
                &b.game.runner.discard
            },
            grip
        ));
    }
}

#[test]
fn anoetic_void_charges_only_on_acceptance_and_spares_the_unselected_agenda() {
    for yes in [false, true] {
        let mut b = table(Runner);
        let cost = [hand(&mut b, "hedge_fund"), hand(&mut b, "ice_wall")];
        let prize = hand(&mut b, "hostile_takeover");
        let root = live(&mut b, "anoetic_void", "rd");
        start(&mut b, "rd");
        answer(&mut b, root, yes);
        if yes {
            for uid in cost {
                select(&mut b, root, uid);
            }
        }
        assert_eq!(b.game.run.is_none(), yes);
        let c = &b.game.corp;
        assert_eq!(c.credits, if yes { 28 } else { 30 });
        for uid in cost {
            assert!(has(if yes { &c.discard } else { &c.hand }, uid));
        }
        assert!(has(&c.hand, prize));
    }
}

#[test]
fn cayambe_and_manegarm_charge_at_approach_without_an_early_answer() {
    for cost in [Run::EndRun, Run::Spend(2), Run::Pay(5)] {
        let mut b = table(Runner);
        live(
            &mut b,
            if cost == Run::EndRun {
                "cayambe_grid"
            } else {
                "manegarm_skunkworks"
            },
            "rd",
        );
        advanced_ice(&mut b);
        start(&mut b, "rd");
        approach(&mut b, cost);
        assert_eq!(b.game.run.is_none(), cost == Run::EndRun);
        assert_eq!(
            b.game.runner.credits,
            if cost == Run::Pay(5) { 25 } else { 30 }
        );
        assert_eq!(
            b.game.runner.clicks,
            if cost == Run::Spend(2) { 2 } else { 4 }
        );
    }
}
