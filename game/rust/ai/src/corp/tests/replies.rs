use super::office::{Office, pool};
use crate::Seat;

fn reply(t: &Office, top: &[&str], shown: &[&str]) -> f64 {
    let mut v = t.observe();
    let mut memory = t.memory.observed(&v);
    memory.knowledge.remember_public(top, shown);
    v.runner.visible_hand = shown
        .iter()
        .enumerate()
        .map(|(i, name)| super::card(name, &format!("held-{i}")))
        .collect();
    Seat::new(&v, &memory, t.context()).runner_reply()
}

#[test]
fn both_paid_centrals_share_income_and_guarding_one_leaves_the_other() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.add("napd_contract");
    t.top("napd_contract");
    t.own = pool(&[("napd_contract", 2), ("hedge_fund", 8)]);
    t.game.runner.points = t.game.goal - 4;
    let risk = |t: &Office| reply(t, &["napd_contract"], &[]);

    // Two runs leave two clicks to fund the two four-credit steals.
    t.game.runner.credits = 5;
    let single = risk(&t);
    t.game.runner.credits = 6;
    let both = risk(&t);
    assert!(single > 0. && both > single);

    let wall = trace7_rules::id("ice_wall").unwrap();
    t.live("ice_wall", "hq");
    t.own.insert(wall, 1);
    assert_eq!(risk(&t), single);
    t.live("ice_wall", "rd");
    t.own.insert(wall, 2);
    assert_eq!(risk(&t), 0.);
}

#[test]
fn a_possible_multiaccess_event_threatens_a_deep_prize_less_than_a_shown_copy() {
    let event = "the_makers_eye";
    let mut t = Office::listed(&[(event, 1), ("sure_gamble", 8)]);
    t.top("offworld_office");
    t.top("hedge_fund");
    t.top("hedge_fund");
    t.own = pool(&[("offworld_office", 1), ("hedge_fund", 10)]);
    t.add(event);
    t.game.runner.points = t.game.goal - 2;
    t.game.runner.credits = 2;
    let top = ["hedge_fund", "hedge_fund", "offworld_office"];
    let hidden = reply(&t, &top, &[]);
    let shown = reply(&t, &top, &[event]);
    assert!(0. < hidden && hidden < shown);

    // Moving the event out of a hidden grip cannot change the Corp's
    // estimate. Revealing the blank rules out the immediate event.
    let runner = &mut t.game.runner;
    std::mem::swap(&mut runner.hand[0], &mut runner.deck[0]);
    assert_eq!(reply(&t, &top, &[]), hidden);
    assert_eq!(reply(&t, &top, &["sure_gamble"]), 0.);
}

#[test]
fn a_rez_on_access_and_a_theft_share_their_respective_budgets() {
    let mut t = Office::standard();
    t.add("napd_contract");
    let tax = t.put("red_herrings", "hq");
    t.game.runner.credits = 5;
    t.game.corp.credits = 0;
    let open = reply(&t, &[], &[]);
    assert!(open > 0.);
    // A five-credit fee and a four-credit agenda need six cash
    // before three wages and a single run.
    t.game.corp.credits = 1;
    assert_eq!(reply(&t, &[], &[]), 0.);
    // Spending the one available credit to rez ice would let
    // the Runner break it and steal. Saving that credit for the
    // root denies the steal on the very same approach.
    t.put("ice_wall", "hq");
    t.rig("cleaver");
    assert_eq!(reply(&t, &[], &[]), 0.);
    t.game.runner.credits += 1;
    let taxed = reply(&t, &[], &[]);
    assert!(taxed > 0. && taxed < open);
    t.game.corp.credits = 0;
    let p = t.game.piece_mut(tax).unwrap();
    p.rezzed = true;
    p.faceup = true;
    assert_eq!(reply(&t, &[], &[]), taxed);
}

