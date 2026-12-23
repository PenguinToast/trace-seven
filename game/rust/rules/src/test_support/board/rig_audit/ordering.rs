//! Simultaneous Runner abilities. Every choice also goes through Board's
//! authenticated save/restore comparison before resolving the next instruction.
use super::super::identity::identity;
use super::outcomes::fixture;
use super::*;
use crate::TriggerPlan;
use serde_json::json;

fn order(uid: Uid) -> Action {
    Action::Runner(Pick::Order(uid))
}

fn smart_start(b: &mut Board) {
    runner::start(&mut b.game).unwrap();
    b.game.resolve_forced().unwrap();
}

fn digital() -> Board {
    let mut b = fixture();
    identity(&mut b, "hoshiko_shiro_untold_protagonist");
    b.game.runner.identity.face = 1;
    b.game.runner.credits = 0;
    b
}

// runnerOrder:47
#[test]
fn numbered_daily_casts_keep_their_own_payouts_across_unrelated_installs() {
    let mut b = digital();
    let first = rig(&mut b, "daily_casts");
    rig(&mut b, "the_class_act");
    let second = rig(&mut b, "daily_casts");
    edit(&mut b, second).credits = 4;
    smart_start(&mut b);
    let payouts = b
        .offers()
        .into_iter()
        .filter(|o| o["id"] == "daily_casts")
        .collect::<Vec<_>>();
    assert_eq!(payouts.len(), 2);
    for (i, uid) in [first, second].into_iter().enumerate() {
        assert_eq!(payouts[i]["card"], b.game.uid(uid));
        assert_eq!(
            payouts[i]["labelMessage"],
            json!({"key":"@join","args":{
                "separator":" · ","0":{"key":"@card","args":{"0":"Daily Casts"}},
                "1":{"key":"#{0}","args":{"0":i+1}}
            }})
        );
    }
    exact(&mut b, order(second));
    assert_eq!(piece(&b, first).credits, 8);
    assert_eq!(piece(&b, second).credits, 2);
}

// runnerOrder:67
#[test]
fn collect_rejects_expiring_payouts_and_preserves_the_identity_choice() {
    let mut b = digital();
    let hoshiko = b.game.runner.identity.uid;
    let [a, last, c] = [8, 2, 8].map(|balance| {
        let uid = rig(&mut b, "daily_casts");
        edit(&mut b, uid).credits = balance;
        uid
    });
    smart_start(&mut b);
    let offered = b.offers();
    let income = offered
        .iter()
        .filter(|o| o["triggerIncome"] == 2)
        .map(|o| o["card"].clone())
        .collect::<Vec<_>>();
    assert_eq!(income, [json!(b.game.uid(a)), json!(b.game.uid(c))]);
    let expiring = offered
        .iter()
        .find(|o| o["card"] == b.game.uid(last))
        .unwrap();
    assert_eq!(
        expiring["triggerMessage"]["args"]["1"]["key"],
        "Trash this card"
    );
    let mut restored = b.reopen();
    assert!(
        b.game
            .apply_order(&[a, c, last].map(order), TriggerPlan::Collect)
            .is_err()
    );
    b.compare(&restored);
    let picks = [a, c].map(order);
    let next = b.game.apply_order(&picks, TriggerPlan::Collect).unwrap();
    assert_eq!(
        next,
        restored
            .game
            .apply_order(&picks, TriggerPlan::Collect)
            .unwrap()
    );
    b.compare(&restored);
    assert_eq!(next, [order(hoshiko), order(last)]);
    assert_eq!(b.game.runner.credits, 4);
    assert_eq!(piece(&b, a).credits, 6);
    assert_eq!(piece(&b, c).credits, 6);
    assert!(!b.game.has_schedule());
    assert!(b.game.apply_order(&picks, TriggerPlan::Collect).is_err());
    exact(&mut b, order(hoshiko));
    assert!(b.game.runner_pending.is_none());
    assert_eq!(b.game.runner.credits, 5);
    assert!(has(&b.game.runner.discard, last));
}

// runnerOrder:97
#[test]
fn an_empty_pool_keeps_the_draw_and_income_order_actionable() {
    for draw_first in [None, Some(true), Some(false)] {
        let mut b = digital();
        let hoshiko = b.game.runner.identity.uid;
        let income = rig(&mut b, "rezeki");
        b.game.runner.credits = i16::from(draw_first.is_none());
        let top = b.game.runner.deck[0].uid;
        smart_start(&mut b);
        if let Some(draw) = draw_first {
            assert_eq!(b.game.actions(), [order(hoshiko), order(income)]);
            exact(&mut b, order(if draw { hoshiko } else { income }));
        }
        assert!(b.game.runner_pending.is_none());
        assert_eq!(b.game.runner.credits, i16::from(draw_first != Some(false)));
        assert!(has(&b.game.runner.hand, top));
    }
}

