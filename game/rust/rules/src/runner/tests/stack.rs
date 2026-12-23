use super::*;

#[test]
fn paid_copy_search_installs_only_the_selected_print_and_can_repeat() {
    let mut g = table();
    let rabbit = id("rabbit_hole").unwrap();
    g.runner.deck[0].id = rabbit;
    g.runner.deck[1].id = id("unity").unwrap();
    let target = g.runner.deck[0].uid;
    let unrelated = g.runner.deck[1].uid;
    play(&mut g, "rabbit_hole");
    let cash = g.runner.credits;
    let clicks = g.runner.clicks;
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
    let mut g = restore(&g);
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Pick(unrelated)))
    );
    g.apply(Action::Runner(Choice::Pick(target))).unwrap();
    assert_eq!(g.runner.clicks, clicks);
    assert_eq!(g.runner.credits, cash - rabbit.card().cost.unwrap());
    assert_eq!(g.rig.iter().filter(|p| p.id == rabbit).count(), 2);
    g.apply(Action::Runner(Choice::Confirm(false))).unwrap();
    assert!(g.runner_pending.is_none());
}

#[test]
fn first_install_can_move_multiple_physical_copies_without_a_trash_trigger() {
    let mut g = table();
    install(&mut g, "paige_piper");
    let print = id("unity").unwrap();
    for p in &mut g.runner.deck[..2] {
        p.id = print;
    }
    let size = g.runner.deck.len();
    play(&mut g, "unity");
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Amount(2))).unwrap();
    assert_eq!(g.runner.deck.len(), size - 2);
    assert_eq!(g.runner.discard.iter().filter(|p| p.id == print).count(), 2);
    advance(&mut g);
    play(&mut g, "rabbit_hole");
    assert_eq!(
        g.actions(),
        [
            Action::Runner(Choice::Confirm(true)),
            Action::Runner(Choice::Confirm(false))
        ]
    );
    g.apply(Action::Runner(Choice::Confirm(false))).unwrap();
    assert!(g.runner_pending.is_none());
}
