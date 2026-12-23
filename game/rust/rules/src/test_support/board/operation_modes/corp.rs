//! Multi-card resolutions from tests/engine/corpCardOutcomes.test.ts.
//! The rig fixture has no opening hands and starts both seats at 30 credits.
use super::super::{
    identity::identity,
    program_audit::{fixture as rig, next, put, run_to_end},
    roots::{ability, site},
};
use super::outcomes::grant;
use super::*;

fn corp() -> Board {
    let mut b = rig();
    b.game.side = Corp;
    b.game.active = Corp;
    b.game.combined = true;
    b
}

#[test]
fn hansei_review_and_hospitality_trash_then_return_the_same_agenda() {
    let mut b = corp();
    let greenmail = hand(&mut b, "greenmail");
    play(&mut b, "hansei_review");
    if pending(&b) {
        select(&mut b, greenmail);
    }
    assert_eq!(b.game.corp.credits, 35);
    assert!(has(&b.game.corp.discard, greenmail));
    play(&mut b, "corporate_hospitality");
    select(&mut b, greenmail);
    assert_eq!(b.game.corp.credits, 37);
    assert!(has(&b.game.corp.hand, greenmail));
    assert_eq!(b.game.corp.hand.len(), 3);
}

#[test]
fn terminal_operations_still_trigger_the_end_of_the_action_phase_once() {
    for threat in [0, 3] {
        let mut b = corp();
        identity(&mut b, "nebula_talent_management_making_stars");
        b.game.interference_last_turn = true;
        b.game.runner.points = threat;
        for _ in 0..6 {
            hand(&mut b, "hedge_fund");
        }
        let balance = b.game.corp.credits;
        play(&mut b, "oppo_research");
        if threat == 3 {
            assert_eq!(b.game.corp.identity.face, 0);
            b = b.reopen();
            exact(&mut b, Action::Answer(true));
        }
        assert_eq!(b.game.phase, Phase::Discard);
        assert_eq!(b.game.corp.clicks, 0);
        assert_eq!(b.game.corp.identity.face, 1);
        assert_eq!(
            b.game.corp.credits,
            balance - 2 - if threat == 3 { 5 } else { 0 } + 1
        );
        assert_eq!(b.game.runner.tags, if threat == 3 { 4 } else { 2 });
        assert_eq!(b.reopen().game.corp.credits, b.game.corp.credits);
    }
}

#[test]
fn reversed_nebula_stacks_one_click_with_nanomanagement_and_does_not_repeat_it() {
    let mut b = corp();
    identity(&mut b, "nebula_talent_management_making_stars");
    b.game.corp.identity.face = 1;
    for print in ["nanomanagement", "hedge_fund"] {
        let op = hand(&mut b, print);
        grant(&mut b, op);
        finish(&mut b);
        assert_eq!(b.game.corp.clicks, 7);
    }
}

