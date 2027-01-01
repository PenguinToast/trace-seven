//! tests/engine/rebootBreakers.test.ts. Use one live row plus granted
//! subroutines to reproduce the tests' synthetic three- and five-row ice.
use super::*;

fn fixture(program: &str, kind: &str, n: usize) -> (Game, Uid, Uid) {
    let (mut g, ice) = setup("mother_goddess", 0);
    let breaker = put(&mut g, program, "");
    for _ in 1..n {
        run::grant(&mut g, ice, crate::id("sub_boost").unwrap()).unwrap();
    }
    let base = strength(&g, ice).unwrap();
    let r = g.run.as_mut().unwrap();
    r.run_effects_mut().run_types = vec![(ice, kind.into())];
    r.run_effects_mut().ice_strength = vec![(ice, -base)];
    g.runner.credits = 10;
    assert_eq!(r.subs.len(), n);
    (g, breaker, ice)
}

fn single(g: &mut Game, uid: Uid) {
    choose(
        g,
        |a| matches!(a,Action::Encounter(Choice::Break{uid:p,..}|Choice::Interface(p))if *p==uid),
    );
    play(g, |_, _| None);
}

// rebootBreakers:25
#[test]
fn sniper_requires_an_actual_run_event() {
    let (mut g, p, _) = fixture("reboot_sniper", "sentry", 3);
    assert_eq!(strength(&g, p), Some(2));
    for (print, n) in [("sure_gamble", 2), ("stimhack", 5)] {
        let source = add(&mut g, print);
        g.run.as_mut().unwrap().source = Some(source);
        assert_eq!(strength(&g, p), Some(n));
    }
}

// rebootBreakers:34
#[test]
fn walrus_has_two_power_breaks_and_a_separate_paid_barrier_break() {
    let (mut g, p, ice) = fixture("reboot_walrus", "ap", 5);
    for kind in ["ap", "destroyer"] {
        g.run.as_mut().unwrap().run_effects_mut().run_types = vec![(ice, kind.into())];
        ability(&mut g, p);
        play(&mut g, |_, _| None);
    }
    assert_eq!(piece(&g, p).power, 0);
    assert!(!g.actions().contains(&Action::Ability { uid: p, index: 0 }));
    assert_eq!(g.runner.credits, 10);
    g.run.as_mut().unwrap().run_effects_mut().run_types = vec![(ice, "barrier".into())];
    single(&mut g, p);
    assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
    assert_eq!(g.runner.credits, 7);
}

// rebootBreakers:54
#[test]
fn successful_run_penalty_is_once_per_used_copy_and_not_per_activation() {
    for (print, kind, fee, loss) in [
        ("reboot_gemon", "barrier", 0, 2),
        ("reboot_maron", "code gate", 1, 3),
        ("reboot_lamis", "sentry", 1, 2),
    ] {
        let (mut g, p, _) = fixture(print, kind, 3);
        put(&mut g, print, "");
        single(&mut g, p);
        single(&mut g, p);
        let remaining = 10 - 2 * fee;
        assert_eq!(g.runner.credits, remaining);
        for success in [false, true] {
            let mut branch = restore(&g);
            branch.run.as_mut().unwrap().successful = success;
            run::finish(&mut branch).unwrap();
            branch.settle().unwrap();
            drive(&mut branch, |g| g.run.is_none(), |_, _| None);
            assert_eq!(
                branch.runner.credits,
                remaining - if success { loss } else { 0 },
                "{print}"
            );
        }
    }
}

// rebootBreakers:68
#[test]
fn trailblazer_commits_each_central_and_one_shared_remote_slot_until_reinstalled() {
    let mut g = table();
    let p = put(&mut g, "reboot_trailblazer", "");
    let here = rez(&mut g, "rototurret", "new");
    let there = rez(&mut g, "rototurret", "new");
    let hq = rez(&mut g, "rototurret", "hq");
    let pump = Action::Encounter(Choice::Pump {
        uid: p,
        cost: 1,
        amount: 1,
    });
    for ice in [here, hq] {
        encounter(&mut g, ice);
        g.apply(pump.clone()).unwrap();
        assert!(full(&g, p).is_some());
        assert!(g.actions().contains(&pump));
        g.run = None;
    }
    encounter(&mut g, there);
    assert!(!g.actions().contains(&pump));
    assert!(full(&g, p).is_none());
    g.return_to_hand(p).unwrap();
    runner::install_free(&mut g, p).unwrap();
    play(&mut g, |_, _| None);
    assert!(g.actions().contains(&pump));
}