// runnerOrder:147
#[test]
fn the_first_draw_replacement_can_interrupt_either_success_reward() {
    for first in [
        None,
        Some("spent"),
        Some("joy_ride"),
        Some("zenit_chip_jz_2mj"),
    ] {
        let mut b = fixture();
        hand(&mut b, "sure_gamble");
        let chip = rig(&mut b, "zenit_chip_jz_2mj");
        if first.is_some() {
            rig(&mut b, "the_class_act");
        }
        if first == Some("spent") {
            b.game.draw(Runner, 1).unwrap();
            settle(&mut b);
            let bottom = b.game.runner.deck[0].uid;
            exact(&mut b, Action::Select(bottom));
        }
        let sixth = b.game.runner.deck[5].uid;
        let joy = hand(&mut b, "joy_ride");
        play(&mut b, joy);
        let mut orders = 0;
        let mut looked = 0;
        for _ in 0..64 {
            if b.game.run.is_none() {
                break;
            }
            let menu = b.game.actions();
            let pick = |uid| Action::Encounter(run::Choice::Order(uid));
            if menu.contains(&pick(joy)) {
                assert!(menu.contains(&pick(chip)));
                orders += 1;
                exact(
                    &mut b,
                    pick(if first == Some("joy_ride") { joy } else { chip }),
                );
            } else if menu.iter().all(|a| matches!(a, Action::Select(_))) {
                assert_eq!(looked, 0);
                looked = menu.len();
                exact(&mut b, menu.last().unwrap().clone());
            } else if menu.contains(&Action::Continue) {
                exact(&mut b, Action::Continue);
            } else {
                exact(&mut b, Action::Encounter(run::Choice::Leave));
            }
        }
        assert!(b.game.run.is_none());
        let expected = match first {
            Some("joy_ride") => 6,
            Some("zenit_chip_jz_2mj") => 2,
            _ => 0,
        };
        assert_eq!(orders, usize::from(expected > 0), "{first:?}");
        assert_eq!(looked, expected, "{first:?}");
        assert_eq!(
            b.game.runner.hand.len(),
            6 + usize::from(first == Some("spent"))
        );
        assert_eq!(has(&b.game.runner.hand, sixth), first != Some("joy_ride"));
    }
}

// runnerOrder:175
#[test]
fn the_nihilist_waits_for_fermenter_to_supply_a_second_counter() {
    let mut empty = fixture();
    rig(&mut empty, "the_nihilist");
    let bank = rig(&mut empty, "smartware_distributor");
    edit(&mut empty, bank).credits = 1;
    smart_start(&mut empty);
    assert_eq!(piece(&empty, bank).credits, 0);
    assert!(empty.game.runner_pending.is_none() && empty.game.prompt.is_none());
    let mut b = fixture();
    let virus = rig(&mut b, "fermenter");
    rig(&mut b, "the_nihilist");
    assert_eq!(piece(&b, virus).virus, 1);
    smart_start(&mut b);
    assert_eq!(piece(&b, virus).virus, 2);
    exact(&mut b, Action::Answer(true));
    for _ in 0..2 {
        if b.game.side == Runner {
            take(&mut b, virus);
        }
    }
    assert_eq!(b.game.side, Corp);
    exact(&mut b, Action::Answer(false));
    assert_eq!(piece(&b, virus).virus, 0);
    assert_eq!(b.game.runner.hand.len(), 2);
}

// runnerOrder:200
#[test]
fn flipping_the_identity_can_make_an_end_of_turn_reward_available() {
    for hardware in ["bling", "supercorridor"] {
        let mut b = fixture();
        identity(&mut b, "hoshiko_shiro_untold_protagonist");
        rig(&mut b, hardware);
        b.game.accessed_turn = Some(b.game.serial);
        b.game.runner.credits = 3;
        b.game.corp.credits = 5;
        runner::turn_end(&mut b.game).unwrap();
        b.game.resolve_forced().unwrap();
        assert_eq!(
            b.game.runner.identity.face,
            1,
            "{hardware}: {:?}",
            b.game.actions()
        );
        assert_eq!(b.game.runner.credits, 5);
        if hardware == "supercorridor" {
            exact(&mut b, Action::Answer(true));
        }
        assert!(b.game.runner_pending.is_none() && b.game.prompt.is_none());
        assert_eq!(
            b.game.runner.credits,
            if hardware == "bling" { 5 } else { 7 }
        );
    }
}
