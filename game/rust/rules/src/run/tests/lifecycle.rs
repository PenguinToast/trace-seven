use super::*;
use crate::runner;

fn step(g: &mut Game, action: Action, reopen: bool) {
    assert!(
        g.actions().contains(&action),
        "{action:?} in {:?}",
        g.actions()
    );
    g.apply(action).unwrap();
    if reopen {
        *g = restore(g);
    }
}

fn break_wall(uid: Uid) -> Action {
    Encounter(Choice::FullBreak {
        uid,
        cost: 1,
        boost: 0,
    })
}

#[test]
fn checkpoint_credit_survives_a_new_row_and_a_parked_parent() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let program = install(&mut g, "corroder");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(break_wall(program)).unwrap();
    let installed = g.piece(program).unwrap().installation_id();
    let mut saved = serde_json::to_value(g.run.as_ref().unwrap()).unwrap();
    assert_eq!(saved["full_break_triggered"], true);
    saved["full_break_credit"] = serde_json::json!({"By":{"installation":installed}});
    g.run = Some(serde_json::from_value(saved).unwrap());
    let mut g = restore(&g);
    grants::add_prefix(&mut g, ice, id("marker").unwrap()).unwrap();
    assert!(g.run.as_ref().unwrap().subs.iter().any(|row| !row.broken));
    let class = trace7_cards::Class::Barrier;
    assert!(g.fully_broken_by(program, class));
    let parent = active(&g).unwrap().encounter_owner();
    forced::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert!(g.has_encounter_terms());
    assert!(!g.fully_broken_by(program, class));
    for _ in 0..12 {
        if parent.is_current(&g) {
            break;
        }
        if g.actions().contains(&break_wall(program)) {
            g.apply(break_wall(program)).unwrap();
        } else {
            g.apply(Continue).unwrap();
        }
    }
    assert!(parent.is_current(&g));
    assert!(restore(&g).fully_broken_by(program, class));
}

#[test]
fn gauntlet_counts_each_fully_broken_hq_installation_even_when_never_passed_after_breaking() {
    for reopen in [false, true] {
        // Konjin has no printed rows. A forced encounter can break the
        // bypassed HQ wall, a different server's wall, or neither.
        for (bypass, force, expected) in [
            (false, None, 3),
            (true, None, 2),
            (true, Some("rd"), 2),
            (true, Some("hq"), 3),
        ] {
            let mut g = table();
            let konjin = install(&mut g, "konjin");
            let hq = install(&mut g, "ice_wall");
            let rd = install(&mut g, "ice_wall");
            let wall = g.server_mut("hq").unwrap().ice.pop().unwrap();
            g.server_mut("rd").unwrap().ice.push(wall);
            let target = force.map(|server| if server == "hq" { hq } else { rd });
            install(&mut g, "the_gauntlet");
            let program = install(&mut g, "corroder");
            if bypass {
                g.runner.hand[0].id = id("inside_job").unwrap();
                let uid = g.runner.hand[0].uid;
                step(&mut g, Action::Play { uid, cost: 2 }, reopen);
                step(
                    &mut g,
                    Action::Runner(runner::Choice::Run("hq".into())),
                    reopen,
                );
            } else {
                step(&mut g, Action::Run("hq".into()), reopen);
            }
            let mut leaves = 0;
            let mut breaks = 0;
            let mut selected = None;
            for _ in 0..80 {
                let Some(run) = &g.run else { break };
                let menu = g.actions();
                let action = if menu.contains(&Action::Bid(0)) {
                    Action::Bid(if target.is_some() && g.side == Runner {
                        1
                    } else {
                        0
                    })
                } else if let Some(uid) = target.filter(|uid| menu.contains(&Action::Select(*uid)))
                {
                    assert!(selected.replace(uid).is_none());
                    Action::Select(uid)
                } else if menu.contains(&break_wall(program)) {
                    breaks += 1;
                    break_wall(program)
                } else if menu.contains(&Encounter(Choice::Leave)) {
                    assert_eq!(run.passed, 2);
                    assert_eq!(run.last_encountered, Some(target.unwrap_or(konjin)));
                    assert!(run.fully_broke(konjin));
                    assert_eq!(run.fully_broke(hq), !bypass || target == Some(hq));
                    assert_eq!(run.fully_broke(rd), target == Some(rd));
                    leaves += 1;
                    Encounter(Choice::Leave)
                } else {
                    Continue
                };
                step(&mut g, action, reopen);
            }
            assert!(g.run.is_none());
            assert_eq!(selected, target);
            assert_eq!(breaks, usize::from(!bypass || target.is_some()));
            assert_eq!(leaves, expected, "{bypass} {force:?} {reopen}");
        }
    }
}

