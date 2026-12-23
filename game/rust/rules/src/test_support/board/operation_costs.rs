//! Additional costs and granted operations. Run these with the starter deal
//! used in the rulings, keeping the physical targets across each decision.
use super::{
    Board,
    identity::{amount, boolean, copy, discard, hand, top},
    operation_modes::{fixture, play, playable, select},
    roots::{explicit, has, install, installed, live, piece},
};
use crate::{
    Action, Phase,
    Side::{self, Corp, Runner},
    Uid, id,
};

mod history;
mod install;
mod shared_values;
mod tags;
mod targets;

pub(super) fn scored(b: &mut Board, side: Side, print: &str) -> Uid {
    let mut card = copy(b, print);
    let uid = card.uid;
    card.faceup = true;
    b.game.enter_score_area(card, side, false).unwrap();
    uid
}

fn cost(print: &str) -> i16 {
    id(print).unwrap().card().cost.unwrap_or_default()
}

#[track_caller]
fn denied(b: &mut Board, op: Uid) {
    let bank = (b.game.corp.credits, b.game.corp.clicks);
    assert!(!playable(b, op), "{}", piece(b, op).id.name());
    assert!(
        b.game.play_operation(op).is_err(),
        "{}",
        piece(b, op).id.name()
    );
    assert!(has(&b.game.corp.hand, op));
    assert_eq!((b.game.corp.credits, b.game.corp.clicks), bank);
}

// An operation supplied by another card starts in the response window.
// Stop before ordinary turn progression so zero clicks cannot be mistaken
// for the next turn's refreshed supply.
#[track_caller]
fn granted(b: &mut Board, op: Uid, targets: &[Uid]) {
    let print = piece(b, op).id.name();
    b.game.phase = Phase::Response;
    b.game
        .play_operation(op)
        .unwrap_or_else(|e| panic!("{print}: {e}"));
    b.game.settle().unwrap_or_else(|e| panic!("{print}: {e}"));
    for _ in 0..100 {
        if !matches!(b.game.phase, Phase::Choice | Phase::Runner | Phase::Replace) {
            assert!(b.game.corp.resolving.is_empty(), "{print}");
            return;
        }
        let menu = b.game.actions();
        let pick = targets
            .iter()
            .find_map(|&uid| menu.iter().find(|a| **a == Action::Select(uid)))
            .or_else(|| {
                menu.iter().find(|a| {
                    matches!(a, Action::Answer(false) | Action::Continue | Action::Bid(0))
                })
            })
            .or_else(|| menu.first())
            .unwrap_or_else(|| panic!("{print} needs an answer"));
        explicit(b, pick.clone());
    }
    panic!("{print} did not finish")
}

#[test]
fn granted_doubles_and_triples_still_charge_each_additional_click() {
    let doubles = [
        "celebrity_gift",
        "invasion_of_privacy",
        "shipment_from_sansan",
        "interns",
        "blue_level_clearance",
        "reclamation_order",
        "corporate_shuffle",
        "witness_tampering",
        "mushin_no_shin",
        "reuse",
        "shoot_the_moon",
        "ad_blitz",
        "consulting_visit",
        "enforcing_loyalty",
        "hatchet_job",
        "liquidation",
        "boom",
        "replanting",
        "threat_level_alpha",
        "priority_construction",
        "hunter_seeker",
        "secure_and_protect",
        "mitosis",
        "distributed_tracing",
        "pivot",
        "corporate_hospitality",
        "touch_ups",
        "realloc",
        "retirement_plan",
        "flood_the_market",
    ];
    let triples = [
        "red_planet_couriers",
        "success",
        "ultraviolet_clearance",
        "kakurenbo",
        "mutually_assured_destruction",
    ];
    for (extra, names) in [(1, &doubles[..]), (2, &triples[..])] {
        for &print in names {
            let mut b = fixture();
            b.game.runner.tags = 2;
            b.game.stolen_last_turn = true;
            for _ in 0..3 {
                hand(&mut b, "sure_gamble");
            }
            install(&mut b, "kati_jones", "");
            scored(&mut b, Corp, "hostile_takeover");
            live(&mut b, "ice_wall", "rd");
            live(&mut b, "palisade", "hq");
            hand(&mut b, "ice_wall");
            discard(&mut b, "ice_wall");
            b.game.corp.credits = 20;
            b.game.corp.clicks = extra - 1;
            let op = hand(&mut b, print);
            denied(&mut b, op);
            b.game.corp.clicks += 1;
            assert!(!playable(&b, op), "{print}");
            granted(&mut b, op, &[]);
            assert!(!has(&b.game.corp.hand, op), "{print}");
            assert_eq!(b.game.corp.clicks, 0, "{print}");
        }
    }
}

#[test]
fn terminal_operations_end_the_phase_after_resolution_even_when_hosted_or_removed() {
    for print in [
        "hard_hitting_news",
        "stock_buy_back",
        "preemptive_action",
        "friends_in_high_places",
        "violet_level_clearance",
        "psychokinesis",
        "mca_informant",
        "ipo",
        "complete_image",
        "big_deal",
        "oppo_research",
        "active_policing",
        "bring_them_home",
    ] {
        let mut b = fixture();
        let connection = install(&mut b, "kati_jones", "");
        install(&mut b, "project_atlas", "new");
        scored(&mut b, Runner, "priority_requisition");
        b.game.corp.credits = 30;
        b.game.ran_last_turn = true;
        b.game.successful_last_turn = true;
        b.game.stolen_last_turn = true;
        b.game.interference_last_turn = true;
        let op = hand(&mut b, print);
        granted(&mut b, op, &[]);
        assert!(
            matches!(b.game.phase, Phase::End | Phase::Discard),
            "{print}: {:?}",
            b.game.phase
        );
        assert_eq!(b.game.corp.clicks, 0, "{print}");
        match print {
            "mca_informant" => assert_eq!(piece(&b, op).host, Some(connection)),
            "preemptive_action" => assert!(has(&b.game.corp.removed, op)),
            _ => (),
        }
    }
}

