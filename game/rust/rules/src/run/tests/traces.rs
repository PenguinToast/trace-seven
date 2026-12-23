use super::*;

#[test]
fn current_changes_the_bid_order_without_swapping_who_wins_the_trace() {
    let mut g = table();
    let mut current = g.corp.hand.pop().unwrap();
    current.id = id("surveillance_sweep").unwrap();
    g.play_card(current).unwrap();
    g.settle().unwrap();
    let uid = install(&mut g, "searchlight");
    g.piece_mut(uid).unwrap().advancement = 2;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Fire);
    assert_eq!(g.side, Runner);
    g.apply(Action::Bid(2)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Corp);
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(g.runner.tags, 0, "tie goes to the Runner");
    assert_eq!(g.side, Runner);
    g.apply(Action::Bid(2)).unwrap();
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.runner.credits, 8);
}

#[test]
fn encounter_trace_adds_a_live_subroutine_before_the_break_window() {
    let mut g = table();
    install(&mut g, "information_overload");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert!(active(&g).unwrap().subs.is_empty());
    g.apply(Action::Bid(0)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Bid(0)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(active(&g).unwrap().subs.len(), 1);
    current(&mut g).unwrap().subs[0].broken = true;
    g.runner.tags += 1;
    encounter::refresh_rows(&mut g).unwrap();
    assert!(active(&g).unwrap().subs[0].broken);
    assert!(!active(&g).unwrap().subs[1].broken);
}
