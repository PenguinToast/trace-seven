use super::*;
use crate::{
    Action, Event,
    test_support::{install, restore, table},
};

// A payment interruption on the Corp turn can be nested under an
// unrelated, otherwise indistinguishable OutsideSpent instruction.
fn attacked() -> (Game, crate::Uid, crate::Uid) {
    let mut g = table();
    let grid = install(&mut g, "shackleton_grid");
    let mercur = install(&mut g, "net_mercur");
    g.apply(Action::Run("hq".into())).unwrap();
    g.active = Corp;
    (g, grid, mercur)
}

#[test]
fn an_outer_spend_cannot_claim_a_childs_reaction() {
    let (mut g, grid, mercur) = attacked();
    g.queue_outside_spend(None, Vec::new()).unwrap();
    let caller = g.begin_cost_group();
    let earned =
        runner::Trigger::new(&g, g.piece(mercur).unwrap(), Event::FirstStealthSpend, None).unwrap();
    runner::queue_observers(&mut g, vec![earned]).unwrap();
    assert!(caller.owns_group(&g));
    for mut branch in [restore(&g), g] {
        branch.settle().unwrap();
        assert_eq!(branch.side, Runner);
        assert!(branch.runner_pending.is_some());
        assert!(branch.prompt.is_none());
        assert!(
            matches!(branch.queue.last(), Some(Task::Triggers{event:Event::OutsideSpent, remaining, ..}) if remaining[0].source == grid)
        );
    }
}

#[test]
fn trash_and_spend_observers_share_the_window_before_a_paid_search() {
    let mut g = table();
    let mut operation = g.corp.deck.pop().unwrap();
    operation.id = crate::id("death_and_taxes").unwrap();
    let taxes = operation.uid;
    g.corp.resolving.push(operation);
    g.announce_current(Corp, taxes, false).unwrap();
    let grid = install(&mut g, "shackleton_grid");
    let code = install(&mut g, "self_modifying_code");
    g.runner.deck[0].id = crate::id("mantle").unwrap();
    let found = g.runner.deck[0].uid;
    let search = Action::Runner(runner::Choice::Pick(found));
    let pool = g.corp.credits;
    g.bad_pub = 2;
    // Pay the search with run credits and leave the install price in the pool.
    g.runner.credits = g.runner.deck[0].id.card().cost.unwrap();
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Ability {
        uid: code,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.runner.discard[0].uid, code);
    assert_eq!(g.run.as_ref().unwrap().credits, 0);
    for order in [[grid, taxes], [taxes, grid]] {
        let mut branch = restore(&g);
        branch.apply(Action::Select(order[0])).unwrap();
        for source in order {
            assert_eq!(branch.side, Corp);
            assert_eq!(branch.prompt.unwrap().source, source);
            branch = restore(&branch);
            branch.apply(Action::Answer(source == taxes)).unwrap();
        }
        assert_eq!(branch.corp.credits, pool + 1);
        branch.apply(search.clone()).unwrap();
        assert!(branch.rig.iter().any(|p| p.uid == found));
        assert_eq!(branch.runner.credits, 0);
    }
}

#[test]
fn the_active_seat_finishes_all_spends_before_the_other_seat_acts() {
    for one_price in [false, true] {
        let (mut g, grid, mercur) = attacked();
        let caller = g.boundary();
        if one_price {
            g.queue
                .push(Task::CostObservers(cost::CostObservers::one_price()));
        } else {
            let _ = g.begin_cost_group();
        }
        let earned =
            runner::Trigger::new(&g, g.piece(mercur).unwrap(), Event::FirstStealthSpend, None)
                .unwrap();
        g.queue_outside_spend(None, vec![earned]).unwrap();
        g.queue_outside_spend(None, Vec::new()).unwrap();
        assert!(caller.owns_group(&g));
        for mut branch in [restore(&g), g] {
            branch.settle().unwrap();
            if !one_price {
                assert_eq!(branch.trigger_order(), [grid, grid]);
                let parts = branch.actions();
                assert_ne!(parts[0], parts[1]);
                branch = restore(&branch);
                branch.apply(parts[1].clone()).unwrap();
                let mut accept = restore(&branch);
                accept.apply(Action::Answer(true)).unwrap();
                assert_eq!(accept.runner.hand.len(), 1);
                assert_eq!(accept.side, Runner);
                assert!(accept.runner_pending.is_some());
            }
            for _ in 0..if one_price { 1 } else { 2 } {
                assert_eq!(branch.side, Corp);
                assert_eq!(branch.prompt.as_ref().unwrap().source, grid);
                assert!(branch.runner_pending.is_none());
                branch = restore(&branch);
                branch.apply(Action::Answer(false)).unwrap();
            }
            assert_eq!(branch.side, Runner);
            assert!(branch.runner_pending.is_some());
            assert!(
                !branch
                    .queue
                    .iter()
                    .any(|t| matches!(t, Task::CostObservers(_)))
            );
        }
    }
}
