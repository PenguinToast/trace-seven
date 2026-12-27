//! Multi-card costs, simultaneous loss and responses from engine.test.ts.
use super::{
    Board,
    driver::{choose_preferred, complete, done, step, until},
    identity::{hand, identity, top},
    operation_modes::{fixture, play, play_copy, playable, runner},
    roots::{choose_action, has, install, installed, piece},
};
use crate::{
    Action, Occurrence,
    Side::Runner,
    run,
    runner::{Choice, Pending},
    test_support::rig::runner_table::Pick::{Access, AccessSource, Answer, Branch, Card},
};
use trace7_cards::behavior::Damage;

fn action() -> Board {
    let mut b = fixture();
    runner(&mut b);
    b
}

fn clear_grip(b: &mut Board) {
    b.game.runner.deck.append(&mut b.game.runner.hand);
}
fn settle(b: &mut Board) {
    b.game.settle().unwrap();
    b.present();
}

// engine:679
#[test]
fn buffer_drive_can_preempt_either_grip_loss_reward_or_recover_the_card_after_payout() {
    ruling!(
        [611, 850],
        "Buffer Drive can resolve before or after both grip-loss payouts"
    );
    for print in ["strike_fund", "steelskin_scarring"] {
        for first in [true, false] {
            let mut b = action();
            let drive = install(&mut b, "buffer_drive", "");
            clear_grip(&mut b);
            let event = hand(&mut b, print);
            let other = hand(&mut b, "sure_gamble");
            let bank = b.game.runner.credits;
            b.game.damage(2, Damage::Net).unwrap();
            settle(&mut b);
            assert!(matches!(b.game.runner_pending, Some(Pending::Order { .. })));
            assert!(b.game.runner.hand.is_empty());
            assert!(has(&b.game.runner.discard, event) && has(&b.game.runner.discard, other));
            let order = if first { drive } else { event };
            let selected =
                choose_preferred(&b, &[Card(order)]).expect("both triggers are orderable");
            b.choose_index(selected, None);
            let mut rewards = 0;
            let mut recoveries = 0;
            for _ in 0..12 {
                if done(&b) {
                    break;
                }
                if let Some(Pending::TrashReward { source, .. }) = b.game.runner_pending.as_ref() {
                    assert_eq!(*source, event);
                    rewards += 1;
                    choose_action(&mut b, Action::Runner(Choice::Confirm(true)));
                } else if let Some(i) = choose_preferred(&b, &[Card(event)]) {
                    assert!(choose_preferred(&b, &[Card(other)]).is_some());
                    recoveries += 1;
                    b.choose_index(i, None);
                } else {
                    step(&mut b, &[Answer(true), Branch(true)])
                }
            }
            assert!(done(&b));
            assert_eq!(recoveries, 1);
            assert_eq!(rewards, i16::from(!first));
            assert_eq!(b.game.runner.deck.last().unwrap().uid, event);
            assert_eq!(
                b.game.runner.credits,
                bank + if print == "strike_fund" {
                    2 * rewards
                } else {
                    0
                }
            );
            assert_eq!(
                b.game.runner.hand.len(),
                if print == "steelskin_scarring" {
                    2 * rewards as usize
                } else {
                    0
                }
            );
        }
    }
}

// engine:713
#[test]
fn the_price_trashes_all_four_before_steelskin_draws_two_before_the_install() {
    ruling!(
        [853, 854],
        "The Price trashes four cards before Steelskin draws the fifth and sixth"
    );
    let mut b = action();
    let price = hand(&mut b, "the_price");
    let [sixth, fifth, install, third, second, first] = [
        "leech",
        "unity",
        "cleaver",
        "overclock",
        "sure_gamble",
        "steelskin_scarring",
    ]
    .map(|name| top(&mut b, name));
    play_copy(&mut b, price);
    assert!(matches!(b.game.runner_pending,Some(Pending::TrashReward{source,..})if source==first));
    for uid in [first, second, third, install] {
        assert!(has(&b.game.runner.discard, uid));
    }
    choose_action(&mut b, Action::Runner(Choice::Confirm(true)));
    assert!(has(&b.game.runner.hand, fifth) && has(&b.game.runner.hand, sixth));
    complete(&mut b, &[Card(install)]);
    assert!(installed(&b, install));
    assert!(has(&b.game.runner.hand, fifth) && has(&b.game.runner.hand, sixth));
}

// engine:732
#[test]
fn moshing_trashes_three_simultaneously_and_aniccam_queues_once_before_the_event() {
    let mut b = action();
    install(&mut b, "aniccam", "");
    clear_grip(&mut b);
    let event = hand(&mut b, "moshing");
    let bank = b.game.runner.credits;
    let first = hand(&mut b, "strike_fund");
    let second = hand(&mut b, "strike_fund");
    assert!(!playable(&b, event));
    let third = hand(&mut b, "sure_gamble");
    play_copy(&mut b, event);
    until(&mut b, &[Card(first), Card(second), Card(third)], |b| {
        matches!(b.game.runner_pending, Some(Pending::Order { .. }))
    });
    assert!(b.game.runner.hand.is_empty());
    assert!(!b.game.runner_state.event_played);
    assert_eq!(b.game.actions().len(), 3);
    complete(&mut b, &[Answer(true), Branch(true)]);
    assert_eq!(b.game.runner.hand.len(), 4);
    assert_eq!(b.game.runner.credits, bank + 7);
}

