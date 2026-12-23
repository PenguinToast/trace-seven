//! Payouts, costs and final resolution from outcomesCorpAssets.test.ts.
use super::*;
use crate::{Cause, CounterKind, Event, Occurrence};

#[test]
fn bass_supplies_the_extra_click_and_calvin_can_draw_only_once() {
    let mut b = table();
    let bass = live(&mut b, "bass_ch1r180g4", "new");
    let calvin = live(&mut b, "calvin_b4l3y", "new");
    act(&mut b, Corp);
    b.game.corp.clicks = 1;
    let top = [b.game.corp.deck[0].uid, b.game.corp.deck[1].uid];
    activate(&mut b, bass);
    assert!(has(&b.game.corp.discard, bass));
    assert_eq!(b.game.corp.clicks, 2);
    activate(&mut b, calvin);
    assert_eq!(b.game.corp.clicks, 1);
    assert!(top.into_iter().all(|uid| has(&b.game.corp.hand, uid)));
    assert!(abilities(&b, calvin).is_empty());
}

#[test]
fn regolith_survives_four_withdrawals_then_pays_the_last_three_and_is_trashed() {
    let mut b = table();
    let root = live(&mut b, "regolith_mining_license", "new");
    assert_eq!(piece(&b, root).credits, 15);
    act(&mut b, Corp);
    b.game.corp.clicks = 5;
    for n in (1..=4).rev() {
        activate(&mut b, root);
        assert_eq!(piece(&b, root).credits, 3 * n);
        assert!(installed(&b, root) && piece(&b, root).rezzed);
    }
    activate(&mut b, root);
    assert_eq!((b.game.corp.credits, b.game.corp.clicks), (20, 0));
    assert!(has(&b.game.corp.discard, root));
}

#[test]
fn roughneck_takes_all_three_clicks_to_earn_six_and_remove_only_one_publicity() {
    let mut b = table();
    let root = live(&mut b, "roughneck_repair_squad", "new");
    b.game.bad_pub = 2;
    act(&mut b, Corp);
    activate(&mut b, root);
    answer(&mut b, root, true);
    assert_eq!(
        (b.game.corp.clicks, b.game.corp.credits, b.game.bad_pub),
        (0, 11, 1)
    );
}

fn next_start(b: &mut Board) {
    b.game.serial += 2;
    turn_start(b, Corp);
}

#[test]
fn anthill_includes_its_final_draw_and_otto_grants_two_clicks_only_on_depletion() {
    for (print, turns, payout) in [
        ("anthill_excavation_contract", 2, 4),
        ("otto_campaign", 3, 2),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let otto = print == "otto_campaign";
        for n in 1..=turns {
            next_start(&mut b);
            let c = &b.game.corp;
            assert_eq!(c.credits, 5 + n * payout);
            assert_eq!(c.hand.len(), if otto { 5 } else { 5 + n as usize });
            assert_eq!(c.clicks, if otto && n == turns { 5 } else { 3 });
            assert_eq!(installed(&b, root), n < turns);
            assert_eq!(has(&c.discard, root), n == turns);
        }
    }
}

#[test]
fn three_income_assets_pay_only_at_corp_start_and_the_plaza_tags_at_threat_two() {
    for points in [1, 2] {
        let mut b = table();
        let plaza = live(&mut b, "public_access_plaza", "new");
        live(&mut b, "refuge_campaign", "new");
        let vig = live(&mut b, "ubiquitous_vig", "new");
        edit(&mut b, vig).advancement = 4;
        turn_start(&mut b, Corp);
        for source in [plaza, vig] {
            if b.game.trigger_order().contains(&source) {
                identity::choose(&mut b, source);
            }
        }
        assert_eq!(b.game.corp.credits, 12);
        b.game.runner.points = points;
        turn_start(&mut b, Runner);
        assert_eq!(b.game.corp.credits, 12);
        b.game.trash_installed(Some(Runner), plaza).unwrap();
        b.game.settle().unwrap();
        assert_eq!(b.game.runner.tags, u16::from(points == 2));
    }
}

fn revealed_by(b: &Board, uid: Uid, source: Uid) -> bool {
    let print = piece(b, uid).id;
    b.game.activity().events.iter().any(|e| {
        matches!(&e.fact,Occurrence::Reveal{ids,..} if ids.contains(&print))
            && matches!(e.origin.cause,Cause::Card(c) if c.uid==source)
    })
}

