use super::*;

fn pick(uid: Uid) -> Action {
    Action::Runner(runner::Choice::Pick(uid))
}

#[test]
fn paying_for_a_program_install_filters_the_grip_and_charges_once() {
    for (print, fee) in [("savoir_faire", 2), ("reboot_savoir_faire", 1)] {
        let mut g = table();
        let uid = install(&mut g, print);
        g.runner.hand[0].id = id("corroder").unwrap();
        let incoming = g.runner.hand[0].uid;
        let price = g.runner.hand[0].id.card().cost.unwrap();
        let event = g.runner.hand[1].uid;
        g.phase = Phase::Response;
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.runner.credits, 12 - fee);
        assert!(!g.actions().contains(&pick(event)));
        g.apply(pick(incoming)).unwrap();
        // Explicit timing reviews the existing program before committing its price.
        assert_eq!(g.runner.credits, 12 - fee);
        g.apply(Action::Runner(runner::Choice::Keep)).unwrap();
        assert_eq!(g.runner.credits, 12 - fee - price);
        assert_eq!(g.runner.clicks, 4);
        assert_eq!(g.piece(uid).unwrap().used, Some(g.serial));
        assert!(g.rig.iter().any(|p| p.uid == incoming));
    }
}

#[test]
fn a_temporary_subtype_ends_after_a_run_at_a_different_server() {
    let mut g = table();
    let uid = install(&mut g, "paintbrush");
    let ice = install(&mut g, "ice_wall");
    let hidden = install(&mut g, "ice_wall");
    g.piece_mut(hidden).unwrap().rezzed = false;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert!(!g.actions().contains(&pick(hidden)));
    g.apply(pick(ice)).unwrap();
    let mut g = restore(&g);
    assert_eq!(
        g.actions(),
        ["sentry", "code gate", "barrier"].map(runner::subtype_choice)
    );
    assert!(g.apply(runner::subtype_choice("psi")).is_err());
    g.apply(runner::subtype_choice("sentry")).unwrap();
    let mut g = restore(&g);
    assert!(g.ice_has_type(g.piece(ice).unwrap(), "sentry"));
    g.phase = Phase::Action;
    g.apply(Action::Run("rd".into())).unwrap();
    crate::run::events::finish(&mut g).unwrap();
    assert!(!g.ice_has_type(g.piece(ice).unwrap(), "sentry"));
}

#[test]
fn a_paid_click_leaves_a_liability_on_the_installed_copy_until_turn_end() {
    let mut g = table();
    let program = install(&mut g, "algernon");
    g.trigger(program, crate::Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!((g.runner.credits, g.runner.clicks), (10, 5));
    let mut g = restore(&g);
    runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == program));
}

#[test]
fn a_knight_must_skip_the_neighbour_and_cannot_break_other_ice() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    let middle = install(&mut g, "ice_wall");
    let outer = install(&mut g, "ice_wall");
    let knight = install(&mut g, "knight");
    g.piece_mut(knight).unwrap().host = Some(inner);
    g.apply(Action::Ability {
        uid: knight,
        index: 0,
    })
    .unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&pick(inner)));
    assert!(!g.actions().contains(&pick(middle)));
    g.apply(pick(outer)).unwrap();
    assert_eq!(g.piece(knight).unwrap().host, Some(outer));
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
    encounter(&mut g, "hq");
    assert!(full(&g, knight).is_some());
    g.piece_mut(knight).unwrap().host = Some(inner);
    assert!(full(&g, knight).is_none());
}

#[test]
fn an_install_reaction_moves_the_new_piece_without_another_click() {
    let mut g = table();
    let host = install(&mut g, "enigma");
    let other = install(&mut g, "enigma");
    install(&mut g, "deep_red");
    let program = &mut g.runner.hand[0];
    program.id = id("bishop").unwrap();
    let uid = program.uid;
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid:x,..} if *x==uid))
        .unwrap();
    g.apply(action).unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&Action::Runner(runner::Choice::Pass)));
    g.apply(pick(host)).unwrap();
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(runner::memory(&g), 0);
    assert_eq!(
        strength(&g, other).unwrap() - strength(&g, host).unwrap(),
        2
    );
}

#[test]
fn reallocating_type_specific_memory_releases_ordinary_slots() {
    let mut g = table();
    let hardware = install(&mut g, "memstrips");
    let first = install(&mut g, "datasucker");
    for print in ["datasucker", "datasucker", "datasucker", "corroder"] {
        install(&mut g, print);
    }
    assert_eq!(runner::memory(&g), 2);
    assert_eq!(runner::unused_memory(&g), 2);
    g.trash(first).unwrap();
    assert_eq!(runner::memory(&g), 1);
    g.trash(hardware).unwrap();
    assert_eq!(runner::memory(&g), 4);
}

#[test]
fn purging_without_virus_counters_removes_the_fresh_install_scoring_embargo() {
    for (print, removed) in [("clot", false), ("reboot_clot", true)] {
        let mut g = table();
        let card = install(&mut g, print);
        let agenda = install(&mut g, "offworld_office");
        assert_eq!(g.score_restriction(g.piece(agenda).unwrap()), None);
        g.piece_mut(agenda).unwrap().installed = g.serial;
        assert_eq!(
            g.score_restriction(g.piece(agenda).unwrap()),
            Some("Installed this turn.")
        );
        assert!(g.has_purge_effect());
        g.purge().unwrap();
        g.settle().unwrap();
        let pile = if removed {
            &g.runner.removed
        } else {
            &g.runner.discard
        };
        assert!(pile.iter().any(|p| p.uid == card));
        assert_eq!(g.score_restriction(g.piece(agenda).unwrap()), None);
    }
}

#[test]
fn targeting_a_server_does_not_let_the_breaker_work_on_a_different_server() {
    let mut g = table();
    install(&mut g, "enigma");
    let program = install(&mut g, "cyber_cypher");
    g.trigger(program, crate::Event::Installed).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Assign(Some("rd".into()))))
        .unwrap();
    encounter(&mut g, "hq");
    assert!(g.program_restriction(g.piece(program).unwrap()).is_some());
    assert!(full(&g, program).is_none());
}

#[test]
fn an_encounter_payment_adds_a_type_only_to_the_current_ice() {
    let mut g = table();
    let first = install(&mut g, "ice_wall");
    let outer = install(&mut g, "ice_wall");
    let program = install(&mut g, "engolo");
    encounter(&mut g, "hq");
    let mut g = restore(&g);
    let funds = g.runner.credits;
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.credits, funds - 2);
    assert!(g.ice_has_type(g.piece(outer).unwrap(), "code gate"));
    assert!(!g.ice_has_type(g.piece(first).unwrap(), "code gate"));
    assert!(full(&g, program).is_some());
}

#[test]
fn a_redirect_changes_success_and_access_but_not_the_initial_run() {
    let mut g = table();
    let program = install(&mut g, "sneakdoor_beta");
    g.apply(Action::Ability {
        uid: program,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.run.as_ref().unwrap().server, "archives");
    let mut g = restore(&g);
    pass(&mut g, Window::Access);
    assert_eq!(g.run.as_ref().unwrap().server, "hq");
    assert_eq!(g.this_turn.ran.servers(), ["archives"]);
    assert_eq!(g.this_turn.breached, ["hq"]);
}
