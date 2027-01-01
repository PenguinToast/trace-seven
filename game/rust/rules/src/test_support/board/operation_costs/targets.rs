//! Chosen copies and exact limits on the Runner's options.
use super::super::{
    identity::{decline, exact},
    roots::site,
};
use super::*;
use crate::corp_extra::orders::Choice;
use crate::observation::PickPurpose;

pub(super) fn revealed(b: &Board, card: Uid) -> bool {
    let print = piece(b, card).id;
    b.game.activity().events.iter().any(|event| {
        matches!(&event.fact, crate::Occurrence::Reveal {side: Corp, ids, ..} if ids.contains(&print))
    })
}

#[test]
fn bad_times_deducts_from_the_chosen_mix_of_three_memory_pools() {
    for (virus, chess) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (2, 0)] {
        let mut b = fixture();
        install(&mut b, "deep_red", "");
        install(&mut b, "memstrips", "");
        b.game.runner.tags = 1;
        play(&mut b, "bad_times");
        let allocation = |virus, chess| {
            Action::CorpChoice(Choice::Memory {
                virus,
                chess,
                utility: 0,
            })
        };
        exact(&mut b, allocation(virus, chess));
        assert_eq!(crate::runner::max_memory(&b.game), 2 + virus + chess);
        // Losing all remaining memory has exactly one legal allocation,
        // exposing each restricted capacity independently of ordinary MU.
        let mut remaining = Vec::new();
        crate::runner::memory::loss_options(&b.game, 8, &mut remaining);
        assert_eq!(remaining, [allocation(3 - virus, 3 - chess)]);
    }
}

#[test]
fn recall_trashes_only_the_requested_root_and_gains_its_trash_cost() {
    for asset in [true, false] {
        let mut b = fixture();
        let pad = live(&mut b, "pad_campaign", "new");
        let remote = site(&b, pad);
        let ash = live(&mut b, "ash_2x3zb9cy", &remote);
        let (target, survivor, amount) = if asset { (pad, ash, 4) } else { (ash, pad, 3) };
        play(&mut b, "product_recall");
        select(&mut b, target);
        assert_eq!(b.game.corp.credits, 5 - cost("product_recall") + amount);
        assert!(has(&b.game.corp.discard, target));
        assert!(installed(&b, survivor) && piece(&b, survivor).rezzed);
    }
}

#[test]
fn scapenet_removes_the_chosen_virtual_resource_or_chip_without_trashing_it() {
    for virtual_card in [true, false] {
        let mut b = fixture();
        let wheel = install(&mut b, "the_turning_wheel", "");
        let chip = install(&mut b, "akamatsu_mem_chip", "");
        let (target, other) = if virtual_card {
            (wheel, chip)
        } else {
            (chip, wheel)
        };
        b.game.last_runner.successful.ensure_total(1);
        play(&mut b, "scapenet");
        exact(&mut b, Action::Bid(0));
        exact(&mut b, Action::Bid(0));
        select(&mut b, target);
        assert!(has(&b.game.runner.removed, target));
        assert!(!has(&b.game.runner.discard, target));
        assert!(installed(&b, other));
    }
}

#[test]
fn shutdown_gives_the_runner_only_affordable_targets_while_retribution_leaves_rd_alone() {
    for print in ["retribution", "power_shutdown"] {
        for (milled, choose_hardware) in [(1, true), (2, true), (2, false)] {
            let mut b = fixture();
            let chip = install(&mut b, "akamatsu_mem_chip", "");
            let breaker = install(&mut b, "corroder", "");
            b.game.runner.tags = 1;
            b.game.last_runner.attempted = true;
            let first = b
                .game
                .corp
                .deck
                .iter()
                .take(milled)
                .map(|p| p.uid)
                .collect::<Vec<_>>();
            play(&mut b, print);
            if print == "power_shutdown" {
                // Inspect even the one-credit menu before a forced pick.
                b.game.manual_windows[Runner as usize] = true;
                amount(&mut b, milled as i16);
                assert_eq!(b.game.side, Runner);
                let menu = b.game.actions();
                assert!(menu.contains(&Action::Select(chip)));
                assert_eq!(menu.contains(&Action::Select(breaker)), milled >= 2);
            }
            let (target, other) = if choose_hardware {
                (chip, breaker)
            } else {
                (breaker, chip)
            };
            select(&mut b, target);
            assert!(has(&b.game.runner.discard, target));
            assert!(installed(&b, other));
            let pile = if print == "power_shutdown" {
                &b.game.corp.discard
            } else {
                &b.game.corp.deck
            };
            assert!(first.iter().all(|&uid| has(pile, uid)));
        }
    }
}