#[test]
fn a_removal_is_only_profitable_while_the_asset_has_income_left() {
    let mut t = Office::standard();
    let asset = t.live("adonis_campaign", "new");
    t.game.piece_mut(asset).unwrap().credits = 12;
    t.game.runner.credits = 4;
    assert!(reply(&t, &[], &[]) > 0.);
    t.game.piece_mut(asset).unwrap().credits = 3;
    assert_eq!(reply(&t, &[], &[]), 0.);
}

#[test]
fn a_single_rd_access_can_open_a_deeper_steal_but_a_miss_stays_on_top() {
    let mut t = Office::standard();
    t.game.runner.points = t.game.goal - 4;
    t.top("project_atlas");
    t.top("project_atlas");
    t.own = pool(&[("project_atlas", 2), ("hedge_fund", 8)]);
    let two = reply(&t, &["project_atlas", "project_atlas"], &[]);
    let one = reply(&t, &["project_atlas", "hedge_fund"], &[]);
    let blocked = reply(&t, &["hedge_fund", "project_atlas"], &[]);
    assert!(two > one && one > blocked);
    assert_eq!(blocked, 0.);
}

#[test]
fn an_empty_hq_can_charge_the_only_way_to_reach_an_rd_prize() {
    let mut t = Office::standard();
    t.top("project_atlas");
    t.own = pool(&[("project_atlas", 1), ("hedge_fund", 8)]);
    let threat = |t: &Office| reply(t, &["hedge_fund", "project_atlas"], &[]);
    assert_eq!(threat(&t), 0.);
    let loader = t.rig("wake_implant_v2a_jrj");
    assert!(threat(&t) > 0.);
    t.live("ice_wall", "hq");
    t.own.insert(trace7_rules::id("ice_wall").unwrap(), 1);
    assert_eq!(threat(&t), 0.);
    // Once loaded, hitting HQ again is optional.
    t.game.piece_mut(loader).unwrap().power = 1;
    assert!(threat(&t) > 0.);
}

#[test]
fn preserve_the_funded_root_when_an_ice_purchase_would_concede_theft() {
    let mut t = Office::listed(&[("cleaver", 1), ("sure_gamble", 8)]);
    t.game.corp.credits = 1;
    t.game.runner.credits = 8;
    t.game.runner.points = t.game.goal - 2;
    t.add("napd_contract");
    let tax = t.put("red_herrings", "hq");
    let ice = t.put("ice_wall", "hq");
    t.rig("cleaver");
    super::rez_review::attack(&mut t, "hq");
    // A later access can trash the rezzed upgrade. Check the purchase
    // at its actual window, then play through the rest of the breach.
    t.ai_both_until(40, |o| o.piece(tax).rezzed || o.game.run.is_none());
    assert!(!t.piece(ice).rezzed);
    assert!(
        t.piece(tax).rezzed,
        "corp {} runner {} run {:?}",
        t.game.corp.credits,
        t.game.runner.credits,
        t.game.run.is_some()
    );
    t.ai_both_until(40, |o| o.game.run.is_none());
    assert!(t.game.runner.scored.is_empty());
}

#[test]
fn recurring_rez_credits_do_not_refill_when_the_runner_switches_servers() {
    let mut t = Office::standard();
    t.add("project_atlas");
    t.top("project_atlas");
    t.put("wall_of_static", "hq");
    t.put("wall_of_static", "rd");
    let bank = t.live("mumba_temple", "new");
    t.game.piece_mut(bank).unwrap().credits = 2;
    t.own = pool(&[
        ("project_atlas", 2),
        ("wall_of_static", 2),
        ("mumba_temple", 1),
        ("hedge_fund", 8),
    ]);
    t.game.corp.credits = 3;
    assert!(reply(&t, &["project_atlas"], &[]) > 0.);
    t.game.corp.credits = 4;
    assert_eq!(reply(&t, &["project_atlas"], &[]), 0.);
}