// rebootBreakers:103
#[test]
fn spite_makes_a_paid_virus_mark_sufficient_to_break_until_purge() {
    for (print, kind, cost) in [
        ("reboot_dvesha", "barrier", 3),
        ("reboot_moha", "code gate", 2),
        ("reboot_raga", "sentry", 4),
    ] {
        let (mut g, p, ice) = fixture(print, kind, 3);
        put(&mut g, "reboot_spite", "");
        let target = strength(&g, p).unwrap() + 1;
        g.run.as_mut().unwrap().run_effects_mut().ice_strength[0].1 += target;
        assert!(full(&g, p).is_none());
        g.begin_recording();
        ability(&mut g, p);
        assert_eq!(piece(&g, ice).virus, 1);
        let placements: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match e.fact {
                crate::Occurrence::Counter {
                    card,
                    kind: crate::CounterKind::Virus,
                    delta,
                    remaining,
                    ..
                } => Some((card.uid, delta, remaining, e.origin.cause.source()?.uid)),
                _ => None,
            })
            .collect();
        assert_eq!(placements, [(ice, 1, 1, p)]);
        assert_eq!(strength(&g, ice), strength(&g, p));
        single(&mut g, p);
        assert!(g.run.as_ref().unwrap().subs.iter().any(|s| s.by == Some(p)));
        assert_eq!(g.runner.credits, 10 - cost);
        let balance = g.corp.credits;
        g.purge().unwrap();
        play(&mut g, |_, _| None);
        assert_eq!(g.corp.credits, balance - 1);
        assert!(full(&g, p).is_none());
    }
}

// rebootBreakers:121
#[test]
fn only_the_corp_can_trash_vipaka_and_a_later_score_can_reinstall_it() {
    let mut g = table();
    let p = put(&mut g, "reboot_raga", "");
    let uid = put(&mut g, "reboot_vipaka", "");
    assert_eq!(strength(&g, p), Some(1));
    let trash = Action::Ability { uid, index: 0 };
    assert!(!g.actions().contains(&trash));
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
    let clicks = g.corp.clicks;
    g.apply(trash).unwrap();
    assert_eq!(g.corp.clicks, clicks - 1);
    assert_eq!(strength(&g, p), Some(0));
    for accept in [false, true] {
        let agenda = put(&mut g, "project_atlas", "new");
        g.award(agenda, Corp).unwrap();
        play(&mut g, |_, a| {
            let answer = Action::Runner(runner::Choice::Confirm(accept));
            a.contains(&answer).then_some(answer)
        });
        assert_eq!(has(&g.rig, uid), accept);
        assert_eq!(has(&g.runner.discard, uid), !accept);
    }
    assert_eq!(strength(&g, p), Some(1));
}

fn install(g: &Game, card: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..}if *uid==card))
}

// rebootBreakers:139,159
#[test]
fn p3tri_honors_the_saved_counter_choice_and_can_restore_the_virus_by_trashing_itself() {
    for credits in [0, 2, 6] {
        let mut g = table();
        let ice = rez(&mut g, "wall_of_static", "rd");
        let card = add(&mut g, "reboot_p3tri");
        drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
        g.runner.credits = credits;
        if credits == 0 {
            assert!(install(&g, card).is_none());
        }
        g.piece_mut(ice).unwrap().virus = 1;
        g.apply(install(&g, card).unwrap()).unwrap();
        let spend = pick(&g.actions(), ice).unwrap();
        if credits == 2 {
            let mut skip = g.clone();
            skip.apply(Action::Runner(runner::Choice::Pass)).unwrap();
            assert_eq!(skip.runner.credits, 0);
            assert_eq!(piece(&skip, ice).virus, 1);
        }
        let mut g = restore(&g);
        g.apply(spend).unwrap();
        assert_eq!(g.runner.credits, credits);
        assert_eq!(piece(&g, ice).virus, 0);
        assert!(has(&g.rig, card));
        drive(
            &mut g,
            |g| {
                g.actions().contains(&Action::Ability {
                    uid: card,
                    index: 0,
                })
            },
            |_, _| None,
        );
        ability(&mut g, card);
        pick_one(&mut g, ice);
        assert!(has(&g.runner.discard, card));
        assert_eq!(piece(&g, ice).virus, 1);
    }
}
