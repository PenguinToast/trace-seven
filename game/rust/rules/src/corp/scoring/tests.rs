use crate::{
    Action, Game, Phase,
    Side::{self, Corp, Runner},
    Uid, id,
    test_support::{install, restore, table},
    view::view,
};

fn steal(g: &mut Game, archives: bool) -> Uid {
    let mut p = g.corp.deck.pop().unwrap();
    p.id = id("project_vacheron").unwrap();
    let uid = p.uid;
    if archives {
        g.corp.discard.push(p);
    } else {
        g.corp.deck.insert(0, p);
    }
    g.steal(uid).unwrap();
    g.settle().unwrap();
    uid
}

fn start(g: &mut Game, side: Side) {
    g.begin_turn(side).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
}

#[test]
fn archives_and_corp_scores_are_immediate_but_rd_waits_four_runner_turns() {
    let mut g = table();
    g.runner.points = g.goal - 3;
    let mut archives = g.clone();
    steal(&mut archives, true);
    assert_eq!(archives.winner, Some(Runner));
    assert_eq!(archives.runner.scored[0].agenda, 0);

    let mut scored = g.clone();
    let id = install(&mut scored, "project_vacheron");
    scored.piece_mut(id).unwrap().advancement = 5;
    scored.active = Corp;
    scored.side = Corp;
    scored.phase = Phase::Response;
    scored.apply(Action::Score(id)).unwrap();
    assert_eq!(scored.corp.points, 3);
    assert_eq!(scored.corp.scored[0].agenda, 0);

    let uid = steal(&mut g, false);
    assert!(g.stolen_this_turn);
    for viewer in [Corp, Runner] {
        let board = view(&g, viewer, &[]);
        assert_eq!(board["runner"]["scored"][0]["scoreEffect"], true);
        assert_eq!(board["runner"]["scored"][0]["counters"]["agenda"], 4);
    }
    for n in (1..=4).rev() {
        start(&mut g, Corp);
        assert_eq!(g.piece(uid).unwrap().agenda, n);
        assert_eq!(g.runner.points, g.goal - 3);
        assert!(g.winner.is_none());
        start(&mut g, Runner);
        assert_eq!(g.piece(uid).unwrap().agenda, n - 1);
    }
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.runner.points, g.goal);
}

#[test]
fn moving_between_scores_preserves_the_counters_and_reapplies_the_entry_effect() {
    let mut g = table();
    let uid = steal(&mut g, false);
    let card = g.runner.scored.pop().unwrap();
    g.enter_score_area(card, Corp, false).unwrap();
    start(&mut g, Runner);
    assert_eq!(g.corp.points, 3);
    assert_eq!(g.piece(uid).unwrap().agenda, 4);
    let card = g.corp.scored.pop().unwrap();
    g.corp.points -= card.score_points(Corp).unwrap();
    g.enter_score_area(card, Runner, false).unwrap();
    assert_eq!(g.runner.points, 0);
    assert_eq!(g.piece(uid).unwrap().agenda, 8);
}

#[test]
fn final_counter_needs_corp_order_after_runner_income_and_can_end_the_queue() {
    let mut g = table();
    g.manual_windows = [false; 2];
    g.runner.points = g.goal - 3;
    let a = steal(&mut g, false);
    let b = steal(&mut g, false);
    // Both non-winning countdowns can be resolved automatically.
    start(&mut g, Runner);
    assert_eq!(g.piece(a).unwrap().agenda, 3);
    assert_eq!(g.piece(b).unwrap().agenda, 3);
    g.piece_mut(a).unwrap().agenda = 1;
    install(&mut g, "data_folding");
    let credits = g.runner.credits;
    start(&mut g, Runner);
    assert_eq!(g.runner.credits, credits + 1);
    assert_eq!(g.side, Corp);
    assert_eq!(g.trigger_order(), &[a, b]);
    let mut other = restore(&g);
    other.apply(Action::Select(b)).unwrap();
    assert_eq!(other.piece(b).unwrap().agenda, 2);
    assert_eq!(other.winner, Some(Runner));
    g.apply(Action::Select(a)).unwrap();
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.piece(b).unwrap().agenda, 3);
}
