//! Voluntary payments, copy identity and the domain of nameable cards.
use super::*;

#[test]
fn sync_rerouting_can_leave_the_runner_tagged_with_the_full_bank_after_a_success() {
    let mut b = fixture();
    play(&mut b, "sync_rerouting");
    runner(&mut b);
    b.run("archives");
    boolean(&mut b, false);
    finish(&mut b);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.credits, 5);
    assert_eq!(b.game.this_turn.successful.servers(), ["archives"]);
}

#[test]
fn biased_reporting_counts_both_retained_hardware_copies_but_no_other_type() {
    let mut b = prepared();
    for p in ["akamatsu_mem_chip", "akamatsu_mem_chip", "kati_jones"] {
        install(&mut b, p, "");
    }
    play(&mut b, "biased_reporting");
    use crate::Kind::{Agenda, Hardware, Program, Resource};
    use crate::corp_extra::orders::Choice;
    b = b.reopen();
    assert_eq!(
        b.game.actions(),
        [Resource, Hardware, Program].map(|kind| Action::CorpChoice(Choice::Type(kind)))
    );
    for invalid in [
        Action::CorpChoice(Choice::Type(Agenda)),
        Action::Runner(crate::runner::Choice::Type(Hardware)),
    ] {
        assert!(b.game.apply(invalid).is_err());
    }
    named_kind(&mut b, Hardware);
    b = b.reopen();
    assert_eq!(b.game.side, crate::Side::Runner);
    assert!(skip(&mut b));
    assert_eq!(b.game.corp.credits, 24 - price("biased_reporting"));
    assert_eq!(b.game.rig.len(), 3);
}

#[test]
fn greasing_the_palm_and_unleash_remove_one_tag_each_to_advance_then_fire() {
    let mut b = prepared();
    let ice = hand(&mut b, "neural_katana");
    play(&mut b, "greasing_the_palm");
    select(&mut b, ice);
    resolve(&mut b, |b| {
        b.game
            .actions()
            .iter()
            .position(|a| *a == Action::Answer(true))
            .unwrap_or(0)
    });
    assert_eq!(piece(&b, ice).advancement, 1);
    assert_eq!(b.game.runner.tags, 1);
    let before = b.game.runner.hand.len();
    play(&mut b, "unleash");
    resolve(&mut b, |b| offered(b, ice).unwrap_or(0));
    assert!(piece(&b, ice).rezzed);
    assert_eq!(b.game.runner.hand.len(), before - 3);
    assert_eq!(b.game.runner.tags, 0);
}

#[test]
fn sudden_commandment_can_buy_the_click_with_or_without_playing_the_draw() {
    for use_fund in [true, false] {
        let mut b = prepared();
        let hedge = top(&mut b, "hedge_fund");
        play(&mut b, "sudden_commandment");
        resolve(&mut b, |b| {
            offered(b, hedge)
                .filter(|_| use_fund)
                .or_else(|| b.offers().iter().position(|a| a["answer"] == true))
                .unwrap_or_else(|| pass(b).0)
        });
        assert_eq!(has(&b.game.corp.discard, hedge), use_fund);
        assert_eq!(has(&b.game.corp.hand, hedge), !use_fund);
        // One click was spent launching the operation from the action menu.
        assert_eq!(b.game.corp.clicks + 1, 4);
        assert_eq!(
            b.game.corp.credits,
            17 - price("sudden_commandment") + if use_fund { 4 } else { 0 }
        );
    }
}

#[test]
fn an_empty_play_pick_goes_straight_to_the_mandate_bonus() {
    for pay in [false, true] {
        let mut b = prepared();
        b.game.corp.hand.clear();
        let wall = top(&mut b, "ice_wall");
        let pad = top(&mut b, "pad_campaign");
        play(&mut b, "sudden_commandment");
        assert!(has(&b.game.corp.hand, wall) && has(&b.game.corp.hand, pad));
        // The click offer must remain, with no intervening decline-only
        // question about playing an operation from the two drawn cards.
        assert_eq!(
            b.game.actions(),
            [Action::Answer(true), Action::Answer(false)]
        );
        boolean(&mut b, pay);
        finish(&mut b);
        assert_eq!(b.game.corp.clicks, if pay { 3 } else { 2 });
        assert_eq!(
            b.game.corp.credits,
            20 - price("sudden_commandment") - if pay { 3 } else { 0 }
        );
    }
}

#[test]
fn legal_one_card_searches_can_fail_to_find_the_only_eligible_copy() {
    for print in [
        "consulting_visit",
        "digital_rights_management",
        "fast_track",
        "pivot",
        "secure_and_protect",
    ] {
        let mut b = prepared();
        let p = &mut b.game.corp;
        p.discard.append(&mut p.hand);
        p.discard.append(&mut p.deck);
        let target = top(
            &mut b,
            match print {
                "consulting_visit" => "hedge_fund",
                "secure_and_protect" => "ice_wall",
                _ => "hostile_takeover",
            },
        );
        play(&mut b, print);
        skip(&mut b);
        assert!(has(&b.game.corp.deck, target), "{print}");
        assert_eq!(b.game.corp.credits, 20 - price(print));
        assert!(b.game.corp.hand.is_empty());
        assert_eq!(b.game.installed().count(), 0);
    }
}

