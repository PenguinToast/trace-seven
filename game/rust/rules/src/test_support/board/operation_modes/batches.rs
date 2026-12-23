//! Actual affected copies drive payout and the following question. Confirm
//! ordered costs and private choices are resumable at the selection boundary.
use super::*;

#[test]
fn two_private_trashes_trigger_before_recycling_and_draw_exactly_once_after_restore() {
    let mut b = prepared();
    super::super::identity::identity(&mut b, "au_co_the_gold_standard_in_clones");
    let first = hand(&mut b, "ice_wall");
    let second = hand(&mut b, "ice_wall");
    let previous = discard(&mut b, "hedge_fund");
    let before = b.game.corp.hand.len();
    let op = play(&mut b, "simulation_reset");
    select(&mut b, first);
    assert!(has(&b.game.corp.hand, first));
    assert_eq!(b.game.corp.identity.power, 0);
    let mut b = b.reopen();
    select(&mut b, second);
    decline(&mut b);
    assert_eq!(b.game.corp.identity.power, 1);
    assert_eq!(b.game.corp.hand.len(), before - 2);
    for uid in [first, second] {
        assert!(has(&b.game.corp.discard, uid));
        assert!(!piece(&b, uid).faceup);
        assert!(!piece(&b, uid).runner_seen);
    }
    select(&mut b, second);
    assert!(has(&b.game.corp.discard, second));
    let mut b = b.reopen();
    select(&mut b, previous);
    skip(&mut b);
    assert_eq!(b.game.corp.identity.power, 1);
    assert_eq!(b.game.corp.hand.len(), before);
    assert!(has(&b.game.corp.discard, first));
    assert!(has(&b.game.corp.removed, op));
    for uid in [previous, second] {
        assert!(has(&b.game.corp.hand, uid) || has(&b.game.corp.deck, uid));
    }
}

#[test]
fn a_target_lost_between_derezzes_cannot_contribute_to_the_discount() {
    use trace7_cards::batches::Target;
    let mut b = prepared();
    let first = live(&mut b, "ice_wall", "hq");
    let second = live(&mut b, "ice_wall", "rd");
    let candidate = install(&mut b, "neural_katana", "archives");
    let source = hand(&mut b, "divert_power");
    let targets = [second, first].map(|uid| Target {
        uid,
        id: piece(&b, uid).id,
        faceup: true,
        installed_copy: true,
    });
    crate::corp_extra::batches::derez_next(&mut b.game, source, 2, targets.into(), vec![]).unwrap();
    assert!(!piece(&b, first).rezzed);
    assert!(piece(&b, second).rezzed);
    // An independent effect derezzes the second target before the queued step.
    b.game.derez(second).unwrap();
    let mut b = b.reopen();
    b.game.settle().unwrap();
    let before = b.game.corp.credits;
    select(&mut b, candidate);
    skip(&mut b);
    assert!(piece(&b, candidate).rezzed);
    assert_eq!(b.game.corp.credits, before - price("neural_katana") + 3);
}
