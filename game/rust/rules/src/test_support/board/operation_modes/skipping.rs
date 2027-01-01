//! Optional operations. Unchosen cards and resources must survive the
//! choice as well as the restoration between each step.
use super::super::identity::amount;
use super::*;

#[test]
fn skipping_an_eligible_install_keeps_mandatory_income_draws_and_click_loss() {
    for (print, income, drawn) in [
        ("lateral_growth", 4, 0),
        ("ultraviolet_clearance", 10, 4),
        ("top_down_solutions", 0, 2),
        ("mitosis", 0, 0),
        ("shipment_from_mirrormorph", 0, 0),
        ("friends_in_high_places", 0, 0),
        ("greasing_the_palm", 5, 0),
        ("peer_review", 7, 0),
        ("psychokinesis", 0, 0),
        ("digital_rights_management", 0, 1),
        ("pivot", 0, 1),
        ("fast_break", 1, 0),
        ("active_policing", 0, 0),
    ] {
        let mut b = prepared();
        let from_hq = hand(&mut b, "pad_campaign");
        let archived = discard(&mut b, "hostile_takeover");
        let first = top(&mut b, "hostile_takeover");
        let before = b.game.corp.hand.len();
        play(&mut b, print);
        if matches!(print, "pivot" | "digital_rights_management") {
            select(&mut b, first);
        }
        assert!(skip(&mut b), "{print} never offered an optional install");
        assert_eq!(b.game.installed().count(), 0, "{print}");
        assert!(has(&b.game.corp.hand, from_hq));
        assert!(has(&b.game.corp.discard, archived));
        assert_eq!(has(&b.game.corp.hand, first), drawn > 0, "{print}");
        assert_eq!(has(&b.game.corp.deck, first), drawn == 0, "{print}");
        assert_eq!(b.game.corp.hand.len(), before + drawn, "{print}");
        assert_eq!(b.game.corp.credits, 20 - price(print) + income, "{print}");
        assert_eq!(b.game.runner.tags, 2);
        if print == "active_policing" {
            assert_eq!(b.game.next_clicks, -1);
        }
    }
}

#[test]
fn declining_all_targets_preserves_existing_cards_and_applies_mandatory_changes() {
    for (print, corp, runner, draws) in [
        ("celebrity_gift", 0, 0, 0),
        ("reuse", 0, 0, 0),
        ("special_report", 0, 0, 0),
        ("attitude_adjustment", 0, 0, 2),
        ("distract_the_masses", 0, 2, 0),
        ("simulation_reset", 0, 0, 0),
        ("liquidation", 0, 0, 0),
        ("mutually_assured_destruction", 0, 0, 0),
        ("extract", 6, 0, 0),
        ("freelancer", 0, 0, 0),
        ("biased_reporting", 2, 0, 0),
        ("subcontract", 0, 0, 0),
        ("sudden_commandment", 0, 0, 2),
        ("divert_power", 0, 0, 0),
        ("kakurenbo", 0, 0, 0),
        ("business_as_usual", 0, 0, 0),
        ("shipment_from_kaguya", 0, 0, 0),
    ] {
        let mut b = prepared();
        let wall = live(&mut b, "ice_wall", "rd");
        b.game.piece_mut(wall).unwrap().virus = 2;
        let ice = install(&mut b, "ice_wall", "hq");
        let connection = install(&mut b, "kati_jones", "");
        let archive = discard(&mut b, "hostile_takeover");
        hand(&mut b, "hedge_fund");
        let expected: Vec<_> = b
            .game
            .corp
            .hand
            .iter()
            .chain(&b.game.corp.deck[..draws])
            .map(|p| p.uid)
            .collect();
        let before = b.game.runner.credits;
        let op = play(&mut b, print);
        assert!(
            skip(&mut b),
            "{print} lacked an eligible target and decline"
        );
        assert_eq!(b.game.corp.credits, 20 - price(print) + corp, "{print}");
        assert_eq!(b.game.runner.credits, before + runner, "{print}");
        assert_eq!(b.game.runner.tags, 2);
        assert!(installed(&b, connection));
        assert!(piece(&b, wall).rezzed && !piece(&b, ice).rezzed);
        assert_eq!([wall, ice].map(|uid| piece(&b, uid).advancement), [0, 0]);
        assert_eq!(piece(&b, wall).virus, 2);
        assert!(has(&b.game.corp.discard, archive));
        assert_eq!(piece(&b, archive).faceup, print != "kakurenbo", "{print}");
        assert_eq!(b.game.corp.hand.len(), expected.len());
        assert!(expected.iter().all(|&uid| has(&b.game.corp.hand, uid)));
        if matches!(
            print,
            "kakurenbo" | "simulation_reset" | "distract_the_masses"
        ) {
            assert!(has(&b.game.corp.removed, op));
        }
    }
}