#[test]
fn hyoubu_earns_for_the_portal_reveal_before_csr_draws_the_same_copy() {
    let mut b = table();
    identity::identity(&mut b, "hyoubu_institute_absolute_clarity");
    let portal = live(&mut b, "public_health_portal", "new");
    let top = b.game.corp.deck[0].uid;
    let csr = live(&mut b, "csr_campaign", "new");
    turn_start(&mut b, Corp);
    identity::choose(&mut b, portal);
    assert!(revealed_by(&b, top, portal));
    answer(&mut b, csr, true);
    assert_eq!(b.game.corp.credits, 8);
    assert!(has(&b.game.corp.hand, top));
}

#[test]
fn federal_fundraising_reorders_regardless_of_protection_but_only_draws_if_unprotected() {
    for secure in [false, true] {
        let mut b = table();
        let root = live(&mut b, "federal_fundraising", "new");
        let server = site(&b, root);
        if secure {
            install(&mut b, "tithe", &server);
        }
        for (card, print) in b
            .game
            .corp
            .deck
            .iter_mut()
            .zip(["tithe", "hedge_fund", "spin_doctor"])
        {
            card.id = crate::id(print).unwrap();
        }
        let [first, second, third, fourth] = std::array::from_fn(|i| b.game.corp.deck[i].uid);
        turn_start(&mut b, Corp);
        answer(&mut b, root, true);
        // Offer known prints in display order while the picks still refer to the exact R&D copies.
        assert_eq!(b.game.actions(), [second, third, first].map(Action::Select));
        select(&mut b, root, third);
        select(&mut b, root, first);
        if !secure {
            answer(&mut b, root, true);
        }
        assert_eq!(has(&b.game.corp.hand, third), !secure);
        let expected = [third, first, second, fourth];
        let offset = usize::from(!secure);
        let after: Vec<_> = b
            .game
            .corp
            .deck
            .iter()
            .take(4 - offset)
            .map(|p| p.uid)
            .collect();
        assert_eq!(after, &expected[offset..]);
    }
}

#[test]
fn gaslight_reveals_the_requested_operation_after_trashing_itself() {
    let mut b = table();
    let root = live(&mut b, "gaslight", "new");
    let op = top(&mut b, "vulture_fund");
    turn_start(&mut b, Corp);
    answer(&mut b, root, true);
    assert!(has(&b.game.corp.discard, root));
    select(&mut b, root, op);
    assert!(has(&b.game.corp.hand, op));
    assert!(revealed_by(&b, op, root));
}

#[test]
fn a_declined_payout_preserves_the_advanced_asset_for_next_turn() {
    for print in ["idiosyncresis", "clearinghouse"] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        edit(&mut b, root).advancement = 3;
        turn_start(&mut b, Corp);
        decline(&mut b, root);
        assert!(installed(&b, root));
        next_start(&mut b);
        answer(&mut b, root, true);
        assert!(has(&b.game.corp.discard, root));
        if print == "idiosyncresis" {
            assert_eq!((b.game.corp.credits, b.game.runner.credits), (14, 0));
        } else {
            assert_eq!((b.game.runner.hand.len(), b.game.runner.core), (2, 0));
        }
    }
}

#[test]
fn cerebral_overwriter_is_inert_in_hq_but_works_unrezzed_on_the_table() {
    let mut b = table();
    let c = &mut b.game.corp;
    c.deck.append(&mut c.hand);
    let copy = hand(&mut b, "cerebral_overwriter");
    let trap = install(&mut b, "cerebral_overwriter", "new");
    edit(&mut b, trap).advancement = 2;
    act(&mut b, Runner);
    b.run("hq");
    finish(&mut b);
    assert!(has(&b.game.corp.hand, copy));
    assert_eq!(b.game.corp.credits, 5);
    b.run(&site(&b, trap));
    answer(&mut b, trap, true);
    finish(&mut b);
    let r = &b.game.runner;
    assert_eq!(
        (r.core, crate::runner::hand_size(&b.game), r.hand.len()),
        (2, 3, 3)
    );
    assert_eq!(b.game.corp.credits, 2);
    assert!(!piece(&b, trap).rezzed);
}

fn discard_phase(b: &mut Board) {
    b.game.trigger_rezzed_roots(Event::TurnEnded).unwrap();
    b.game.settle().unwrap();
    b.present();
}

