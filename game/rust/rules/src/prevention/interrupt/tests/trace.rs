//! A trace can open another trace while its interrupts are waiting.
use super::*;
use trace7_cards::trace::Bid;

#[test]
fn a_nested_trace_uses_its_own_source_and_base_then_returns_to_the_outer_bid() {
    let mut g = table();
    let outer = install(&mut g, "troll");
    let inner = install(&mut g, "eavesdrop");
    let switch = install(&mut g, "flip_switch");
    crate::trace::begin(&mut g, outer, Bid::ABILITY).unwrap();
    crate::trace::begin(&mut g, inner, Bid::ABILITY).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(cause(&g, TrashToReduce).unwrap().uid, inner);
    assert_eq!(crate::trace::pending(&g), Some(3));
    g.piece_mut(inner).unwrap().rezzed = false;
    assert!(cause(&g, TrashToReduce).is_none());
    assert_eq!(crate::trace::pending(&g), Some(3));
    g.piece_mut(inner).unwrap().rezzed = true;
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert!(decline.rig.iter().any(|p| p.uid == switch));
    assert!(matches!(decline.prompt.unwrap().effect, Effect::Trace(b) if b.base == 3));
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == switch));
    assert!(matches!(g.prompt.unwrap().effect, Effect::Trace(b) if b.base == 0));
    assert_eq!(crate::trace::pending(&g), None);
    assert!(cause(&g, TrashToReduce).is_none());
    g.apply(Action::Bid(0)).unwrap();
    let mut g = restore(&g);
    assert!(crate::trace::set_base(&mut g, 0).is_err());
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(g.prompt.unwrap().source, outer);
    assert!(matches!(g.prompt.unwrap().effect, Effect::Trace(b) if b.base == 2));
    assert_eq!(g.runner.tags, 0);
}

#[test]
fn a_paid_reduction_waits_for_the_nested_trace_to_finish() {
    let mut g = table();
    g.manual_funding = [true; 2];
    g.corp.credits = 5;
    let dish = install(&mut g, "primary_transmission_dish");
    g.piece_mut(dish).unwrap().credits = 1;
    let outer = install(&mut g, "troll");
    let inner = install(&mut g, "eavesdrop");
    let switch = install(&mut g, "flip_switch");
    crate::trace::begin(&mut g, outer, Bid::ABILITY).unwrap();
    g.settle().unwrap();
    // Intervene at the cost checkpoint, before SetTraceBase resolves.
    g.respond(Action::Answer(true)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == switch));
    crate::trace::begin(&mut g, inner, Bid::ABILITY).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, inner);
    assert!(matches!(g.prompt.unwrap().effect, Effect::Trace(b) if b.base == 3));
    g.apply(Action::Bid(2)).unwrap();
    let mut g = restore(&g);
    assert!(g.prompt.is_none() && g.funding.is_some());
    assert_eq!(crate::trace::pending(&g), None);
    assert!(cause(&g, TrashToReduce).is_none());
    assert!(crate::trace::set_base(&mut g, 0).is_err());
    g.apply(Action::Funding(1)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.piece(dish).unwrap().credits, 0);
    assert_eq!(g.corp.credits, 4);
    g.apply(Action::Bid(5)).unwrap();
    assert_eq!(g.prompt.unwrap().source, outer);
    assert!(matches!(g.prompt.unwrap().effect, Effect::Trace(b) if b.base == 0));
    assert_eq!((g.runner.credits, g.runner.tags), (7, 0));
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    assert!(g.prompt.is_none());
    assert_eq!((g.corp.credits, g.runner.credits, g.runner.tags), (4, 7, 0));
}

#[test]
fn an_empty_trace_group_does_not_admit_a_later_installation_on_restore() {
    let mut g = table();
    let trace = install(&mut g, "troll");
    crate::trace::begin(&mut g, trace, Bid::ABILITY).unwrap();
    let later = install(&mut g, "flip_switch");
    let g = restore(&g);
    assert!(!g.matches_trigger(g.piece(later).unwrap(), crate::Event::BeforeTrace));
    assert!(copies(&g, later).next().is_none());
}