#[test]
fn bring_them_home_returns_exactly_two_of_three_to_the_top_and_ends_actions() {
    let mut b = corp();
    b.game.stolen_last_turn = true;
    b.game.interference_last_turn = true;
    let cards = ["unity", "cleaver", "carmen"].map(|p| hand(&mut b, p));
    play(&mut b, "bring_them_home");
    resolve(&mut b, |b| {
        b.game
            .actions()
            .iter()
            .position(|a| a == &next(&b.game))
            .unwrap()
    });
    assert_eq!(b.game.runner.hand.len(), 1);
    assert!(
        cards
            .iter()
            .all(|&p| has(&b.game.runner.deck[..2], p) || has(&b.game.runner.hand, p))
    );
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn sync_rerouting_collects_the_pool_and_tags_on_the_very_next_run() {
    let mut b = corp();
    play(&mut b, "sync_rerouting");
    runner(&mut b);
    b.game.runner.credits = 4;
    for tags in [0, 1] {
        run_to_end(&mut b.game, "hq", |_| None);
        assert_eq!(b.game.runner.credits, 0);
        assert_eq!(b.game.runner.tags, tags);
    }
}

#[test]
fn shipment_splits_one_and_three_and_charlotte_trashes_for_the_single_counter() {
    let mut b = corp();
    let charlotte = live(&mut b, "charlotte_cacador", "new");
    let agenda = install(&mut b, "offworld_office", "new");
    let shipment = hand(&mut b, "shipment_from_vladisibirsk");
    b.game.runner.tags = 1;
    assert!(!b.game.can_grant_operation(piece(&b, shipment)));
    b.game.runner.tags = 2;
    play_copy(&mut b, shipment);
    for uid in [charlotte, agenda, agenda, agenda] {
        select(&mut b, uid);
    }
    assert_eq!(piece(&b, charlotte).advancement, 1);
    assert_eq!(piece(&b, agenda).advancement, 3);
    finish(&mut b);
    ability(&mut b, charlotte, 0);
    assert!(has(&b.game.corp.discard, charlotte));
    assert_eq!(b.game.corp.credits, 32);
}

#[test]
fn realloc_refunds_printed_rez_costs_after_free_rezzes() {
    let mut b = corp();
    let a = live(&mut b, "palisade", "hq");
    let c = live(&mut b, "diviner", "rd");
    assert_eq!(b.game.corp.credits, 30);
    play(&mut b, "realloc");
    resolve(&mut b, |b| {
        [a, c].into_iter().find_map(|uid| offered(b, uid)).unwrap()
    });
    assert!(!piece(&b, a).rezzed && !piece(&b, c).rezzed);
    assert_eq!(b.game.corp.credits, 35);
}

#[test]
fn hype_machine_trashes_itself_to_advance_an_agenda_in_its_root() {
    let mut b = corp();
    let office = install(&mut b, "offworld_office", "new");
    let s = site(&b, office);
    let hype = live(&mut b, "hype_machine", &s);
    b.game.phase = Phase::Response;
    b.game.side = Corp;
    ability(&mut b, hype, 0);
    if pending(&b) {
        select(&mut b, office);
    }
    assert!(has(&b.game.corp.discard, hype));
    assert_eq!(piece(&b, office).advancement, 1);
}

#[test]
fn working_prototype_counts_its_own_rez_and_the_next_ice_before_cashing_out() {
    let mut b = corp();
    let proto = live(&mut b, "working_prototype", "new");
    finish(&mut b);
    assert_eq!(piece(&b, proto).power, 1);
    live(&mut b, "tithe", "hq");
    finish(&mut b);
    assert_eq!(piece(&b, proto).power, 2);
    ability(&mut b, proto, 0);
    assert_eq!(piece(&b, proto).power, 1);
    assert_eq!(b.game.corp.credits, 33);
}

#[test]
fn reduced_service_buys_four_power_and_loses_one_to_a_run_elsewhere() {
    let mut b = corp();
    let root = live(&mut b, "reduced_service", "rd");
    super::super::identity::amount(&mut b, 4);
    assert_eq!(piece(&b, root).power, 4);
    assert_eq!(b.game.corp.credits, 26);
    runner(&mut b);
    run_to_end(&mut b.game, "archives", |_| None);
    assert_eq!(piece(&b, root).power, 3);
}

#[test]
fn mercia_moves_from_rd_to_hq_after_installing_its_second_defender_for_free() {
    let mut b = corp();
    let mercia = live(&mut b, "mercia_b4ll4rd", "rd");
    let first = install(&mut b, "palisade", "hq");
    let next = hand(&mut b, "tithe");
    b.game.corp.clicks = 0;
    finish(&mut b);
    if b.game.actions().contains(&Action::EndTurn) {
        exact(&mut b, Action::EndTurn);
    }
    super::super::roots::select(&mut b, mercia, next);
    b.choose(|a| a["server"] == "hq" || a["mode"] == "hq");
    if b.game.phase == Phase::Replace {
        decline(&mut b);
    }
    finish(&mut b);
    for p in [mercia, first, next] {
        assert_eq!(site(&b, p), "hq");
    }
    assert_eq!(b.game.corp.credits, 30);
}

#[test]
fn byte_damages_and_tags_from_hq_but_not_from_archives() {
    for active in [true, false] {
        let mut b = rig();
        for _ in 0..3 {
            hand(&mut b, "sure_gamble");
        }
        let site = if active {
            hand(&mut b, "byte");
            "hq"
        } else {
            discard(&mut b, "byte");
            "archives"
        };
        run_to_end(&mut b.game, site, |_| None);
        assert_eq!(b.game.runner.hand.len(), if active { 0 } else { 3 });
        assert_eq!(b.game.runner.tags, u16::from(active));
        assert_eq!(b.game.corp.credits, if active { 26 } else { 30 });
    }
}

#[test]
fn kingmaking_adds_the_drawn_agenda_without_its_on_score_payout() {
    let mut b = corp();
    let target = top(&mut b, "greenmail");
    let king = agenda(&mut b, "kingmaking", "new");
    exact(&mut b, Action::Score(king));
    exact(
        &mut b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(3)),
    );
    select(&mut b, target);
    assert!(has(&b.game.corp.scored, target));
    assert_eq!(b.game.corp.hand.len(), 2);
    assert_eq!(b.game.corp.credits, 30);
    let payout = agenda(&mut b, "greenmail", "new");
    score(&mut b, payout);
    assert_eq!(b.game.corp.credits, 32);
}

#[test]
fn superconducting_hub_can_decline_both_draws() {
    for draw in [true, false] {
        let mut b = corp();
        let hub = agenda(&mut b, "superconducting_hub", "new");
        exact(&mut b, Action::Score(hub));
        boolean(&mut b, draw);
        assert_eq!(b.game.corp.hand.len(), if draw { 2 } else { 0 });
    }
}

#[test]
fn scoring_fujii_empties_two_cards_without_flatlining_the_runner() {
    let mut b = corp();
    hand(&mut b, "unity");
    hand(&mut b, "cleaver");
    let fujii = agenda(&mut b, "fujii_asset_retrieval", "new");
    exact(&mut b, Action::Score(fujii));
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(b.game.runner.discard.len(), 2);
    assert!(b.game.winner.is_none());
}

#[test]
fn sds_drone_deployment_costs_one_installed_program_to_steal() {
    let mut b = rig();
    let leech = put(&mut b, "leech");
    let target = hand(&mut b, "sds_drone_deployment");
    run_to_end(&mut b.game, "hq", |_| None);
    assert!(has(&b.game.runner.discard, leech));
    assert!(has(&b.game.runner.scored, target));
}

#[test]
fn send_a_message_rezzes_the_picked_ice_for_free_and_tao_swaps_it() {
    let mut b = rig();
    identity(&mut b, "tao_salonga_telepresence_magician");
    let a = install(&mut b, "palisade", "rd");
    let c = install(&mut b, "tithe", "archives");
    b.game.corp.credits = 0;
    let target = hand(&mut b, "send_a_message");
    finish(&mut b);
    run_to_end(&mut b.game, "hq", |g| {
        let menu = g.actions();
        [a, c].into_iter().find_map(|p| {
            menu.iter()
                .find(|x| crate::view::action(g, x)["card"] == g.uid(p))
                .cloned()
        })
    });
    assert!(has(&b.game.runner.scored, target));
    assert!(piece(&b, a).rezzed);
    assert_eq!(site(&b, a), "archives");
    assert_eq!(site(&b, c), "rd");
}
