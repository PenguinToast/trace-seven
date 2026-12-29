//! Simultaneous trash reactions in tests/engine/overseerMatrix.test.ts and
//! the Death and Taxes case in tests/engine/optionalRewards.test.ts.
use super::super::identity::{exact, opening};
use super::*;

fn play(b: &mut Board, uid: Uid) {
    let key = b.game.uid(uid);
    b.choose(|a| a["kind"] == "play" && a["card"] == key);
}

fn hq() -> (Board, Uid) {
    let mut b = opening();
    let matrix = live(&mut b, "overseer_matrix", "hq");
    (b, matrix)
}

// These fixtures enter a batch directly. Settle it like a submitted click.
fn settle_trashes(b: &mut Board) {
    b.game.resolve_forced().unwrap();
    b.present();
}

fn trash_hq(b: &mut Board, print: &str, count: u16) {
    assert!(b.game.corp.hand.is_empty());
    for _ in 0..count {
        hand(b, print);
    }
    b.game.begin_recording();
    b.game.trash_random_hq(Runner, count).unwrap();
    settle_trashes(b);
    assert!(b.game.corp.hand.is_empty());
}

fn trash_roots(b: &mut Board, targets: &[Uid]) {
    b.game.begin_recording();
    b.game
        .trash_corp_group(Runner, targets.to_vec(), false)
        .unwrap();
    settle_trashes(b);
    assert!(targets.iter().all(|&uid| has(&b.game.corp.discard, uid)));
}

fn skip_offered(b: &Board) -> bool {
    b.offers().iter().any(|a| a["mode"] == "skip-trashes")
}

#[track_caller]
fn skip(b: &mut Board, source: Uid) {
    question(b, source);
    b.choose(|a| a["mode"] == "skip-trashes");
}

#[track_caller]
fn order(b: &mut Board, source: Uid) {
    let menu = b.game.actions();
    let pick = menu
        .iter()
        .position(|a| {
            b.game
                .ordered_instruction(a)
                .is_some_and(|t| t.source == source)
        })
        .unwrap_or_else(|| panic!("missing {source:?} in {menu:?}"));
    b.choose_index(pick, None);
}

#[test]
fn clan_vengeance_can_skip_the_remaining_tags_after_one_payment_and_a_restore() {
    let mut b = opening();
    let clan = install(&mut b, "clan_vengeance", "");
    let matrix = live(&mut b, "overseer_matrix", "hq");
    edit(&mut b, clan).power = 3;
    for _ in 0..3 {
        hand(&mut b, "hedge_fund");
    }
    runner(&mut b);
    activate(&mut b, clan);
    assert!(b.game.corp.hand.is_empty());
    answer(&mut b, matrix, true);
    assert_eq!(b.game.runner.tags, 1);
    question(&mut b, matrix);
    let index = b
        .offers()
        .iter()
        .position(|a| a["mode"] == "skip-trashes")
        .unwrap();
    let command = b.game.actions()[index].clone();
    for mut fork in [b.reopen(), b] {
        let actions = fork.game.actions();
        let i = actions.iter().position(|a| a == &command).unwrap();
        let offers = fork.game.observe(Corp, &actions).unwrap().offers;
        assert_eq!(
            offers[i].decline_scope(),
            Some(crate::terms::DeclineScope::Trashes)
        );
        assert_eq!(offers[i].mode.as_deref(), Some("skip-trashes"));
        exact(&mut fork, command.clone());
        assert_eq!(fork.game.phase, Phase::Action);
        assert_eq!((fork.game.runner.tags, fork.game.corp.credits), (1, 29));
        trash_hq(&mut fork, "ice_wall", 1);
        answer(&mut fork, matrix, true);
        finish(&mut fork);
        assert_eq!((fork.game.runner.tags, fork.game.corp.credits), (2, 28));
    }
}

#[test]
fn a_decline_or_an_empty_bank_stops_only_the_current_batch_of_tag_offers() {
    for pay in [0, 1, 3] {
        let (mut b, matrix) = hq();
        runner(&mut b);
        b.game.corp.credits = if pay == 0 { 2 } else { pay };
        trash_hq(&mut b, "ice_wall", 3);
        let mut offers = 0;
        while b.game.phase != Phase::Action {
            assert!(offers < 3);
            offers += 1;
            if pay == 0 {
                skip(&mut b, matrix);
            } else {
                answer(&mut b, matrix, true);
            }
        }
        assert_eq!(offers, pay.max(1));
        assert_eq!(i16::try_from(b.game.runner.tags).unwrap(), pay);
        assert_eq!(b.game.corp.credits, if pay == 0 { 2 } else { 0 });
    }
}