const DIAGNOSTICS: &str = "accelerated_diagnostics";

#[test]
fn diagnostics_keeps_credit_prices_and_restrictions_when_waiving_a_tag_cost() {
    for rich in [false, true] {
        let mut b = fixture();
        b.game.corp.credits = 10;
        b.game.runner.credits = if rich { 6 } else { 5 };
        let jones = install(&mut b, "kati_jones", "");
        let destroy = top(&mut b, "observe_and_destroy");
        let burn = top(&mut b, "scorched_earth");
        let score = top(&mut b, "backroom_machinations");
        play(&mut b, DIAGNOSTICS);
        assert!(!b.game.actions().contains(&Action::Select(burn)));
        assert_eq!(b.game.actions().contains(&Action::Select(destroy)), !rich);
        select(&mut b, score);
        assert!(!b.game.actions().contains(&Action::Select(burn)));
        if !rich {
            select(&mut b, destroy);
            if b.game.actions().contains(&Action::Select(jones)) {
                select(&mut b, jones);
            }
        }
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(installed(&b, jones), rich);
        assert_eq!(has(&b.game.runner.discard, jones), !rich);
        assert!(has(&b.game.corp.discard, burn));
        assert!(has(&b.game.corp.scored, score));
        assert_eq!(
            b.game.corp.credits,
            10 - cost(DIAGNOSTICS)
                - cost("backroom_machinations")
                - if rich { 0 } else { cost("observe_and_destroy") }
        );
    }
}

#[test]
fn diagnostics_allows_x_above_the_available_tags_without_spending_any() {
    let mut b = fixture();
    b.game.corp.credits = 10;
    b.game.runner.tags = 1;
    let target = scored(&mut b, Runner, "offworld_office");
    top(&mut b, "ice_wall");
    top(&mut b, "ice_wall");
    let ip = top(&mut b, "ip_enforcement");
    play(&mut b, DIAGNOSTICS);
    select(&mut b, ip);
    amount(&mut b, 2);
    install_from_offer(&mut b, target);
    assert_eq!(b.game.corp.credits, 10 - cost(DIAGNOSTICS) - 2);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(piece(&b, target).advancement, 1);
}

fn install_from_offer(b: &mut Board, target: Uid) {
    if b.game.actions().contains(&Action::Select(target)) {
        select(b, target);
    }
    if !installed(b, target) {
        b.choose(|a| a["server"] == "new");
    }
    assert!(installed(b, target));
}

#[test]
fn diagnostics_supplies_no_forfeited_value_to_sacrifice_or_success() {
    let mut b = fixture();
    b.game.corp.credits = 20;
    b.game.bad_pub = 3;
    let goal = scored(&mut b, Corp, "hostile_takeover");
    let wall = install(&mut b, "ice_wall", "hq");
    top(&mut b, "ice_wall");
    let success = top(&mut b, "success");
    let sacrifice = top(&mut b, "sacrifice");
    play(&mut b, DIAGNOSTICS);
    select(&mut b, success);
    if b.game.actions().contains(&Action::Select(wall)) {
        select(&mut b, wall);
    }
    select(&mut b, sacrifice);
    assert_eq!(
        b.game.corp.credits,
        20 - cost(DIAGNOSTICS) - cost("success") - cost("sacrifice")
    );
    assert_eq!(b.game.bad_pub, 3);
    assert!(has(&b.game.corp.scored, goal));
    assert_eq!(piece(&b, wall).advancement, 0);
}

#[test]
fn diagnostics_repeats_the_only_score_ability_without_forfeiting_it() {
    let mut b = fixture();
    let takeover = scored(&mut b, Corp, "hostile_takeover");
    top(&mut b, "ice_wall");
    top(&mut b, "ice_wall");
    let op = top(&mut b, "24_7_news_cycle");
    let initial = b.game.corp.credits;
    play(&mut b, DIAGNOSTICS);
    select(&mut b, op);
    if b.game.actions().contains(&Action::Select(takeover)) {
        select(&mut b, takeover);
    }
    assert!(has(&b.game.corp.scored, takeover));
    assert_eq!(
        b.game.corp.credits,
        initial + 7 - cost("24_7_news_cycle") - cost(DIAGNOSTICS)
    );
    assert_eq!(b.game.bad_pub, 1);
}

#[test]
fn ad_blitz_filters_unaffordable_rez_costs_after_the_variable_price() {
    let mut b = fixture();
    let expensive = discard(&mut b, "adonis_campaign");
    let cheap = hand(&mut b, "pad_campaign");
    b.game.corp.credits = 2 + cost("pad_campaign");
    play(&mut b, "ad_blitz");
    amount(&mut b, 2);
    assert!(!b.game.actions().contains(&Action::Select(expensive)));
    install_from_offer(&mut b, cheap);
    assert_eq!(b.game.corp.credits, 0);
    assert!(has(&b.game.corp.discard, expensive));
    assert!(piece(&b, cheap).rezzed);
}
