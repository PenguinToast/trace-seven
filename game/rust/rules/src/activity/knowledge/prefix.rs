//! Private information retained across decisions and synthetic deals.
//! Source scenarios in tests/ai/neuralStack.test.ts.
use crate::{
    Game,
    Side::{Corp, Runner},
    id,
    test_support::{restore, table},
};

fn preview() -> Game {
    let mut g = table();
    g.runner.deck[0].id = id("swift").unwrap();
    g.runner.deck[1].id = id("cleaver").unwrap();
    g.look_at_top(Runner, Runner, 2, false);
    g
}

#[test]
fn a_private_look_survives_restore_advances_on_draw_and_expires_after_shuffle() {
    let g = preview();
    let seat = g.observe(Runner, &g.actions()).unwrap();
    assert_eq!(
        seat.stack.top,
        [id("swift").unwrap(), id("cleaver").unwrap()]
    );
    assert!(g.observe(Corp, &[]).is_err());
    let mut other = g.clone();
    other.side = Corp;
    assert!(other.observe(Corp, &[]).unwrap().stack.top.is_empty());
    let mut after = restore(&g);
    assert_eq!(after.observe(Runner, &[]).unwrap().stack, seat.stack);
    after.draw(Runner, 1).unwrap();
    let second = after.observe(Runner, &[]).unwrap().stack;
    assert_eq!(second.top, [id("cleaver").unwrap()]);
    assert_eq!(seat.stack.top.len(), 2);
    after.shuffle(Runner);
    let cleared = after.observe(Runner, &[]).unwrap().stack;
    assert_eq!(cleared.cursor, second.cursor + 1);
    assert!(cleared.top.is_empty());
    assert_eq!(cleared, restore(&after).observe(Runner, &[]).unwrap().stack);
}

#[test]
fn ordered_public_prefixes_exclude_tutor_results_and_reveals_from_grip() {
    let mut g = table();
    let first = g.runner.deck[0].id;
    g.reveal_one(Corp, g.runner.hand[0].id, Some(crate::Location::Hand));
    g.reveal_one(Runner, first, Some(crate::Location::Deck));
    for seat in [Corp, Runner] {
        assert!(g.runner_state.stack.for_seat(seat).top.is_empty());
    }
    g.reveal_top(Corp, Runner, 1);
    for seat in [Corp, Runner] {
        assert_eq!(g.runner_state.stack.for_seat(seat).top, [first]);
    }
    g.look_at_top(Runner, Runner, 2, false);
    g.reveal_top_cards(Runner, Runner, 1, true);
    assert_eq!(g.runner_state.stack.for_seat(Corp).top, [first]);
    assert_eq!(g.runner_state.stack.for_seat(Runner).top.len(), 2);
}

#[test]
fn same_size_reorders_expire_knowledge_even_for_two_identical_cards() {
    let mut g = table();
    g.look_at_top(Runner, Runner, 2, false);
    let view = g.observe(Runner, &[]).unwrap();
    assert_eq!(view.stack.top, [id("sure_gamble").unwrap(); 2]);
    let mut restored = restore(&g);
    restored.reorder_deck(Runner).rotate_left(1);
    let changed = restored.observe(Runner, &[]).unwrap();
    assert!(changed.stack.top.is_empty());
    assert_eq!(changed.runner.deck, view.runner.deck);
    assert_ne!(changed.stack.cursor, view.stack.cursor);
    assert!(restored.runner_state.stack.for_seat(Corp).top.is_empty());
}

#[test]
fn crossing_a_shuffle_boundary_cannot_resurrect_an_old_look_or_another_seats_knowledge() {
    let mut g = preview();
    g.look_at_top(Runner, Corp, 2, false);
    let prior = g.observe(Runner, &[]).unwrap();
    g.looks.iter_mut().for_each(Vec::clear);
    for _ in 0..24 {
        g.reveal_one(Runner, g.runner.hand[0].id, Some(crate::Location::Hand));
    }
    let silent = g.observe(Runner, &[]).unwrap();
    assert_eq!(silent.stack, prior.stack);
    assert_eq!(silent.hq_changes, prior.hq_changes);
    g.shuffle(Corp);
    for _ in 0..24 {
        g.shuffle(Runner);
    }
    let now = restore(&g).observe(Runner, &[]).unwrap();
    assert!(now.stack.top.is_empty());
    assert_ne!(prior.corp_shuffles, now.corp_shuffles);
    assert_eq!(prior.corp.deck, now.corp.deck);
    assert_eq!(prior.runner.deck, now.runner.deck);
}

#[test]
fn a_synthetic_branch_binds_prefix_to_seat_size_and_dealt_prints() {
    let root = preview();
    let known = root.observe(Runner, &[]).unwrap();
    let mut g = table();
    assert!(g.seed_stack(&known).is_err());
    for (p, &id) in g.runner.deck.iter_mut().zip(&known.stack.top) {
        p.id = id;
    }
    g.side = Corp;
    assert!(g.seed_stack(&known).is_err());
    g.side = Runner;
    let tail = g.runner.deck.pop().unwrap();
    assert!(g.seed_stack(&known).is_err());
    g.runner.deck.push(tail);
    g.seed_stack(&known).unwrap();
    let branch = g.observe(Runner, &[]).unwrap();
    assert_eq!(branch.stack.top, known.stack.top);
    assert_ne!(branch.stack.cursor, known.stack.cursor);
    assert!(g.runner_state.stack.for_seat(Corp).top.is_empty());
    g.draw(Runner, 1).unwrap();
    assert_eq!(
        g.observe(Runner, &[]).unwrap().stack.top,
        [id("cleaver").unwrap()]
    );
    assert_eq!(root.observe(Runner, &[]).unwrap().stack, known.stack);
}