#[test]
fn reclamation_can_take_no_copies_and_localized_product_line_can_stop_after_one() {
    for (print, deck) in [
        ("reclamation_order", false),
        ("localized_product_line", true),
    ] {
        let mut b = prepared();
        let [one, two] = std::array::from_fn(|_| {
            if deck {
                top(&mut b, "ice_wall")
            } else {
                discard(&mut b, "ice_wall")
            }
        });
        let before = b.game.corp.hand.len();
        play(&mut b, print);
        if deck {
            select(&mut b, one);
        } else {
            exact(&mut b, Action::Name(id("ice_wall").unwrap()));
        }
        skip(&mut b);
        assert_eq!(b.game.corp.hand.len(), before + usize::from(deck));
        assert_eq!(has(&b.game.corp.hand, one), deck);
        let source = if deck {
            &b.game.corp.deck
        } else {
            &b.game.corp.discard
        };
        assert_eq!(has(source, one), !deck);
        assert!(has(source, two));
    }
}

#[test]
fn trust_operation_rezzes_the_archived_asset_after_either_resource_is_trashed() {
    for first in [true, false] {
        let mut b = prepared();
        let a = install(&mut b, "kati_jones", "");
        let c = install(&mut b, "daily_casts", "");
        let asset = discard(&mut b, "pad_campaign");
        play(&mut b, "trust_operation");
        select(&mut b, if first { a } else { c });
        resolve(&mut b, |b| offered(b, asset).unwrap_or(0));
        for (uid, trashed) in [(a, first), (c, !first)] {
            assert_eq!(installed(&b, uid), !trashed);
            assert_eq!(has(&b.game.runner.discard, uid), trashed);
        }
        assert!(installed(&b, asset));
        assert!(piece(&b, asset).rezzed);
    }
}

#[test]
fn simulation_reset_can_recycle_either_the_newly_trashed_or_an_old_archived_copy() {
    for fresh in [true, false] {
        let mut b = prepared();
        let ice = hand(&mut b, "ice_wall");
        let old = discard(&mut b, "hedge_fund");
        let before = b.game.corp.hand.len();
        play(&mut b, "simulation_reset");
        select(&mut b, ice);
        decline(&mut b);
        let (target, left) = if fresh { (ice, old) } else { (old, ice) };
        select(&mut b, target);
        skip(&mut b);
        assert_eq!(b.game.corp.hand.len(), before);
        assert!(has(&b.game.corp.discard, left));
        assert!(!has(&b.game.corp.discard, target));
    }
}

#[test]
fn cultivate_restores_the_remaining_three_cards_in_the_selected_order() {
    for reverse in [true, false] {
        let mut b = fixture();
        let [trash, take, a, c, d] = std::array::from_fn(|i| b.game.corp.deck[i].uid);
        let order = if reverse { [d, c, a] } else { [a, c, d] };
        play(&mut b, "cultivate");
        for uid in [trash, take, order[0], order[1]] {
            select(&mut b, uid);
        }
        assert!(has(&b.game.corp.discard, trash));
        assert!(has(&b.game.corp.hand, take));
        assert_eq!(
            b.game.corp.deck[..3]
                .iter()
                .map(|p| p.uid)
                .collect::<Vec<_>>(),
            order
        );
    }
}

#[test]
fn absent_corp_identities_are_nameable_without_affecting_unrelated_cards() {
    for print in [
        "salems_hospitality",
        "targeted_marketing",
        "complete_image",
        "ark_lockdown",
        "reclamation_order",
    ] {
        let mut b = prepared();
        let card = hand(&mut b, "sure_gamble");
        let heap = discard(&mut b, "sure_gamble");
        let archive = discard(&mut b, "hedge_fund");
        let grip = b.game.runner.hand.len();
        play(&mut b, print);
        if print == "reclamation_order" {
            assert!(!b.game.actions().contains(&Action::Name(id(print).unwrap())));
            assert!(!b.offers().iter().any(|a| a["mode"] == "decline"));
        }
        let name = id("earth_station_sea_headquarters").unwrap();
        exact(&mut b, Action::Name(name));
        assert!(b.game.activity().events.iter().any(
            |e| matches!(e.fact, crate::Occurrence::NamedCard { side: Corp, print } if print == name)
        ));
        skip(&mut b);
        assert_eq!(
            b.game.runner.hand.len(),
            grip - usize::from(print == "complete_image")
        );
        assert!(has(&b.game.runner.discard, heap));
        assert!(has(&b.game.corp.discard, archive));
        if print == "targeted_marketing" {
            let before = b.game.corp.credits;
            runner(&mut b);
            play_copy(&mut b, card);
            assert_eq!(b.game.corp.credits, before);
        }
    }
}

#[test]
fn game_over_naming_identity_leaves_the_host_the_guest_and_the_runner_identity_in_place() {
    let mut b = prepared();
    let original = b.game.runner.identity.uid;
    let dj = install(&mut b, "dj_fenris", "");
    exact(&mut b, Action::Name(id("chaos_theory_wunderkind").unwrap()));
    let guest = b
        .game
        .hosted
        .iter()
        .find(|p| p.host == Some(dj))
        .unwrap()
        .uid;
    play(&mut b, "game_over");
    named_kind(&mut b, crate::Kind::Identity);
    skip(&mut b);
    assert_eq!(b.game.bad_pub, 1);
    assert!(installed(&b, dj));
    assert!(
        b.game
            .hosted
            .iter()
            .any(|p| p.host == Some(dj) && p.uid == guest)
    );
    assert_eq!(b.game.runner.identity.uid, original);
}