#[test]
fn temporary_blanking_retires_only_the_original_trace_opportunities() {
    for lost in [1, 2, 3] {
        let mut g = table();
        let outer = install(&mut g, "troll");
        let inner = install(&mut g, "eavesdrop");
        let a = install(&mut g, "flip_switch");
        let b = install(&mut g, "flip_switch");
        crate::trace::begin(&mut g, outer, Bid::ABILITY).unwrap();
        // Isolate a checkpoint while the original ability is still waiting.
        // The same installations can earn new opportunities on a later trace.
        for (bit, uid) in [(1, a), (2, b)] {
            if lost & bit != 0 {
                g.runner_state.muted.push((uid, g.serial));
            }
        }
        g.retire_blanked_observers();
        g.runner_state.muted.clear();
        crate::trace::begin(&mut g, inner, Bid::ABILITY).unwrap();
        g.settle().unwrap();
        assert_eq!(
            g.actions(),
            [Action::Select(a), Action::Select(b), Action::Answer(false)]
        );
        for mut g in [restore(&g), g] {
            g.apply(Action::Answer(false)).unwrap();
            assert_eq!(g.prompt.unwrap().source, inner);
            g.apply(Action::Bid(0)).unwrap();
            g.apply(Action::Bid(0)).unwrap();
            if lost == 3 {
                assert_eq!(g.prompt.unwrap().source, outer);
                assert!(matches!(g.prompt.unwrap().effect, Effect::Trace(b) if b.base == 2));
                continue;
            }
            let (retired, other) = if lost == 1 { (a, b) } else { (b, a) };
            assert_eq!(g.prompt.unwrap().source, other);
            assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
            assert_eq!(
                crate::view::view(&g, Corp, &g.actions())["actions"],
                serde_json::json!([])
            );
            let mut decline = restore(&g);
            decline.apply(Action::Answer(false)).unwrap();
            assert!(matches!(decline.prompt.unwrap().effect, Effect::Trace(b) if b.base == 2));
            g.apply(Action::Answer(true)).unwrap();
            assert!(g.runner.discard.iter().any(|p| p.uid == other));
            assert!(g.rig.iter().any(|p| p.uid == retired));
            assert_eq!(g.prompt.unwrap().source, outer);
            assert!(matches!(g.prompt.unwrap().effect, Effect::Trace(b) if b.base == 0));
        }
    }
}

#[test]
fn either_copy_can_reduce_the_inner_trace_without_losing_its_sibling() {
    for legacy in [false, true] {
        let mut g = table();
        let outer = install(&mut g, "troll");
        let inner = install(&mut g, "eavesdrop");
        let a = install(&mut g, "flip_switch");
        let b = install(&mut g, "flip_switch");
        crate::trace::begin(&mut g, outer, Bid::ABILITY).unwrap();
        if legacy {
            let Some(Task::RunnerTriggers(group)) = g.queue.pop() else {
                panic!("missing grouped reduction");
            };
            crate::runner::triggers(&mut g, group).unwrap();
        }
        crate::trace::begin(&mut g, inner, Bid::ABILITY).unwrap();
        g.settle().unwrap();
        if legacy {
            let mut old = serde_json::to_value(&g).unwrap();
            for frame in old["queue"]["pending"].as_array_mut().unwrap() {
                if let Some(trace) = frame["task"]
                    .get_mut("TraceBids")
                    .and_then(|v| v.as_object_mut())
                {
                    trace.remove("reducers");
                }
            }
            g = restore(&serde_json::from_value(old).unwrap());
        }
        let later = install(&mut g, "flip_switch");
        g.rig.rotate_right(1);
        for (spent, other) in [(a, b), (b, a)] {
            let mut g = restore(&g);
            assert!(!g.matches_trigger(g.piece(later).unwrap(), crate::Event::BeforeTrace));
            assert!(g.matches_trigger(g.piece(a).unwrap(), crate::Event::BeforeTrace));
            assert_eq!(
                g.actions(),
                [Action::Select(a), Action::Select(b), Action::Answer(false)]
            );
            g.apply(Action::Select(spent)).unwrap();
            // Reinstall the same physical copy before the outer group resumes.
            let mut card = g.take(spent).unwrap();
            card.faceup = true;
            g.rig.push(card);
            g.apply(Action::Bid(0)).unwrap();
            let mut g = restore(&g);
            g.apply(Action::Bid(0)).unwrap();
            let mut g = restore(&g);
            assert_eq!(g.prompt.unwrap().source, other);
            assert_eq!(cause(&g, TrashToReduce).unwrap().uid, outer);
            assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
            g.apply(Action::Answer(true)).unwrap();
            assert!(matches!(g.prompt.unwrap().effect, Effect::Trace(b) if b.base == 0));
            assert!(g.runner.discard.iter().any(|p| p.uid == other));
            for uid in [spent, later] {
                assert!(g.rig.iter().any(|p| p.uid == uid));
            }
        }
    }
}

