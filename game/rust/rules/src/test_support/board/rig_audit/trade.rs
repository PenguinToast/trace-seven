use super::*;
use crate::{Occurrence, runner::Pending};

#[test]
fn both_trash_costs_leave_before_the_grip_reaction_and_the_install_survives_restore() {
    let mut b = table();
    let source = rig(&mut b, "reclaim");
    let grip = hand(&mut b, "steelskin_scarring");
    let spare = hand(&mut b, "sure_gamble");
    let install = discard(&mut b, "corroder");
    let draws = ["diesel", "overclock"].map(|name| top(&mut b, name));
    ability(&mut b, source);
    assert_eq!(chooser(&b), None);
    assert!(b.game.trade_offer(&Action::Select(install)).is_none());
    take(&mut b, grip);
    assert!(
        matches!(b.game.runner_pending, Some(Pending::TrashReward {source,..}) if source==grip)
    );
    assert!(has(&b.game.runner.discard, grip) && has(&b.game.runner.discard, source));
    assert!(!installed(&b, source));
    assert!(has(&b.game.runner.hand, spare));
    let paid = b
        .game
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Trash { card, .. } => Some((card.uid, e.origin.invocation)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(paid.len(), 2);
    assert_eq!((paid[0].0, paid[1].0), (grip, source));
    assert_eq!(paid[0].1, paid[1].1);
    let mut b = b.reopen();
    exact(&mut b, Action::Runner(Pick::Confirm(true)));
    assert!(draws.iter().all(|&uid| has(&b.game.runner.hand, uid)));
    assert_eq!(b.game.runner.credits, 30);
    assert_eq!(chooser(&b), None);
    take(&mut b, install);
    finish(&mut b);
    assert!(installed(&b, install));
    assert_eq!((b.game.runner.credits, b.game.runner.clicks), (28, 3));
}

#[test]
fn recycling_the_paid_equipment_does_not_cancel_or_repeat_the_trade() {
    let mut b = table();
    let source = rig(&mut b, "reboot_karim_hamdan");
    rig(&mut b, "buffer_drive");
    let equipment = hand(&mut b, "corroder");
    let other = hand(&mut b, "sure_gamble");
    let draw = top(&mut b, "overclock");
    b.game.trigger(source, Event::TurnStarted).unwrap();
    settle(&mut b);
    assert!(offered(&b, other).is_none() && chooser(&b).is_some());
    take(&mut b, equipment);
    assert_eq!(b.game.runner.credits, 30);
    assert!(has(&b.game.runner.discard, equipment));
    assert!(!has(&b.game.runner.hand, draw));
    let mut b = b.reopen();
    take(&mut b, equipment);
    finish(&mut b);
    assert_eq!(b.game.runner.deck.last().unwrap().uid, equipment);
    assert_eq!(b.game.runner.credits, 31);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(has(&b.game.runner.hand, draw) && has(&b.game.runner.hand, other));
}