#[test]
fn an_unresolved_security_tag_prevents_grouping_overseer_declines() {
    let (mut b, matrix) = hq();
    let mut card = copy(&mut b, "ar_enhanced_security");
    let security = card.uid;
    card.faceup = true;
    b.game.corp.points = card.id.card().points.unwrap();
    b.game.corp.scored.push(card);
    runner(&mut b);
    trash_hq(&mut b, "ice_wall", 3);
    order(&mut b, matrix);
    question(&mut b, matrix);
    assert!(!skip_offered(&b));
    answer(&mut b, matrix, false);
    order(&mut b, security);
    question(&mut b, matrix);
    assert_eq!(b.game.runner.tags, 1);
    skip(&mut b, matrix);
    finish(&mut b);
    assert_eq!((b.game.runner.tags, b.game.corp.credits), (1, 30));
}

#[test]
fn decoy_can_prevent_the_first_paid_tag_before_the_next_offer() {
    let mut b = opening();
    let decoy = install(&mut b, "decoy", "");
    let matrix = live(&mut b, "overseer_matrix", "hq");
    runner(&mut b);
    trash_hq(&mut b, "hedge_fund", 4);
    answer(&mut b, matrix, true);
    assert_eq!(b.game.side, Runner);
    b.choose(|a| a["answer"] == true);
    assert!(has(&b.game.runner.discard, decoy));
    assert_eq!((b.game.runner.tags, b.game.corp.credits), (0, 29));
    answer(&mut b, matrix, true);
    skip(&mut b, matrix);
    finish(&mut b);
    assert_eq!((b.game.runner.tags, b.game.corp.credits), (1, 28));
}

#[test]
fn nanoetching_can_fund_both_overseer_tags_after_singularity_empties_the_root() {
    let mut b = opening();
    let matrix = live(&mut b, "overseer_matrix", "new");
    let remote = site(&b, matrix);
    let income = live(&mut b, "nanoetching_matrix", &remote);
    let event = hand(&mut b, "singularity");
    runner(&mut b);
    b.game.corp.credits = 0;
    play(&mut b, event);
    through(&mut b, |b| b.game.prompt.is_some());
    if !b.game.trigger_order().is_empty() {
        order(&mut b, income);
    }
    answer(&mut b, income, true);
    assert!(has(&b.game.corp.discard, income));
    assert!(has(&b.game.corp.discard, matrix));
    for _ in 0..2 {
        answer(&mut b, matrix, true);
    }
    finish(&mut b);
    assert_eq!((b.game.runner.tags, b.game.corp.credits), (2, 0));
}

#[test]
fn individual_declines_remain_legal_in_both_timing_modes_and_catalog_pools() {
    for pool in [5, trace7_catalog::CURRENT_CARD_POOL] {
        for manual in [false, true] {
            let (mut b, matrix) = hq();
            b.game.pool_version = pool;
            b.game.manual_windows[Corp as usize] = manual;
            runner(&mut b);
            trash_hq(&mut b, "ice_wall", 3);
            for (index, pay) in [true, false, true].into_iter().enumerate() {
                if !b.game.trigger_order().is_empty() {
                    order(&mut b, matrix);
                }
                question(&mut b, matrix);
                assert!(b.game.actions().contains(&Action::Answer(false)));
                assert_eq!(skip_offered(&b), index < 2);
                exact(&mut b, Action::Answer(pay));
            }
            finish(&mut b);
            assert_eq!((b.game.runner.tags, b.game.corp.credits), (2, 28));
        }
    }
}

#[test]
fn wanton_destruction_forces_a_corp_trash_without_offering_overseer_tags() {
    let (mut b, matrix) = hq();
    for _ in 0..3 {
        hand(&mut b, "ice_wall");
    }
    let event = hand(&mut b, "wanton_destruction");
    runner(&mut b);
    play(&mut b, event);
    let spend = Action::Runner(crate::runner::Choice::Amount(3));
    through(&mut b, |b| {
        assert_ne!(b.game.prompt.map(|p| p.source), Some(matrix));
        b.game.actions().contains(&spend)
    });
    exact(&mut b, spend);
    finish(&mut b);
    assert!(b.game.corp.hand.is_empty());
    assert_eq!((b.game.runner.tags, b.game.corp.credits), (0, 30));
}

#[test]
fn skipping_death_and_taxes_preserves_earlier_and_later_income() {
    for accept_first in [true, false] {
        let mut b = table();
        let targets: Vec<_> = (0..4)
            .map(|_| install(&mut b, "pad_campaign", "new"))
            .collect();
        let current = hand(&mut b, "death_and_taxes");
        start(&mut b);
        play(&mut b, current);
        finish(&mut b);
        let before = b.game.corp.credits;
        trash_roots(&mut b, &targets[..3]);
        if accept_first {
            answer(&mut b, current, true);
        }
        skip(&mut b, current);
        finish(&mut b);
        assert_eq!(b.game.corp.credits, before + i16::from(accept_first));
        trash_roots(&mut b, &targets[3..]);
        answer(&mut b, current, true);
        finish(&mut b);
        assert_eq!(b.game.corp.credits, before + i16::from(accept_first) + 1);
    }
}