#[test]
fn declining_diagnostics_then_genotyping_trashes_exactly_the_first_five_cards() {
    let mut b = prepared();
    let hedge = top(&mut b, "hedge_fund");
    let cards: Vec<_> = b.game.corp.deck[..6].iter().map(|p| p.uid).collect();
    play(&mut b, "accelerated_diagnostics");
    skip(&mut b);
    assert!(has(&b.game.corp.discard, hedge));
    assert_eq!(b.game.corp.credits, 20 - price("accelerated_diagnostics"));
    let op = play(&mut b, "genotyping");
    skip(&mut b);
    assert!(has(&b.game.corp.removed, op));
    assert!(cards[..5].iter().all(|&uid| has(&b.game.corp.discard, uid)));
    assert!(has(&b.game.corp.deck, cards[5]));
}

#[test]
fn big_deal_can_leave_the_fully_advanced_agenda_unscored() {
    let mut b = prepared();
    let atlas = install(&mut b, "project_atlas", "new");
    let op = play(&mut b, "big_deal");
    skip(&mut b);
    assert!(has(&b.game.corp.removed, op));
    assert!(installed(&b, atlas));
    assert_eq!(piece(&b, atlas).advancement, 4);
    assert_eq!(b.game.corp.points, 0);
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn optional_tag_removal_and_firing_a_damaging_subroutine_can_both_be_declined() {
    let mut b = prepared();
    let ice = hand(&mut b, "neural_katana");
    let grip = b.game.runner.hand.len();
    play(&mut b, "greasing_the_palm");
    select(&mut b, ice);
    skip(&mut b);
    assert!(installed(&b, ice));
    assert_eq!(b.game.runner.tags, 2);
    assert_eq!(piece(&b, ice).advancement, 0);
    let before = b.game.corp.credits;
    play(&mut b, "unleash");
    skip(&mut b);
    assert_eq!(b.game.corp.credits, before - price("unleash"));
    assert_eq!(b.game.runner.tags, 1);
    assert!(piece(&b, ice).rezzed);
    assert_eq!(b.game.runner.hand.len(), grip);
}

#[test]
fn declining_threat_three_payments_keeps_only_the_base_penalty() {
    for print in ["oppo_research", "bring_them_home"] {
        let mut b = prepared();
        let grip = b.game.runner.hand.clone();
        play(&mut b, print);
        skip(&mut b);
        assert_eq!(b.game.corp.credits, 20 - price(print));
        assert_eq!(b.game.corp.clicks, 0);
        if print == "oppo_research" {
            assert_eq!(b.game.runner.tags, 4);
        } else {
            assert_eq!(b.game.runner.hand.len(), grip.len() - 2);
            assert!(b.game.runner.deck[..2].iter().all(|p| has(&grip, p.uid)));
        }
    }
}

#[test]
fn declining_nonequivalent_exchange_leaves_the_runner_unpaid() {
    let mut b = prepared();
    let before = b.game.runner.credits;
    play(&mut b, "nonequivalent_exchange");
    skip(&mut b);
    assert_eq!(b.game.corp.credits, 25 - price("nonequivalent_exchange"));
    assert_eq!(b.game.runner.credits, before);
}

#[test]
fn trick_of_light_can_decline_the_source_or_move_zero_one_or_two_counters() {
    for count in [-1, 0, 1, 2] {
        let mut b = prepared();
        let from = install(&mut b, "ice_wall", "rd");
        let to = install(&mut b, "project_atlas", "new");
        b.game.piece_mut(from).unwrap().advancement = 3;
        play(&mut b, "trick_of_light");
        select(&mut b, to);
        if count < 0 {
            decline(&mut b);
        } else {
            select(&mut b, from);
            amount(&mut b, count);
        }
        skip(&mut b);
        let moved = count.max(0);
        assert_eq!(piece(&b, from).advancement, 3 - moved);
        assert_eq!(piece(&b, to).advancement, moved);
    }
}

#[test]
fn zero_one_and_two_counter_choices_change_only_the_selected_attribute() {
    for print in [
        "shipment_from_sansan",
        "witness_tampering",
        "restoring_face",
    ] {
        for n in [0, 1, 2] {
            let mut b = prepared();
            b.game.bad_pub = 3;
            let sysop = live(&mut b, "akitaro_watanabe", "hq");
            let wall = install(&mut b, "ice_wall", "hq");
            play(&mut b, print);
            if pending(&b) && b.game.actions().contains(&Action::Select(sysop)) {
                select(&mut b, sysop);
            }
            if pending(&b) && b.game.actions().contains(&Action::Select(wall)) {
                select(&mut b, wall);
            }
            amount(&mut b, n);
            skip(&mut b);
            assert_eq!(has(&b.game.corp.discard, sysop), print == "restoring_face");
            assert_eq!(installed(&b, sysop), print != "restoring_face");
            assert_eq!(
                b.game.bad_pub,
                if print == "shipment_from_sansan" {
                    3
                } else {
                    3 - n as u8
                }
            );
            assert_eq!(
                piece(&b, wall).advancement,
                if print == "shipment_from_sansan" {
                    n
                } else {
                    0
                }
            );
        }
    }
}

#[test]
fn paid_searches_can_leave_an_eligible_title_in_rd() {
    for print in ["recruiting_trip", "localized_product_line"] {
        let mut b = prepared();
        let target = top(&mut b, "akitaro_watanabe");
        let before = b.game.corp.hand.len();
        play(&mut b, print);
        if print == "recruiting_trip" {
            amount(&mut b, 2);
        }
        skip(&mut b);
        assert!(has(&b.game.corp.deck, target));
        assert_eq!(b.game.corp.hand.len(), before);
        assert_eq!(
            b.game.corp.credits,
            20 - if print == "recruiting_trip" {
                2
            } else {
                price(print)
            }
        );
    }
}

#[test]
fn revealing_the_grip_need_not_remove_cards_or_buy_counters() {
    for print in ["touch_ups", "invasion_of_privacy", "focus_group"] {
        let mut b = prepared();
        let wall = install(&mut b, "ice_wall", "rd");
        let event = hand(&mut b, "sure_gamble");
        let grip: Vec<_> = b.game.runner.hand.iter().map(|p| p.uid).collect();
        play(&mut b, print);
        let mut shown = false;
        for _ in 0..100 {
            let print = piece(&b, event).id;
            shown |= b.game.activity().events.iter().any(|e| {
                matches!(&e.fact, crate::Occurrence::Reveal { ids, .. } if ids.contains(&print))
            });
            if !pending(&b) {
                break;
            }
            let (i, _) = pass(&b);
            b.choose_index(i, None);
        }
        assert!(shown, "{print}");
        assert!(!pending(&b));
        assert_eq!(
            b.game.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
            grip
        );
        assert_eq!(b.game.corp.credits, 20 - price(print));
        assert_eq!(
            piece(&b, wall).advancement,
            if print == "touch_ups" { 2 } else { 0 }
        );
    }
}

#[test]
fn zero_is_available_despite_funds_targets_and_tags() {
    for print in [
        "psychographics",
        "ip_enforcement",
        "bigger_picture",
        "recruiting_trip",
    ] {
        let mut b = prepared();
        let wall = install(&mut b, "ice_wall", "rd");
        let sysop = top(&mut b, "akitaro_watanabe");
        let before = b.game.runner.credits;
        let op = play(&mut b, print);
        resolve(&mut b, |b| {
            b.offers()
                .iter()
                .position(|a| a["mode"] == "take" || a["mode"] == 0)
                .unwrap_or(0)
        });
        assert!(has(&b.game.corp.discard, op), "{print}");
        assert_eq!(b.game.runner.tags, 2);
        assert_eq!(b.game.runner.credits, before);
        assert_eq!(b.game.corp.credits, 20 - price(print), "{print}");
        assert_eq!(b.game.runner.scored.len(), 1);
        assert_eq!(piece(&b, wall).advancement, 0);
        assert!(has(&b.game.corp.deck, sysop));
    }
}

#[test]
fn power_shutdown_for_zero_trashes_the_chosen_free_program_without_milling() {
    let mut b = prepared();
    let other = install(&mut b, "datasucker", "");
    let target = install(&mut b, "self_modifying_code", "");
    let first = b.game.corp.deck[0].uid;
    b.game.last_runner.attempted = true;
    play(&mut b, "power_shutdown");
    amount(&mut b, 0);
    if pending(&b) {
        select(&mut b, target);
    }
    assert_eq!(b.game.corp.deck[0].uid, first);
    assert!(installed(&b, other));
    assert!(has(&b.game.runner.discard, target));
}