// engine:757
#[test]
fn game_over_protects_the_breaker_and_the_paid_choice_then_trashes_the_rest_together() {
    let mut b = fixture();
    let [breaker, saved, a, c] =
        ["cleaver", "nga", "leech", "fermenter"].map(|name| install(&mut b, name, ""));
    b.game.stolen_last_turn = true;
    play(&mut b, "game_over");
    choose_action(
        &mut b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Type(
            crate::Kind::Program,
        )),
    );
    assert!(choose_preferred(&b, &[Card(breaker)]).is_none());
    assert_eq!(b.game.rig.len(), 4);
    let pick = choose_preferred(&b, &[Card(saved)]).unwrap();
    b.choose_index(pick, None);
    assert!(b.game.activity().transactions().any(|t| {
        matches!(t.purpose, Some(crate::PaymentReason::Save(card)) if card.uid == saved)
            && t.side == crate::Side::Runner
            && t.delta == -3
    }));
    let origins: Vec<_> = b
        .game
        .activity()
        .events
        .iter()
        .filter_map(|e| {
            if let Occurrence::Trash { card, .. } = e.fact
                && [a, c].contains(&card.uid)
            {
                Some((e.origin, e.parent))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(origins.len(), 2);
    assert_eq!(origins[0], origins[1]);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, 2);
    assert_eq!(
        b.game.rig.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [breaker, saved]
    );
    assert!(has(&b.game.runner.discard, a) && has(&b.game.runner.discard, c));
    assert_eq!(b.game.bad_pub, 1);
}

// engine:793
#[test]
fn aniccam_sees_event_cleanup_and_host_loss_but_no_extra_grip_reward() {
    ruling!(
        [416, 609, 848, 1318],
        "Aniccam sees played or formerly hosted events as game trashes"
    );
    for name in ["steelskin_scarring", "strike_fund"] {
        let mut b = action();
        install(&mut b, "aniccam", "");
        let hand = b.game.runner.hand.len();
        let cash = b.game.runner.credits;
        play(&mut b, name);
        super::roots::finish(&mut b);
        assert_eq!(
            b.game.runner.hand.len(),
            hand + 1 + if name == "steelskin_scarring" { 3 } else { 0 }
        );
        assert_eq!(
            b.game.runner.credits,
            cash - 1 + if name == "strike_fund" { 4 } else { 0 }
        );
    }
    let mut b = action();
    install(&mut b, "aniccam", "");
    let event = hand(&mut b, "strike_fund");
    let host = install(&mut b, "read_write_share", "");
    complete(&mut b, &[Card(event)]);
    assert_eq!(piece(&b, event).host, Some(host));
    let count = b.game.runner.hand.len();
    b.game.trash_by(Runner, host).unwrap();
    settle(&mut b);
    super::roots::finish(&mut b);
    assert!(has(&b.game.runner.discard, event));
    assert_eq!(b.game.runner.hand.len(), count + 1);
}

// engine:814
#[test]
fn au_co_counts_instructions_not_cards_and_excludes_install_damage_costs() {
    let mut b = action();
    let me = identity(&mut b, "au_co_the_gold_standard_in_clones");
    let batch = b.game.corp.hand[..3].iter().map(|p| p.uid).collect();
    b.game
        .trash_hq_group(batch, crate::state::HqTrash::Private)
        .unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(piece(&b, me).power, 1);
    b.game.damage(2, Damage::Net).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(piece(&b, me).power, 2);
    install(&mut b, "ghosttongue", "");
    assert_eq!(piece(&b, me).power, 2);
}

// engine:825
#[test]
fn ansel_still_permits_the_once_per_turn_carnivore_cost_but_prevents_the_trash() {
    ruling!(
        [457, 458],
        "Under Ansel, Carnivore can pay its full cost once without trashing the accessed card"
    );
    let mut b = action();
    install(&mut b, "carnivore", "");
    let card = top(&mut b, "palisade");
    let grip = b.game.runner.hand.len();
    for first in [true, false] {
        run::start(&mut b.game, "rd", None, trace7_cards::Run::ANY).unwrap();
        b.game.run.as_mut().unwrap().locked = true;
        settle(&mut b);
        let offer = AccessSource("carnivore");
        until(&mut b, &[], |b| b.game.accessed_card() == Some(card));
        assert_eq!(choose_preferred(&b, &[offer]).is_some(), first);
        complete(&mut b, &[offer, Access("leave")]);
        assert_eq!(b.game.runner.hand.len(), grip - 2);
        assert!(has(&b.game.corp.deck, card));
    }
}