#[test]
fn same_ice_returns_to_its_own_breaker_after_a_nested_encounter() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let outer = install(&mut g, "corroder");
    let inner = install(&mut g, "corroder");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert!(!g.has_encounter_terms());
    g.apply(break_wall(outer)).unwrap();
    let parent = active(&g).unwrap().encounter_owner();
    forced::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();
    assert!(!g.fully_broken_this_encounter());
    assert!(restore(&g).has_encounter_terms());
    g.apply(break_wall(inner)).unwrap();
    for legacy in [false, true] {
        let mut branch = g.clone();
        if legacy {
            for frame in branch.run.as_mut().unwrap().encounter_states_mut() {
                frame.full_break = full_break::FullBreak::Legacy;
            }
            assert!(!branch.has_encounter_terms());
        }
        let mut branch = restore(&branch);
        assert!(branch.has_encounter_terms());
        let class = trace7_cards::Class::Barrier;
        assert!(branch.fully_broken_by(inner, class));
        assert!(!branch.fully_broken_by(outer, class));
        for _ in 0..8 {
            if parent.is_current(&branch) {
                break;
            }
            branch.apply(Continue).unwrap();
        }
        let mut branch = restore(&branch);
        assert!(parent.is_current(&branch));
        assert!(branch.fully_broken_by(outer, class));
        assert!(!branch.fully_broken_by(inner, class));
        assert_eq!(branch.runner.credits, 10);
        pass(&mut branch, Window::JackOut);
        branch.apply(Encounter(Choice::JackOut)).unwrap();
        assert!(branch.run.is_none());
        assert!(!branch.has_encounter_terms());
    }
}

#[test]
fn returning_to_the_outer_encounter_preserves_its_pass_and_both_full_breaks() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    let outer = install(&mut g, "ice_wall");
    let program = install(&mut g, "corroder");
    install(&mut g, "sipa");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(break_wall(program)).unwrap();
    let parent = active(&g).unwrap().encounter_owner();
    forced::encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    g.apply(break_wall(program)).unwrap();
    for legacy in [false, true] {
        let mut branch = g.clone();
        if legacy {
            // Older saves only wrote the set at pass. Both frames still
            // explicitly say that their full-break events have occurred.
            branch.run.as_mut().unwrap().broken_ice.clear();
        }
        let mut branch = restore(&branch);
        let r = active(&branch).unwrap();
        assert!(r.fully_broke(outer) && r.fully_broke(inner));
        for _ in 0..8 {
            if parent.is_current(&branch) {
                break;
            }
            branch.apply(Continue).unwrap();
        }
        let r = active(&branch).unwrap();
        assert_eq!(r.ice, Some(outer));
        assert_eq!(r.last_encountered, Some(inner));
        assert_eq!(r.passed, 0);
        pass(&mut branch, Window::Movement);
        let mut branch = restore(&branch);
        branch
            .apply(Action::Runner(runner::Choice::Pick(inner)))
            .unwrap();
        assert_eq!(branch.server("hq").unwrap().ice[0].uid, outer);
        let r = active(&branch).unwrap();
        assert_eq!(r.passed, 1);
        assert!(r.has_passed_ice(outer) && !r.has_passed_ice(inner));
        assert!(r.fully_broke(inner) && r.fully_broke(outer));
    }
}

#[test]
fn repeated_forced_encounters_follow_the_installation_until_departure_or_run_end() {
    let mut g = table();
    let wall = install(&mut g, "ice_wall");
    let program = install(&mut g, "corroder");
    install(&mut g, "the_gauntlet");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    for _ in 0..2 {
        forced::encounter_ice(&mut g, wall).unwrap();
        g.settle().unwrap();
        g.apply(break_wall(program)).unwrap();
        pass(&mut g, Window::ApproachIce);
        g = restore(&g);
        let run = active(&g).unwrap();
        assert_eq!(run.broken_ice, [InstallationRef::bind(wall)]);
        assert_eq!(run.passed, 0);
    }
    assert_eq!(g.runner.credits, 10);
    g.derez(wall).unwrap();
    g.settle().unwrap();
    for reinstall in [false, true] {
        let mut branch = restore(&g);
        if reinstall {
            branch.trash(wall).unwrap();
            branch.settle().unwrap();
            let piece = branch.corp.discard.pop().unwrap();
            assert_eq!(piece.uid, wall);
            branch.server_mut("hq").unwrap().ice.push(piece);
            branch.run.as_mut().unwrap().installed_ice(wall);
            branch = restore(&branch);
        }
        assert_eq!(active(&branch).unwrap().fully_broke(wall), !reinstall);
        let mut accesses = 0;
        for _ in 0..32 {
            if branch.run.is_none() {
                break;
            }
            if branch.actions().contains(&Encounter(Choice::Leave)) {
                accesses += 1;
                branch.apply(Encounter(Choice::Leave)).unwrap();
            } else {
                branch.apply(Continue).unwrap();
            }
        }
        assert!(branch.run.is_none());
        assert_eq!(accesses, if reinstall { 1 } else { 2 });
        while branch.phase == Phase::Response {
            branch.apply(Continue).unwrap();
        }
        branch.apply(Action::Run("hq".into())).unwrap();
        assert!(!active(&branch).unwrap().fully_broke(wall));
    }
}

#[test]
fn a_toll_borrows_its_parent_timing_for_encounter_modifiers() {
    for (window, tags) in [(Window::ApproachIce, 0), (Window::EncounterIce, 1)] {
        let mut g = table();
        g.corp.identity.id = id("acme_consulting_the_truth_you_need").unwrap();
        let ice = install(&mut g, "ice_wall");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, window);
        assert_eq!(g.effective_tags(), tags);
        encounter::offer_clicks(&mut g, ice, 1, trace7_cards::ice::Penalty::EndRun).unwrap();
        let mut g = restore(&g);
        assert_eq!(active(&g).unwrap().phase, Window::EncounterToll);
        assert_eq!(g.effective_tags(), tags);
        g.apply(Encounter(Choice::Spend(1))).unwrap();
        assert_eq!(active(&g).unwrap().phase, window);
        assert_eq!(g.effective_tags(), tags);
    }
}
