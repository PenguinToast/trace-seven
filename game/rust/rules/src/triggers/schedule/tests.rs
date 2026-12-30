use super::*;
use crate::{
    Side::Runner,
    runner,
    test_support::{install, restore, table},
    view::view,
};

mod reactions;

fn start(g: &mut Game, owner: Side) {
    g.begin_turn(owner).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
}

fn campaigns() -> (Game, [Uid; 4]) {
    let mut g = table();
    let payouts = [9, 6, 3].map(|n| {
        let id = install(&mut g, "nico_campaign");
        g.piece_mut(id).unwrap().credits = n;
        id
    });
    let trap = install(&mut g, "clearinghouse");
    g.piece_mut(trap).unwrap().advancement = 1;
    start(&mut g, Corp);
    let [a, b, c] = payouts;
    (g, [a, b, c, trap])
}

#[test]
fn quoted_income_is_atomic_and_leaves_final_installments_for_manual_choice() {
    let (mut g, [a, b, last, trap]) = campaigns();
    let pre = serde_json::to_value(&g).unwrap();
    for invalid in [[a, last], [a, trap], [a, a]] {
        assert!(
            g.apply_order(&invalid.map(Action::Select), TriggerPlan::Collect)
                .is_err()
        );
        assert_eq!(serde_json::to_value(&g).unwrap(), pre);
    }
    let mut exhausted = g.clone();
    exhausted.generation = u64::MAX;
    let before = serde_json::to_value(&exhausted).unwrap();
    assert_eq!(
        exhausted
            .apply_order(&[b, a].map(Action::Select), TriggerPlan::Collect)
            .unwrap_err(),
        "Decision limit"
    );
    assert_eq!(serde_json::to_value(&exhausted).unwrap(), before);

    let money = g.corp.credits;
    g.apply_order(&[b, a].map(Action::Select), TriggerPlan::Collect)
        .unwrap();
    assert_eq!(g.corp.credits, money + 6);
    assert_eq!(g.trigger_order(), &[last, trap]);
    assert!(!g.requires_schedule_reader());
    assert_eq!(
        g.history(Corp)
            .unwrap()
            .resolved
            .iter()
            .map(|s| s.uid)
            .collect::<Vec<_>>(),
        [b, a]
    );
}

#[test]
fn a_breach_stops_grouped_income_without_moving_the_suspended_caller() {
    let (mut g, [a, b, last, trap]) = campaigns();
    g.corp.hand.truncate(1);
    g.corp.hand[0].id = crate::id("offworld_office").unwrap();
    let agenda = g.corp.hand[0].uid;
    let before = g.corp.credits;
    let picks = [b, a].map(Action::Select);
    let Batch::Order(plan) = g.order_batch(&picks, TriggerPlan::Collect).unwrap() else {
        panic!("missing income order");
    };
    let suffix = plan.last_income().unwrap();
    g.schedule(plan).unwrap();
    g.advance(picks[0].clone()).unwrap();

    // Isolate a fresh question between the first choice and its settlement.
    // The child cannot intervene in the caller's pending bad publicity or
    // cancel its order. The original shortcut still expires at the question.
    g.queue.push(Task::GainBadPublicity(1));
    let (slot, _) = g.stack_order().unwrap();
    let caller = g.boundary();
    crate::run::access_random_hq(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.accessed_card(), Some(agenda));
    assert!(g.pending_bad_publicity_mut().is_none());
    assert!(g.cancel_scheduled_order(slot).is_err());
    assert!(g.stop_income_at(suffix));
    assert!(!g.stop_income_at(suffix));
    assert!(g.requires_schedule_reader());
    assert!(g.queued_order(Corp).is_none());
    assert!(matches!(g.queue.get(slot), Some(Task::Scheduled(plan)) if plan.is_empty()));
    assert_eq!(g.boundary(), caller);
    for mut branch in [restore(&g), g] {
        assert!(branch.requires_schedule_reader());
        assert!(branch.queued_order(Corp).is_none());
        assert!(
            !branch
                .current_instructions()
                .any(|(_, task)| matches!(task, Task::Scheduled(_)))
        );
        branch
            .apply(Action::Encounter(crate::run::Choice::Steal))
            .unwrap();
        assert_eq!(branch.runner.scored[0].uid, agenda);
        assert!(branch.run.is_none());
        assert!(!branch.requires_schedule_reader());
        assert_eq!(branch.bad_pub, 1);
        assert_eq!(branch.corp.credits, before + 3);
        assert_eq!(branch.trigger_order(), &[a, last, trap]);
    }
}

