//! Cold reads of a partially funded command check the elected action,
//! independently of the currently offered payment choices.
use super::*;
use serde_json::json;
use trace7_live::manual::{Action, Side::Runner};

fn command(game: &mut ManualMatch, action: Action) {
    let actor = game.trusted_game().side;
    let menu = game.menu(actor);
    let index = menu
        .iter()
        .position(|a| a == &action)
        .unwrap_or_else(|| panic!("{action:?} absent from {menu:?}"));
    game.apply(actor, game.revision(), index).unwrap();
}

fn pending() -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","hand":["sure_gamble"],
                  "credits":7,"deck":["creative_commission"]},
        "rig":[{"id":"mystic_maemi","counters":{"credit":2}}]
    }))
    .unwrap();
    game.set_manual_funding([true; 2]);
    let uid = game.trusted_game().runner.hand[0].uid;
    let play = Action::Play { uid, cost: 5 };
    for _ in 0..8 {
        if game.menu(Runner).contains(&play) {
            command(&mut game, play);
            return game;
        }
        command(&mut game, Action::Continue);
    }
    panic!("did not reach event play")
}

fn restore(game: &ManualMatch, payment: Option<PaymentGuard>, mode: Mode) -> Result<ManualMatch> {
    crate::native::KEY.get_or_init(|| [42; 32]);
    let mut seats = crate::native::matches::test_seats();
    for side in SIDES {
        seats[side.name()]["deck"]["format"] = "puzzle".into();
    }
    let m: Match = serde_json::from_value(json!({
        "id":"quoted","seed":"puzzle/quoted","title":"Payment","at":1,
        "revision":0,"branch":0,"head":0,"score":{},"seats":seats
    }))
    .unwrap();
    let facts: Facts = Facts {
        memory: None,
        at: 1,
        timing: Timing::manual(),
        decision: None,
        activity: None,
        payment,
        seek: Offsets {
            observers: None,
            logs: [0; 2],
            events: [0; 2],
            anchors: Default::default(),
        },
    };
    let (_, frame) = m.binding(0).save_step(game, &facts, None).unwrap();
    m.read(frame, None, None, mode).map(|(g, _)| g)
}

#[test]
fn changing_payment_preferences_keeps_the_commitment_and_pays_once() {
    let mut game = pending();
    let original = payment_guard(&game).unwrap();
    game.set_manual_funding([false; 2]);
    assert_eq!(payment_guard(&game).as_ref(), Some(&original));
    let mut game = restore(&game, Some(original), Mode::Resume).unwrap();
    let g = game.trusted_game();
    assert_eq!((g.runner.credits, g.rig[0].credits), (7, 2));
    command(&mut game, Action::Funding(2));
    let g = game.trusted_game();
    assert!(g.funding.is_none());
    assert_eq!((g.runner.credits, g.rig[0].credits), (13, 0));
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].id.name(), "sure_gamble");
    let after = restore(&game, None, Mode::Resume).unwrap();
    assert_eq!(after.trusted_game().runner.credits, 13);
    assert!(!after.menu(Runner).contains(&Action::Funding(2)));
}

#[test]
fn mismatched_price_or_physical_card_blocks_resume_but_not_historical_read() {
    let game = pending();
    for reinstalled in [false, true] {
        let mut changed = game.trusted_game().clone();
        changed.generation = 0;
        if reinstalled {
            changed.runner.hand[0].handle = changed.next_handle();
        } else {
            changed.funding.as_mut().unwrap().cost += 1;
        }
        let changed = ManualMatch::opened(changed);
        assert_ne!(payment_guard(&changed), payment_guard(&game));
        assert!(restore(&game, payment_guard(&changed), Mode::Resume).is_err());
        let playback = restore(&game, payment_guard(&changed), Mode::Playback).unwrap();
        let g = playback.trusted_game();
        assert_eq!((g.runner.credits, g.rig[0].credits), (7, 2));
    }
}