#[test]
fn an_expanded_pre_bid_income_observer_still_requires_its_source() {
    let mut g = table();
    let outer = install(&mut g, "troll");
    let tap = install(&mut g, "power_tap");
    crate::trace::begin(&mut g, outer, Bid::ABILITY).unwrap();
    let Some(Task::RunnerTriggers(group)) = g.queue.pop() else {
        panic!("missing pre-bid income");
    };
    crate::runner::triggers(&mut g, group).unwrap();
    g.trash_as_cost(tap).unwrap();
    let mut g = restore(&g);
    g.settle().unwrap();
    assert_eq!(g.runner.credits, 12);
    assert_eq!(g.prompt.unwrap().source, outer);
}

#[test]
fn a_saved_expanded_interrupt_cannot_offer_the_card_spent_on_a_nested_trace() {
    for source in ["flip_switch", "disrupter"] {
        let mut g = table();
        let outer = install(&mut g, "troll");
        let inner = install(&mut g, "eavesdrop");
        let card = install(&mut g, source);
        crate::trace::begin(&mut g, outer, Bid::ABILITY).unwrap();
        // Older saves expanded the sole observer before a sibling
        // could start another trace. Recreate that suspended callback.
        let Some(Task::RunnerTriggers(group)) = g.queue.pop() else {
            panic!("missing waiting interrupt");
        };
        crate::runner::triggers(&mut g, group).unwrap();
        crate::trace::begin(&mut g, inner, Bid::ABILITY).unwrap();
        g.settle().unwrap();
        let mut g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert!(g.runner.discard.iter().any(|p| p.uid == card));
        assert!(matches!(g.prompt.unwrap().effect, Effect::Trace(b) if b.base == 0));
        g.apply(Action::Bid(0)).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Bid(0)).unwrap();
        assert_eq!(g.prompt.unwrap().source, outer);
        assert!(matches!(g.prompt.unwrap().effect, Effect::Trace(b) if b.base == 2));
    }
}

#[test]
fn a_paid_inner_trace_seals_the_outer_interrupt_even_when_runner_bids_first() {
    for runner_first in [false, true] {
        let mut g = table();
        let outer = install(&mut g, "troll");
        let inner = install(&mut g, "eavesdrop");
        let switch = install(&mut g, "flip_switch");
        crate::trace::begin(&mut g, outer, Bid::ABILITY).unwrap();
        // The Runner's debit can suspend either a completed contest
        // or a reversed trace still awaiting the Corp's bid.
        g.queue.push(Task::TraceBids {
            source: inner,
            reducers: None,
            bid: Bid {
                base: 3,
                runner_first,
                runner: Some(1),
                corp: (!runner_first).then_some(0),
                ..Bid::ABILITY
            },
        });
        let mut g = restore(&g);
        assert_eq!(crate::trace::pending(&g), None);
        assert!(cause(&g, TrashToReduce).is_none());
        offer(&mut g, switch, TrashToReduce).unwrap();
        assert!(g.prompt.is_none());
        assert!(crate::trace::set_base(&mut g, 0).is_err());
        g.queue.pop();
        assert_eq!(cause(&g, TrashToReduce).unwrap().uid, outer);
        assert_eq!(crate::trace::pending(&g), Some(2));
        assert!(g.rig.iter().any(|p| p.uid == switch));
    }
}
