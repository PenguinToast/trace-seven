//! Tyr's Hand interrupts an announced break after its activation is paid.
use super::plans::broken;
use super::*;
use crate::Occurrence;
use crate::corp_extra::orders::Choice::Amount;

fn prevent(g: &mut Game) {
    assert_eq!(g.side, Corp);
    g.apply(Action::CorpChoice(Amount(0))).unwrap();
}

fn announce(g: &mut Game, source: Uid, rows: Vec<usize>, planned: bool) {
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Break { uid, .. }) if *uid == source))
        .unwrap_or_else(|| panic!("Missing break for {source} in {:?}", g.actions()));
    if planned {
        let ice = active(g).unwrap().ice.unwrap();
        g.apply_break(action, &g.uid(ice), rows).unwrap();
    } else {
        g.apply(action).unwrap();
        assert!(g.has_bound_break());
        for row in rows {
            g.apply(Encounter(Choice::Sub(row))).unwrap();
        }
        if g.actions().contains(&Encounter(Choice::Done)) {
            g.apply(Encounter(Choice::Done)).unwrap();
        }
    }
}

#[test]
fn a_prevented_click_stays_spent_but_leaves_the_first_weak_break_available() {
    let mut g = table();
    let ice = install(&mut g, "zed_1_0");
    install(&mut g, "tyrs_hand");
    install(&mut g, "the_tungsten_tailor");
    encounter(&mut g, "hq");
    assert_eq!(strength(&g, ice), Some(0));
    let click = Encounter(Choice::ClickBreak(1));
    g.apply_break(click.clone(), &g.uid(ice), vec![0]).unwrap();
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(broken(&declined), [0]);
    assert_eq!((declined.runner.clicks, declined.runner.credits), (2, 13));

    let mut g = restore(&g);
    g.begin_recording();
    prevent(&mut g);
    assert_eq!((g.runner.clicks, g.runner.credits), (2, 12));
    assert!(broken(&g).is_empty());
    assert!(active(&g).unwrap().run_effects().clicks_to_break);
    assert!(!active(&g).unwrap().allowances.activated);
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::Broken { .. }))
    );
    let mut g = restore(&g);
    for row in [0, 1] {
        g.apply_break(click.clone(), &g.uid(ice), vec![row])
            .unwrap();
        assert_eq!(g.runner.credits, 13);
    }
    assert_eq!(g.runner.clicks, 0);
}

#[test]
fn umbrella_offers_one_draw_each_only_if_a_row_survives_prevention() {
    let mut g = table();
    let ice = install(&mut g, "viktor_1_0");
    install(&mut g, "tyrs_hand");
    let trojan = install(&mut g, "botulus");
    g.piece_mut(trojan).unwrap().host = Some(ice);
    let umbrella = install(&mut g, "umbrella");
    encounter(&mut g, "hq");
    for planned in [false, true] {
        for pair in [false, true] {
            let mut branch = g.clone();
            branch.begin_recording();
            let rows = if pair { vec![0, 1] } else { vec![0] };
            announce(&mut branch, umbrella, rows, planned);
            let mut branch = restore(&branch);
            branch.begin_recording();
            prevent(&mut branch);
            assert_eq!(branch.runner.credits, 10);
            let reports: Vec<_> = branch
                .activity()
                .events
                .iter()
                .filter_map(|e| match &e.fact {
                    Occurrence::Broken { indices, paid, .. } => Some((indices.as_slice(), *paid)),
                    _ => None,
                })
                .collect();
            if pair {
                assert_eq!(broken(&branch), [1]);
                assert_eq!(reports, [(&[1][..], 2)]);
                let hands = (branch.runner.hand.len(), branch.corp.hand.len());
                branch.apply(Action::Answer(true)).unwrap();
                let mut branch = restore(&branch);
                branch.apply(Action::Answer(true)).unwrap();
                assert_eq!(branch.runner.hand.len(), hands.0 + 1);
                assert_eq!(branch.corp.hand.len(), hands.1 + 1);
                assert!(!branch.actions().contains(&Action::Answer(true)));
            } else {
                assert!(broken(&branch).is_empty());
                assert!(reports.is_empty());
                assert!(!branch.actions().contains(&Action::Answer(true)));
                assert!(full(&branch, umbrella).is_some());
            }
        }
    }
}