#[test]
fn pause_cancel_and_resume_an_order_over_an_optional_question_after_restore() {
    let (mut g, [a, b, last, trap]) = campaigns();
    for invalid in [vec![trap, a, b], vec![trap, a, b, b]] {
        let plan = invalid.into_iter().map(Action::Select).collect::<Vec<_>>();
        assert!(g.apply_order(&plan, TriggerPlan::Order).is_err());
        assert_eq!(g.trigger_order(), &[a, b, last, trap]);
    }
    g.apply_order(&[trap, b, last, a].map(Action::Select), TriggerPlan::Order)
        .unwrap();
    let mut resumed = restore(&g);
    assert!(resumed.requires_schedule_reader());
    let v = view(&resumed, Corp, &resumed.actions());
    assert_eq!(v["reaction"]["queued"][0]["uid"], resumed.uid(b));
    assert!(
        view(&resumed, Runner, &[])["reaction"]
            .get("queued")
            .is_none()
    );
    assert!(resumed.cancel_order(Runner).is_err());
    let mut stopped = resumed.clone();
    stopped.cancel_order(Corp).unwrap();
    assert!(!stopped.requires_schedule_reader());
    assert_eq!(stopped.actions(), resumed.actions());
    stopped.apply(Action::Answer(false)).unwrap();
    assert_eq!(stopped.trigger_order(), &[a, b, last]);

    let before = resumed.corp.credits;
    resumed.apply(Action::Answer(false)).unwrap();
    assert_eq!(resumed.corp.credits, before + 9);
    assert!(!resumed.requires_schedule_reader());
    assert_eq!(
        resumed
            .history(Corp)
            .unwrap()
            .resolved
            .iter()
            .map(|s| s.uid)
            .collect::<Vec<_>>(),
        [trap, b, last, a]
    );
}

#[test]
fn losing_a_later_source_cancels_the_entire_order_before_another_payout() {
    let (mut g, [a, b, last, trap]) = campaigns();
    let before = g.corp.credits;
    g.apply_order(&[trap, b, last, a].map(Action::Select), TriggerPlan::Order)
        .unwrap();
    g.piece_mut(a).unwrap().rezzed = false;
    assert!(g.queued_order(Corp).is_none());
    let generation = g.generation;
    assert!(g.cancel_order(Corp).is_err());
    assert_eq!(g.generation, generation);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.trigger_order(), &[b, last]);
    assert_eq!(g.corp.credits, before);
    assert!(!g.requires_schedule_reader());
}

#[test]
fn an_empty_campaign_still_resolves_its_last_installment_in_the_owners_order() {
    for (side, print, payout) in [(Corp, "nico_campaign", 3), (Runner, "daily_casts", 2)] {
        let mut g = table();
        let empty = install(&mut g, print);
        let funded = install(&mut g, print);
        g.piece_mut(funded).unwrap().credits = 6;
        let before = g.player(side).credits;
        let hand = g.corp.hand.len();
        start(&mut g, side);
        let mut g = restore(&g);
        let menu = g.actions();
        let choices = [empty, funded].map(|uid| {
            if side == Corp {
                Action::Select(uid)
            } else {
                Action::Runner(runner::Choice::Order(uid))
            }
        });
        assert!(choices.iter().all(|action| menu.contains(action)));
        let owner = view(&g, side, &menu);
        let order = owner["reaction"]["order"]["cards"].as_array().unwrap();
        assert!(order.iter().any(|uid| *uid == g.uid(empty)));
        assert!(
            view(&g, side.other(), &[])["reaction"]
                .get("order")
                .is_none()
        );
        g.apply_order(&choices, TriggerPlan::Order).unwrap();
        assert!(g.player(side).discard.iter().any(|p| p.uid == empty));
        assert_eq!(g.player(side).credits, before + payout);
        assert_eq!(g.piece(funded).unwrap().credits, 6 - payout);
        // Nico draws on trash, then the Corp takes the mandatory draw.
        assert_eq!(g.corp.hand.len(), hand + if side == Corp { 2 } else { 0 });
    }
}

#[test]
fn runner_plans_use_physical_copies_even_if_smart_would_finish_in_rig_order() {
    let mut g = table();
    let [a, b, c] = [8, 6, 4].map(|credits| {
        let uid = install(&mut g, "daily_casts");
        g.piece_mut(uid).unwrap().credits = credits;
        uid
    });
    start(&mut g, Runner);
    g.manual_windows[Runner as usize] = false;
    let picks = [b, c, a].map(|uid| Action::Runner(runner::Choice::Order(uid)));
    let before = g.runner.credits;
    g.apply_order(&picks, TriggerPlan::Order).unwrap();
    assert!(!g.requires_schedule_reader());
    assert_eq!(g.runner.credits, before + 6);
    assert_eq!(
        g.history(Runner)
            .unwrap()
            .resolved
            .iter()
            .map(|s| s.uid)
            .collect::<Vec<_>>(),
        [b, c, a]
    );
}

