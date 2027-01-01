//! tests/engine/iceNestedRecovery.test.ts
use super::*;

// iceNestedRecovery:19
#[test]
fn separate_access_and_steal_costs_resume_at_each_nested_decision() {
    let mut g = table();
    g.corp.identity.id = crate::id("gagarin_deep_space_expanding_the_horizon").unwrap();
    let agenda = put(&mut g, "bellona", "new");
    rez(&mut g, "otoroshi", "rd");
    g.runner.credits = 6;
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| targets(&g.actions()).contains(&agenda),
        |_, _| None,
    );
    pick_one(&mut g, agenda);
    g.apply(Action::CorpChoice(Order::Amount(3))).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.credits, 6);
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.runner.credits, 6);
    let run = decline.run.as_ref().unwrap();
    assert_eq!(run.run_effects().actual_accesses, 0);
    assert_eq!(run.phase, Window::Movement);
    let mut paid = restore(&g);
    paid.apply(Action::Answer(true)).unwrap();
    assert_eq!(paid.runner.credits, 5);
    assert_eq!(paid.run.as_ref().unwrap().run_effects().actual_accesses, 1);
    for steal in [false, true] {
        let mut resumed = restore(&paid);
        resumed
            .apply(Action::Encounter(if steal {
                Choice::Steal
            } else {
                Choice::Leave
            }))
            .unwrap();
        assert_eq!(resumed.runner.credits, if steal { 0 } else { 5 });
        assert_eq!(has(&resumed.runner.scored, agenda), steal);
        let run = resumed.run.as_ref().unwrap();
        assert_eq!(run.run_effects().actual_accesses, 1);
        assert_eq!(run.phase, Window::Movement);
    }
}

// iceNestedRecovery:52
#[test]
fn mycoweb_can_recurse_as_a_sentry_but_not_as_its_own_code_gate() {
    let mut g = table();
    let ice = rez(&mut g, "mycoweb", "rd");
    let host = put(&mut g, "chromatophores", "");
    assert_eq!(piece(&g, host).host, Some(ice));
    rez(&mut g, "hunter", "hq");
    let wall = put(&mut g, "ice_wall", "archives");
    g.begin_recording();
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| targets(&g.actions()).contains(&ice),
        |_, a| decline(a),
    );
    pick_one(&mut g, ice);
    choose(&mut g, |a| pick_sub(std::slice::from_ref(a), 2).is_some());
    let mut fired = vec![];
    let collect = |g: &Game, out: &mut Vec<_>| {
        out.extend(g.activity().events.iter().filter_map(|e| match e.fact {
            crate::Occurrence::Fired { index, copied, .. } => Some((index, copied)),
            _ => None,
        }));
    };
    let resume = |g: &Game, out: &mut Vec<_>| {
        collect(g, out);
        let mut next = restore(g);
        next.begin_recording();
        next
    };
    let mut g = resume(&g, &mut fired);
    pick_one(&mut g, ice);
    let mut g = resume(&g, &mut fired);
    choose(&mut g, |a| pick_sub(std::slice::from_ref(a), 1).is_some());
    let mut g = resume(&g, &mut fired);
    let credits = g.corp.credits;
    pick_one(&mut g, wall);
    assert!(piece(&g, wall).rezzed);
    assert_eq!(g.corp.credits, credits);
    assert_eq!(g.run.as_ref().unwrap().phase, Window::Movement);
    collect(&g, &mut fired);
    assert_eq!(
        fired,
        [
            (0, false),
            (1, false),
            (2, false),
            (2, true),
            (1, true),
            (3, false)
        ]
    );
}