#[test]
fn big_deal_only_offers_scoring_when_the_new_advancement_total_is_sufficient() {
    for goal in ["scorable", "short", "runner"] {
        let mut b = fixture();
        b.game.corp.credits = 25;
        let scorable = install(&mut b, "project_atlas", "new");
        let short = install(&mut b, "priority_requisition", "new");
        let rig = install(&mut b, "akamatsu_mem_chip", "");
        let target = match goal {
            "short" => short,
            "runner" => rig,
            _ => scorable,
        };
        let op = play(&mut b, "big_deal");
        select(&mut b, target);
        if goal == "scorable" {
            boolean(&mut b, true);
        }
        assert_eq!(has(&b.game.corp.scored, scorable), goal == "scorable");
        assert_eq!(
            piece(&b, short).advancement,
            if goal == "short" { 4 } else { 0 }
        );
        assert_eq!(
            piece(&b, rig).advancement,
            if goal == "runner" { 4 } else { 0 }
        );
        assert!(has(&b.game.corp.removed, op));
        assert_eq!(b.game.corp.clicks, 0);
    }
}

#[test]
fn foxfire_excludes_the_program_and_trashes_only_the_chosen_link_or_virtual_card() {
    for link in [true, false] {
        let mut b = fixture();
        let chip = install(&mut b, "dyson_mem_chip", "");
        let wheel = install(&mut b, "the_turning_wheel", "");
        let prog = install(&mut b, "corroder", "");
        play(&mut b, "foxfire");
        for _ in 0..2 {
            assert!(!b.game.actions().contains(&Action::Select(prog)));
            if b.game.actions().contains(&Action::Bid(0)) {
                exact(&mut b, Action::Bid(0));
            }
        }
        assert!(!b.game.actions().contains(&Action::Select(prog)));
        let (target, other) = if link { (chip, wheel) } else { (wheel, chip) };
        select(&mut b, target);
        assert!(has(&b.game.runner.discard, target));
        assert!(installed(&b, prog) && installed(&b, other));
    }
}

#[test]
fn restoring_face_reveals_and_trashes_only_the_selected_staff_member() {
    for index in 0..3 {
        let mut b = fixture();
        let staff = ["bernice_mai", "drago_ivanov", "charlotte_cacador"]
            .map(|name| install(&mut b, name, "new"));
        let target = staff[index];
        b.game.bad_pub = 3;
        play(&mut b, "restoring_face");
        select(&mut b, target);
        assert!(revealed(&b, target));
        amount(&mut b, 2);
        assert!(has(&b.game.corp.discard, target));
        assert_eq!(b.game.bad_pub, 1);
        assert!(
            staff
                .into_iter()
                .all(|uid| uid == target || installed(&b, uid))
        );
    }
}

#[test]
fn touch_ups_can_stop_after_shuffling_one_of_two_eligible_programs() {
    let mut b = fixture();
    let wall = install(&mut b, "ice_wall", "hq");
    let mimic = hand(&mut b, "mimic");
    let corroder = hand(&mut b, "corroder");
    let before = b.game.runner.hand.len();
    play(&mut b, "touch_ups");
    if b.game.actions().contains(&Action::Select(wall)) {
        select(&mut b, wall);
    }
    exact(
        &mut b,
        Action::CorpChoice(Choice::Type(crate::Kind::Program)),
    );
    select(&mut b, mimic);
    decline(&mut b);
    assert_eq!(piece(&b, wall).advancement, 2);
    assert!(has(&b.game.runner.deck, mimic));
    assert!(has(&b.game.runner.hand, corroder));
    assert_eq!(b.game.runner.hand.len(), before - 1);
}

#[test]
fn peer_review_only_announces_the_unconcealed_cards() {
    let mut b = fixture();
    let hidden = hand(&mut b, "project_atlas");
    let visible = hand(&mut b, "archer");
    play(&mut b, "peer_review");
    select(&mut b, hidden);
    assert!(revealed(&b, visible));
    assert!(!revealed(&b, hidden));
    decline(&mut b);
    assert!(has(&b.game.corp.hand, hidden));
    assert_eq!(b.game.corp.credits, 5 + 7 - cost("peer_review"));
}