#[test]
fn a_split_turn_start_schedule_identifies_each_part_across_a_nested_deposit() {
    for side in [Corp, Runner] {
        let mut g = table();
        let (fund, payout) = if side == Corp {
            (
                install(&mut g, "c_i_fund"),
                install(&mut g, "nico_campaign"),
            )
        } else {
            (
                install(&mut g, "algo_trading"),
                install(&mut g, "daily_casts"),
            )
        };
        g.corp.credits = 5;
        g.runner.credits = 5;
        g.piece_mut(fund).unwrap().credits = 3;
        g.piece_mut(payout).unwrap().credits = 6;
        start(&mut g, side);

        let menu = g.actions();
        let part = |event| {
            menu.iter()
                .find(|a| {
                    g.order_binding(a)
                        .is_some_and(|(_, uid, e)| uid == fund && e == Some(event))
                })
                .cloned()
                .unwrap()
        };
        let deposit = part(Event::FundDeposit);
        let interest = part(Event::FundInterest);
        let income = if side == Corp {
            Action::Select(payout)
        } else {
            Action::Runner(runner::Choice::Order(payout))
        };
        let ambiguous = if side == Corp {
            Action::Select(fund)
        } else {
            Action::Runner(runner::Choice::Order(fund))
        };
        assert!(!menu.contains(&ambiguous));
        assert_ne!(deposit, interest);

        // Resolving one part must not transform its sibling into a new
        // answer or let the consumed identity alias that remaining part.
        let mut manual = restore(&g);
        manual.apply(interest.clone()).unwrap();
        let mut manual = restore(&manual);
        assert!(manual.actions().contains(&deposit));
        assert!(!manual.actions().contains(&ambiguous));
        assert!(manual.apply(interest.clone()).is_err());
        manual.apply(deposit.clone()).unwrap();
        assert!(manual.actions().contains(&Action::Deposit(3)));
        // The two parts of one fund keep their own visible rank, even
        // when the player gets the same legal menu in a different order.
        let ordered = [deposit.clone(), income.clone(), interest.clone()];
        let before = view(&g, side, &ordered);
        let reverse = view(
            &g,
            side,
            &[interest.clone(), income.clone(), deposit.clone()],
        );
        assert_eq!(before["actions"][0]["triggerPart"], 0);
        assert_eq!(before["actions"][2]["triggerPart"], 1);
        assert!(before["actions"][1]["triggerPart"].is_null());
        assert_eq!(before["actions"][0], reverse["actions"][2]);
        assert_eq!(before["actions"][2], reverse["actions"][0]);
        assert_eq!(before["reaction"], reverse["reaction"]);
        let ready = view(&g, side, &[income.clone(), interest.clone()]);
        let flipped = view(&g, side, &[interest.clone(), income.clone()]);
        assert_eq!(ready["reaction"], flipped["reaction"]);
        assert_eq!(ready["actions"][1]["triggerPart"], 0);
        assert_eq!(
            ready["reaction"]["order"]["cards"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let peer = view(&g, side.other(), &ordered);
        assert_eq!(peer["actions"], serde_json::json!([]));
        assert!(peer["reaction"]["order"].is_null());
        let review = &before["reaction"]["order"];
        assert_eq!(review["previous"], false);
        assert_eq!(review["cards"].as_array().unwrap().len(), 3);
        assert_eq!(
            review["cards"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| **v == g.uid(fund))
                .count(),
            2
        );
        assert!(
            g.apply_order(
                &[deposit.clone(), income.clone(), deposit.clone()],
                TriggerPlan::Order
            )
            .is_err()
        );
        assert!(
            g.apply_order(std::slice::from_ref(&interest), TriggerPlan::Collect)
                .is_err()
        );

        // The first queued fund occurrence is interest even though deposit is
        // still first on the two-option menu left by the payout.
        let mut early = g.clone();
        early
            .apply_order(
                &[income.clone(), interest.clone(), deposit.clone()],
                TriggerPlan::Order,
            )
            .unwrap();
        early.apply(Action::Deposit(3)).unwrap();
        assert_eq!(early.piece(fund).unwrap().credits, 6);
        assert!(!early.requires_schedule_reader());

        let before = g.player(side).credits;
        g.apply_order(&[deposit, income, interest], TriggerPlan::Order)
            .unwrap();
        let mut g = restore(&g);
        let private = view(&g, side, &g.actions());
        assert_eq!(private["reaction"]["queued"][0]["uid"], g.uid(payout));
        assert_eq!(private["reaction"]["queued"][1]["uid"], g.uid(fund));
        assert!(
            view(&g, side.other(), &[])["reaction"]
                .get("queued")
                .is_none()
        );
        g.apply(Action::Deposit(3)).unwrap();
        assert_eq!(g.piece(fund).unwrap().credits, 8);
        assert_eq!(
            g.player(side).credits,
            before - 3 + if side == Corp { 3 } else { 2 }
        );
        assert!(!g.requires_schedule_reader());
        // A turn with repeated handles must not train a UID-only preference.
        g.serial += 1;
        assert!(g.previous_order(side).is_empty());
    }
}
