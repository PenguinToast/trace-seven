use crate::{
    Action, Game, Phase,
    Side::{Corp, Runner},
    Uid, id, runner,
    test_support::{install, restore, table},
};

fn blank(g: &mut Game, target: Uid) {
    let source = install(g, "dr_lovegood");
    g.phase = Phase::Runner;
    g.runner_pending = Some(runner::Pending::BoardTarget { source, paid: None });
    g.apply(Action::Runner(runner::Choice::Pick(target)))
        .unwrap();
    assert!(g.suppressed(target));
}

#[test]
fn hush_changes_both_the_install_quote_and_the_copy_that_can_pay_for_it() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 0;
    let guard = install(&mut g, "architect");
    g.corp.hand[0].id = id("palisade").unwrap();
    let uid = g.corp.hand[0].uid;
    let offer = |g: &Game| {
        g.actions().into_iter().find(|a| {
        matches!(a, Action::Install {uid: u, server: Some(s), ..} if *u == uid && s == "hq")
    })
    };
    assert!(offer(&g).is_none());
    let hush = install(&mut g, "hush");
    g.piece_mut(hush).unwrap().host = Some(guard);
    let install = offer(&g).unwrap();
    assert!(!g.runner_trash_blocked(g.piece(guard).unwrap()));
    let mut restored = restore(&g);
    restored.trash(hush).unwrap();
    restored.settle().unwrap();
    assert!(offer(&restored).is_none());
    assert!(
        restored
            .apply_install_plan(install.clone(), vec![guard])
            .is_err()
    );
    assert_eq!(restored.corp.clicks, 3);
    for planned in [false, true] {
        let mut branch = restore(&g);
        if planned {
            branch
                .apply_install_plan(install.clone(), vec![guard])
                .unwrap();
        } else {
            branch.apply(install.clone()).unwrap();
            branch = restore(&branch);
            branch.apply(Action::Select(guard)).unwrap();
        }
        assert_eq!(branch.corp.credits, 0);
        assert_eq!(branch.corp.clicks, 2);
        assert_eq!(branch.server("hq").unwrap().ice[0].uid, uid);
        assert!(branch.corp.discard.iter().any(|p| p.uid == guard));
        assert!(branch.runner.discard.iter().any(|p| p.uid == hush));
    }
}

#[test]
fn a_blanked_resource_keeps_its_type_but_loses_its_trash_restriction() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 2;
    g.runner.tags = 1;
    let target = install(&mut g, "jarogniew_mercs");
    g.piece_mut(target).unwrap().power = 4;
    let other = install(&mut g, "daily_casts");
    g.piece_mut(other).unwrap().credits = 8;
    let malia = install(&mut g, "malia_z0l0k4");
    let trash = Action::trash(target);
    assert!(!g.actions().contains(&trash));
    g.rez_marks.push((malia, target));
    let mut branch = restore(&g);
    assert!(branch.actions().contains(&trash));
    branch.apply(trash.clone()).unwrap();
    assert_eq!((branch.corp.clicks, branch.corp.credits), (2, 0));
    assert!(branch.runner.discard.iter().any(|p| p.uid == target));
    assert!(branch.rig.iter().any(|p| p.uid == other));
    g.piece_mut(malia).unwrap().rezzed = false;
    assert!(!g.actions().contains(&trash));
}

#[test]
fn a_programs_printed_memory_survives_blanking_but_its_counter_modifier_does_not() {
    let mut g = table();
    let p = install(&mut g, "puffer");
    let printed = g.piece(p).unwrap().id.card().memory.unwrap_or_default();
    g.piece_mut(p).unwrap().power = 2;
    assert_eq!(runner::memory(&g), printed + 2);
    blank(&mut g, p);
    let mut g = restore(&g);
    assert_eq!(runner::memory(&g), printed);
    assert_eq!(g.piece(p).unwrap().power, 2);
    let view = g.observe(Runner, &g.actions()).unwrap();
    assert_eq!(view.unused_memory(), i64::from(4 - printed));
    g.serial += 1;
    assert_eq!(runner::memory(&g), printed + 2);
}