#[test]
fn threat_assessment_puts_only_the_selected_card_on_top() {
    for program in [true, false] {
        let mut b = fixture();
        b.game.last_runner.trashed_corp = true;
        let breaker = install(&mut b, "corroder", "");
        let kati = install(&mut b, "kati_jones", "");
        let (target, other) = if program {
            (breaker, kati)
        } else {
            (kati, breaker)
        };
        play(&mut b, "threat_assessment");
        select(&mut b, target);
        boolean(&mut b, false);
        assert_eq!(b.game.runner.deck[0].uid, target);
        assert!(installed(&b, other));
        assert_eq!(b.game.runner.tags, 0);
    }
}

#[test]
fn realloc_only_refunds_the_two_selected_ice() {
    for expensive in [true, false] {
        let mut b = fixture();
        let first = live(&mut b, "diviner", "rd");
        let cheap = live(&mut b, "ice_wall", "hq");
        let costly = live(&mut b, "palisade", "archives");
        let (second, other) = if expensive {
            (costly, cheap)
        } else {
            (cheap, costly)
        };
        play(&mut b, "realloc");
        let resumed = b.reopen();
        let observed = resumed.game.observe(Corp, &resumed.game.actions()).unwrap();
        assert_eq!(observed.offers.len(), 3);
        for (offer, row) in observed.offers.iter().zip(resumed.offers()) {
            assert_eq!(offer.pick_purpose, Some(PickPurpose::Derez));
            assert_eq!(row["pickPurpose"], "derez");
            assert_eq!(row["pickGain"], cost(offer.id.unwrap().name()));
        }
        select(&mut b, first);
        select(&mut b, second);
        assert!(!piece(&b, first).rezzed && !piece(&b, second).rezzed);
        assert!(piece(&b, other).rezzed);
        assert_eq!(
            b.game.corp.credits,
            5 - cost("realloc") + cost("diviner") + cost(piece(&b, second).id.name())
        );
    }
}

#[test]
fn hangeki_only_exposes_the_selected_agenda_to_the_runner() {
    for first in [true, false] {
        let mut b = fixture();
        let hostile = install(&mut b, "hostile_takeover", "new");
        let atlas = install(&mut b, "project_atlas", "new");
        b.game.last_runner.trashed_corp = true;
        let (target, other) = if first {
            (hostile, atlas)
        } else {
            (atlas, hostile)
        };
        let op = play(&mut b, "hangeki");
        select(&mut b, target);
        boolean(&mut b, true);
        assert_eq!(b.game.accessed_card(), Some(target));
        b.choose(|a| a["access"] == "steal");
        assert_eq!(b.game.runner.scored.len(), 1);
        assert!(has(&b.game.runner.scored, target));
        assert!(installed(&b, other));
        assert!(has(&b.game.corp.removed, op));
    }
}

#[test]
fn hansei_review_pays_before_trashing_the_selected_hq_copy() {
    for agenda in [true, false] {
        let mut b = fixture();
        let atlas = hand(&mut b, "project_atlas");
        let archer = hand(&mut b, "archer");
        let (target, other) = if agenda {
            (atlas, archer)
        } else {
            (archer, atlas)
        };
        play(&mut b, "hansei_review");
        assert_eq!(b.game.corp.credits, 5 - cost("hansei_review") + 10);
        select(&mut b, target);
        assert!(has(&b.game.corp.discard, target));
        assert!(has(&b.game.corp.hand, other));
    }
}

#[test]
fn self_growth_returns_exactly_the_two_chosen_cards() {
    for program in [true, false] {
        let mut b = fixture();
        let kati = install(&mut b, "kati_jones", "");
        let chip = install(&mut b, "akamatsu_mem_chip", "");
        let breaker = install(&mut b, "corroder", "");
        let (second, other) = if program {
            (breaker, chip)
        } else {
            (chip, breaker)
        };
        b.game.runner.tags = 1;
        play(&mut b, "self_growth_program");
        select(&mut b, kati);
        select(&mut b, second);
        assert!(has(&b.game.runner.hand, kati));
        assert!(has(&b.game.runner.hand, second));
        assert!(installed(&b, other));
        assert_eq!(b.game.runner.tags, 1);
    }
}