#[test]
fn nihilo_removes_and_replaces_one_tag_and_publicity_for_exactly_three_turns() {
    let mut b = table();
    let root = live(&mut b, "nihilo_agent", "new");
    b.game.runner.tags = 1;
    b.game.bad_pub = 2;
    for remaining in (1..=3).rev() {
        assert_eq!(piece(&b, root).power, remaining);
        next_start(&mut b);
        assert_eq!((b.game.runner.tags, b.game.bad_pub), (0, 1));
        discard_phase(&mut b);
        assert_eq!((b.game.runner.tags, b.game.bad_pub), (1, 2));
    }
    assert!(has(&b.game.corp.discard, root));
}

#[test]
fn the_sixth_borehole_activation_and_no_earlier_one_owns_the_victory() {
    let mut b = table();
    let root = live(&mut b, "superdeep_borehole", "new");
    let mut activations = Vec::new();
    for turn in 1..=6 {
        assert!(b.game.winner.is_none());
        next_start(&mut b);
        assert_eq!(b.game.bad_pub, turn);
        assert_eq!(piece(&b, root).publicity, 6 - i16::from(turn));
        let counter = b
            .game
            .activity()
            .events
            .iter()
            .find(|e| {
                matches!(
                    e.fact,
                    Occurrence::Counter { kind: CounterKind::BadPublicity, delta: -1, card, .. }
                        if card.uid == root
                )
            })
            .unwrap();
        assert!(matches!(counter.origin.cause,Cause::Card(c) if c.uid==root));
        assert!(!activations.contains(&counter.origin.invocation));
        activations.push(counter.origin.invocation);
        if turn == 6 {
            assert_eq!(b.game.winner, Some(Corp));
            assert_eq!(b.game.reason.as_deref(), Some("superdeep_borehole"));
            assert_eq!(
                b.game
                    .piece(root)
                    .unwrap()
                    .counter(crate::CounterKind::BadPublicity),
                Some(0)
            );
            assert_eq!(
                b.game.outcome.as_ref().unwrap().origin,
                Some(counter.origin)
            );
            assert_eq!(b.game.outcome.as_ref().unwrap().receipt, Some(counter.id));
        }
        b = b.reopen();
    }
    assert_eq!(activations.len(), 6);
}

#[test]
fn phat_earns_three_power_at_discard_and_spends_two_only_on_the_first_score() {
    let mut b = table();
    let root = live(&mut b, "phat_gioan_baotixita", "new");
    act(&mut b, Corp);
    for _ in 0..3 {
        discard_phase(&mut b);
        b.game.serial += 2;
    }
    assert_eq!(piece(&b, root).power, 3);
    for i in 0..2 {
        let agenda = identity::agenda(&mut b, "greenmail", "new");
        score(&mut b, agenda);
        if i == 0 {
            amount(&mut b, root, 2);
        }
        finish(&mut b);
        assert_eq!((b.game.runner.hand.len(), piece(&b, root).power), (2, 1));
    }
}

#[test]
fn the_powers_that_be_installs_archived_outer_ice_despite_an_empty_credit_pool() {
    let mut b = table();
    let inner = install(&mut b, "tithe", "hq");
    let root = live(&mut b, "the_powers_that_be", "new");
    let outer = archived(&mut b, "palisade");
    let agenda = identity::agenda(&mut b, "post_truth_dividend", "new");
    b.game.corp.credits = 0;
    score(&mut b, agenda);
    decline(&mut b, agenda);
    question(&mut b, root);
    let handle = b.game.uid(outer);
    b.choose(|a| a["card"] == handle && a["pickPurpose"] == "install" && a["installCost"] == 0);
    b.choose(|a| a["server"] == "hq" || a["mode"] == "hq");
    if b.game.phase == Phase::Replace {
        choose_action(&mut b, Action::Answer(false));
    }
    finish(&mut b);
    let rows: Vec<_> = b
        .game
        .server("hq")
        .unwrap()
        .ice
        .iter()
        .map(|p| p.uid)
        .collect();
    assert_eq!(rows, [inner, outer]);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn each_success_pays_the_runner_but_only_the_first_attempt_pays_the_subscription() {
    let mut b = with_corp_card("daily_quest");
    live(&mut b, "tiered_subscription", "new");
    act(&mut b, Corp);
    let root = live(&mut b, "daily_quest", "new");
    next_start(&mut b);
    assert_eq!(b.game.corp.credits, 8);
    act(&mut b, Runner);
    let server = site(&b, root);
    for i in 1..=2 {
        b.run(&server);
        finish(&mut b);
        assert_eq!((b.game.runner.credits, b.game.corp.credits), (5 + 2 * i, 9));
    }
    b.game.begin_turn(Corp).unwrap();
    b.present();
    finish(&mut b);
    assert_eq!(b.game.corp.credits, 9);
}
