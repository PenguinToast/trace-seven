use super::*;

#[test]
fn an_empty_survey_draws_nothing_and_trashes_the_depleted_resource() {
    // A restored or authored position can have an active copy with no counters.
    let mut g = table();
    let uid = install(&mut g, "reboot_cartographer");
    let before = (g.runner.credits, g.runner.hand.len(), g.runner.clicks);
    let mut g = restore(&g);
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.runner.credits, before.0 + 6);
    assert_eq!(g.runner.hand.len(), before.1);
    assert_eq!(g.runner.clicks, before.2 - 3);
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
}

#[test]
fn accepting_a_counter_price_locks_the_price_after_spending_the_last_virus() {
    for funds in [0, 2] {
        let mut g = table();
        let target = install(&mut g, "ice_wall");
        g.piece_mut(target).unwrap().virus = 1;
        g.runner.credits = funds;
        let tool = play(&mut g, "reboot_p3tri");
        let skip = Action::Runner(Choice::Pass);
        assert_eq!(g.actions().contains(&skip), funds == 2);

        let mut paid = restore(&g);
        assert!(paid.runner.hand.iter().any(|p| p.uid == tool));
        paid.apply(Action::Runner(Choice::Pick(target))).unwrap();
        assert!(paid.rig.iter().any(|p| p.uid == tool));
        assert!(!paid.runner.hand.iter().any(|p| p.uid == tool));
        assert_eq!(paid.runner.credits, funds);
        assert_eq!(paid.piece(target).unwrap().virus, 0);

        if funds == 2 {
            g.apply(skip).unwrap();
            assert_eq!(g.runner.credits, 0);
            assert_eq!(g.piece(target).unwrap().virus, 1);
        }
    }
}

#[test]
fn trashing_an_installed_chip_as_a_cost_cannot_target_the_departed_copy() {
    let mut g = table();
    let uid = install(&mut g, "reboot_p3tri");
    g.phase = crate::Phase::Response;
    let action = Action::Ability { uid, index: 0 };
    assert!(!g.actions().contains(&action));
    let target = install(&mut g, "ice_wall");
    g.apply(action).unwrap();
    assert_eq!(g.actions(), [Action::Runner(Choice::Pick(target))]);
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Pick(target))).unwrap();
    assert_eq!(g.piece(target).unwrap().virus, 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
}
