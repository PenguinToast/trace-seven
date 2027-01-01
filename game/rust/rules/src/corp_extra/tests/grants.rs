//! The parent already paid to make this instruction available. The selected
//! play owes only the costs this particular grant leaves in force.
use super::*;
use crate::Side::Runner;
use trace7_cards::{
    Orders as Order,
    selection::{RunnerPile, Selection},
};

fn assert_price(g: &Game, pick: &Action, credits: i16, clicks: u8) {
    let options = g.actions();
    let index = options.iter().position(|a| a == pick).unwrap();
    let seat = g.observe(g.side, &options).unwrap();
    let offer = &seat.offers[index];
    assert_eq!(
        (offer.credit_cost, offer.click_cost),
        (credits.into(), clicks.into())
    );
    assert_eq!(g.selected_price(pick), (Some(credits), Some(clicks)));
    assert!(g.observe(g.side.other(), &options).is_err());
    let peer = crate::view::view(g, g.side.other(), &[]);
    assert!(peer["actions"].as_array().unwrap().is_empty());
}

fn archived(rule: Selection, taxed: bool, credits: i16) -> (Game, Uid) {
    let mut g = corp();
    if taxed {
        let mut current = g.corp.hand.pop().unwrap();
        current.id = id("rolling_brownout").unwrap();
        g.play_card(current).unwrap();
        g.settle().unwrap();
    }
    let source = install(
        &mut g,
        if rule == Selection::PaidTransaction {
            "plutus"
        } else {
            "bryan_stinson"
        },
    );
    g.corp.credits = credits;
    g.runner.credits = 5;
    let uid = g.corp.hand[0].uid;
    g.corp.discard.extend(g.corp.hand.drain(..2));
    g.ask(Corp, Corp, source, Effect::Corp(SelectCards(rule)))
        .unwrap();
    (g, uid)
}

#[test]
fn paid_archives_play_binds_the_tax_but_declining_and_waiving_ignore_it() {
    use Selection::{ArchiveOperation, PaidTransaction};
    let (short, uid) = archived(PaidTransaction, true, 5);
    assert!(!short.actions().contains(&Action::Select(uid)));
    let signature =
        |game: &Game, action: Action| serde_json::to_vec(&game.offer_terms(&action)).unwrap();
    for (rule, balance) in [(PaidTransaction, 6), (ArchiveOperation, 0)] {
        let (normal, uid) = archived(rule, false, balance);
        let (taxed, _) = archived(rule, true, balance);
        let pick = Action::Select(uid);
        let paid = rule == PaidTransaction;
        assert_eq!(
            signature(&normal, pick.clone()) != signature(&taxed, pick.clone()),
            paid
        );
        for (g, fee) in [(normal, if paid { 5 } else { 0 }), (taxed, balance)] {
            assert_price(&g, &pick, fee, 0);
            let clicks = g.corp.clicks;
            if paid {
                let mut declined = restore(&g);
                declined.apply(Action::Answer(false)).unwrap();
                assert_eq!(declined.corp.credits, balance);
                assert_eq!(declined.corp.clicks, clicks);
                assert!(declined.corp.discard.iter().any(|p| p.uid == uid));
            }
            let mut resumed = restore(&g);
            resumed.apply(pick.clone()).unwrap();
            assert_eq!(resumed.corp.credits, balance - fee + 9);
            assert_eq!(resumed.corp.clicks, clicks);
            assert!(resumed.corp.removed.iter().any(|p| p.uid == uid));
        }
    }
}

#[test]
fn a_double_charges_one_more_click_for_either_sides_ordinary_grant() {
    let mut g = corp();
    let source = g.corp.identity.uid;
    g.corp.hand[0].id = id("blue_level_clearance").unwrap();
    g.ask(
        Corp,
        Corp,
        source,
        Effect::Corp(Orders(Order::PlayNonterminal)),
    )
    .unwrap();
    let pick = Action::Select(g.corp.hand[0].uid);
    assert_price(&g, &pick, 2, 1);
    let mut after = restore(&g);
    after.apply(pick).unwrap();
    assert_eq!(
        (after.corp.credits, after.corp.clicks),
        (g.corp.credits + 3, 2)
    );

    for free in [false, true] {
        let mut g = table();
        let mut card = g.runner.hand.pop().unwrap();
        card.id = id("lucky_find").unwrap();
        let pick = Action::Select(card.uid);
        g.runner.discard.push(card);
        g.ask(
            Runner,
            Runner,
            g.runner.identity.uid,
            Effect::RunnerPile(RunnerPile::ReplayEvent { free }),
        )
        .unwrap();
        let (fee, clicks) = if free { (0, 0) } else { (3, 1) };
        assert_price(&g, &pick, fee, clicks);
        let mut after = restore(&g);
        after.apply(pick).unwrap();
        assert_eq!(after.runner.credits, g.runner.credits - fee + 9);
        assert_eq!(after.runner.clicks, 4 - clicks);
    }
}

#[test]
fn ignoring_additional_costs_keeps_the_play_price_and_skips_the_double_click() {
    let mut g = corp();
    g.corp.clicks = 0;
    g.corp.credits = 2;
    let mut grant = g.corp.hand.pop().unwrap();
    grant.id = id("accelerated_diagnostics").unwrap();
    g.corp.deck[0].id = id("blue_level_clearance").unwrap();
    let pick = Action::Select(g.corp.deck[0].uid);
    g.play_card(grant).unwrap();
    g.settle().unwrap();
    assert_price(&g, &pick, 2, 0);
    let mut after = restore(&g);
    after.apply(pick).unwrap();
    assert_eq!((after.corp.credits, after.corp.clicks), (5, 0));
    assert_eq!(after.corp.hand.len(), g.corp.hand.len() + 2);
}

#[test]
fn a_granted_events_optional_sacrifice_leaves_the_price_open_until_the_response() {
    use crate::runner::Choice;
    let mut g = table();
    g.runner.hand[0].id = id("lucky_find").unwrap();
    let event = Action::Select(g.runner.hand[0].uid);
    let other = g.runner.hand[1].uid;
    g.ask(
        Runner,
        Runner,
        g.runner.identity.uid,
        Effect::RunnerPile(RunnerPile::ExtraEvent),
    )
    .unwrap();
    assert_price(&g, &event, 3, 1);
    let before = g.runner.credits;
    install(&mut g, "patchwork");
    assert_eq!(g.selected_price(&event), (None, Some(1)));
    g.apply(event).unwrap();
    assert_eq!((g.runner.credits, g.runner.clicks), (before, 3));
    for (answer, price) in [(Choice::Pass, 3), (Choice::Pick(other), 1)] {
        let mut after = restore(&g);
        after.apply(Action::Runner(answer)).unwrap();
        assert_eq!(
            (after.runner.credits, after.runner.clicks),
            (before - price + 9, 3)
        );
        assert_eq!(
            after.runner.discard.iter().any(|p| p.uid == other),
            price == 1
        );
    }
}
