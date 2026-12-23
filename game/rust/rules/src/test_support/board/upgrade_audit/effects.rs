//! tests/engine/auditUpgradeEffects.test.ts. R&D visibility is covered by
//! the server transcript tests, where actual access lines are available.
use super::*;

#[test]
fn self_destruct_trace_excludes_the_cost_and_protected_architect() {
    let mut b = table(Runner);
    let bomb = live(&mut b, "self_destruct", "new");
    let server = site(&b, bomb);
    let safe = live(&mut b, "architect", &server);
    let wall = live(&mut b, "ice_wall", &server);
    start(&mut b, &server);
    paid_during_run(&mut b, bomb);
    for (side, bid) in [(Corp, 0), (Runner, 1)] {
        assert_eq!(trace(&b), Some(1));
        assert_eq!(b.game.side, side);
        take(&mut b, Bid(bid));
    }
    assert!(has(&b.game.corp.discard, bomb));
    assert!(has(&b.game.corp.discard, wall));
    assert!(installed(&b, safe));
    assert_eq!(b.game.runner.credits, 29);
}

#[test]
fn wisp_can_deny_friday_chip_without_a_used_breaker() {
    for self_trash in [true, false] {
        let mut b = table(Runner);
        let wisp = live(&mut b, "will_o_the_wisp", "rd");
        let chip = install(&mut b, "friday_chip", "");
        let unused = install(&mut b, "corroder", "");
        start(&mut b, "rd");
        let mut offered = false;
        resolve(&mut b, |b, menu| {
            if let Some(q) = b.game.prompt
                && q.source == wisp
                && b.game.side == Corp
            {
                offered = true;
                return Some(Answer(self_trash));
            }
            if b.game.prompt.is_some_and(|q| q.source == chip) {
                return Some(Answer(true));
            }
            menu.iter()
                .find(|a| matches!(a, Encounter(Run::Trash(_))))
                .cloned()
        });
        assert!(offered);
        assert!(has(&b.game.corp.discard, wisp));
        assert!(installed(&b, unused));
        assert_eq!(piece(&b, chip).virus, if self_trash { 0 } else { 1 });
    }
}
