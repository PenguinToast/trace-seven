use super::*;
use crate::{
    Side::Runner,
    test_support::{install, restore, table},
    view::view,
};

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
    assert!(!g.has_schedule());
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
    assert!(resumed.has_schedule());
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
    assert!(!stopped.has_schedule());
    assert_eq!(stopped.actions(), resumed.actions());
    stopped.apply(Action::Answer(false)).unwrap();
    assert_eq!(stopped.trigger_order(), &[a, b, last]);

    let before = resumed.corp.credits;
    resumed.apply(Action::Answer(false)).unwrap();
    assert_eq!(resumed.corp.credits, before + 9);
    assert!(!resumed.has_schedule());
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
    assert!(!g.has_schedule());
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
    assert!(!g.has_schedule());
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