#[test]
fn a_paid_instruction_survives_prevention_but_successful_break_reactions_do_not() {
    for print in ["eater", "mayfly", "mongoose", "reboot_lamis", "snowball"] {
        let mut g = table();
        let barrier = print == "snowball";
        install(&mut g, if barrier { "eli_1_0" } else { "zed_1_0" });
        install(&mut g, "tyrs_hand");
        let source = install(&mut g, print);
        encounter(&mut g, "hq");
        if barrier {
            current(&mut g)
                .unwrap()
                .break_history_mut()
                .strengthen(source, 3)
                .unwrap();
        }
        let before = strength(&g, source);
        announce(&mut g, source, vec![0], false);
        let mut g = restore(&g);
        assert!(g.has_bound_break());
        prevent(&mut g);
        let mut g = restore(&g);
        assert!(!g.has_bound_break());
        assert_eq!(g.runner.credits, 11, "{print}");
        assert!(broken(&g).is_empty(), "{print}");
        let r = active(&g).unwrap();
        assert!(!r.run_effects().used_breakers.contains(&source), "{print}");
        assert_eq!(r.break_history().no_access, print == "eater", "{print}");
        assert!(!r.break_history().remembered(source), "{print}");
        assert_eq!(strength(&g, source), before, "{print}");
        if print == "mayfly" {
            pass(&mut g, Window::JackOut);
            g.apply(Encounter(Choice::JackOut)).unwrap();
            assert!(g.runner.discard.iter().any(|p| p.uid == source));
        }
    }
}

#[test]
fn a_new_encounter_cannot_inherit_announced_rows_but_the_run_still_owes_eaters_instruction() {
    let mut g = table();
    install(&mut g, "zed_1_0");
    install(&mut g, "tyrs_hand");
    let source = install(&mut g, "eater");
    encounter(&mut g, "hq");
    announce(&mut g, source, vec![0], true);
    assert!(!active(&g).unwrap().break_history().no_access);

    // Model a fresh encounter with the same physical ice and row IDs.
    let mut later = restore(&g);
    let run = current(&mut later).unwrap();
    run.run_effects_mut().encounters += 1;
    run.encounter_index = run.run_effects().encounters;
    let mut later = restore(&later);
    assert_eq!(later.actions(), [Action::Answer(false)]);
    assert!(later.breaking_card(0).is_none());
    later.apply(Action::Answer(false)).unwrap();
    assert!(broken(&later).is_empty());
    assert!(active(&later).unwrap().break_history().no_access);
    assert_eq!(later.runner.credits, 11);

    // Previous guard saves named only the source, ice and announced rows.
    let task = g
        .queue
        .iter_mut()
        .find(|t| matches!(t, crate::effects::Task::ConfirmBreak { .. }))
        .unwrap();
    let mut saved = serde_json::to_value(&*task).unwrap();
    saved["ConfirmBreak"]
        .as_object_mut()
        .unwrap()
        .remove("resolution")
        .unwrap();
    *task = serde_json::from_value(saved).unwrap();
    assert!(!g.has_bound_break());
    let mut old = restore(&g);
    prevent(&mut old);
    assert!(broken(&old).is_empty());
    assert!(active(&old).unwrap().break_history().no_access);
    assert_eq!(old.runner.credits, 11);
}

#[test]
fn delayed_self_trash_cannot_transfer_to_a_new_installation_while_protection_is_pending() {
    let mut g = table();
    install(&mut g, "zed_1_0");
    install(&mut g, "tyrs_hand");
    let source = install(&mut g, "mayfly");
    encounter(&mut g, "hq");
    announce(&mut g, source, vec![0], false);
    let copy = g.take(source).unwrap();
    g.rig.push(copy);
    let mut g = restore(&g);
    prevent(&mut g);
    pass(&mut g, Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == source));
    assert_eq!(g.runner.credits, 11);
}