#[test]
fn a_blanked_hosted_program_stops_granting_subtypes_or_silencing_its_host() {
    for (name, subtype) in [("egret", true), ("hush", false)] {
        let mut g = table();
        let ice = install(&mut g, "architect");
        let p = install(&mut g, name);
        g.piece_mut(p).unwrap().host = Some(ice);
        let enabled = |g: &Game| {
            if subtype {
                g.ice_has_type(g.piece(ice).unwrap(), "barrier")
            } else {
                g.suppressed(ice)
            }
        };
        assert!(enabled(&g));
        blank(&mut g, p);
        assert!(!enabled(&g));
        assert!(g.ice_has_type(g.piece(ice).unwrap(), "sentry"));
        g.serial += 1;
        assert!(enabled(&g));
    }
}

#[test]
fn blanking_disables_both_a_trash_replacement_and_a_reaction_to_uninstall() {
    for card in ["harbinger", "nanuq"] {
        for muted in [false, true] {
            let mut g = table();
            let uid = install(&mut g, card);
            if muted {
                blank(&mut g, uid);
            }
            g.trash(uid).unwrap();
            g.settle().unwrap();
            assert_eq!(g.runner.discard.iter().any(|p| p.uid == uid), muted);
            assert_eq!(
                g.runner.removed.iter().any(|p| p.uid == uid),
                !muted && card == "nanuq"
            );
            assert_eq!(
                g.rig.iter().any(|p| p.uid == uid && !p.faceup),
                !muted && card == "harbinger"
            );
        }
    }
}

#[test]
fn suppressing_a_mirror_precedes_subtype_grants() {
    let mut g = table();
    let mirror = install(&mut g, "mother_goddess");
    install(&mut g, "ice_wall");
    let barrier = |g: &Game| g.ice_has_type(g.piece(mirror).unwrap(), "barrier");
    assert!(barrier(&g));
    let hush = install(&mut g, "hush");
    g.piece_mut(hush).unwrap().host = Some(mirror);
    assert!(!barrier(&g));
    blank(&mut g, hush);
    assert!(barrier(&g));
}

#[test]
fn a_departure_reacts_in_its_new_zone_and_never_follows_a_later_move() {
    for record in [true, false] {
        let mut g = table();
        let uid = install(&mut g, "nanuq");
        if record {
            g.begin_recording();
        }
        assert!(g.return_to_stack(uid, false).unwrap());
        assert_eq!(g.runner.deck[0].uid, uid);
        assert!(g.runner.removed.is_empty());
        for mut copy in [g.clone(), restore(&g)] {
            let mut moved = copy.clone();
            moved.draw(Runner, 1).unwrap();
            moved.settle().unwrap();
            assert!(moved.runner.hand.iter().any(|p| p.uid == uid));
            assert!(moved.runner.removed.is_empty());
            copy.settle().unwrap();
            copy.settle().unwrap();
            assert_eq!(copy.runner.removed.len(), 1);
            assert_eq!(copy.runner.removed[0].uid, uid);
            assert!(!copy.runner.deck.iter().any(|p| p.uid == uid));
        }
    }
}

#[test]
fn the_runner_orders_uninstall_with_other_trash_observers_after_reopen() {
    for smart in [false, true] {
        let mut g = table();
        g.manual_windows = [!smart; 2];
        let chip = install(&mut g, "q_coherence_chip");
        let program = install(&mut g, "nanuq");
        g.trash(program).unwrap();
        g.settle().unwrap();
        let order = |uid| Action::Runner(runner::Choice::Order(uid));
        let menu = g.actions();
        assert_eq!(menu.len(), 2, "{menu:?}");
        assert!(menu.contains(&order(chip)));
        assert!(menu.contains(&order(program)));
        assert!(g.runner.discard.iter().any(|p| p.uid == program));
        for first in [chip, program] {
            let mut branch = restore(&g);
            branch.apply(order(first)).unwrap();
            assert_eq!(branch.runner.removed.len(), 1);
            assert_eq!(branch.runner.removed[0].uid, program);
            assert_eq!(branch.runner.discard.len(), 1);
            assert_eq!(branch.runner.discard[0].uid, chip);
            assert_eq!(branch.side, Runner);
            assert_eq!(branch.runner.clicks, 4);
        }
    }
}
