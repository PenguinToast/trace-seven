//! Gateway rulings from tests/rulings/rigRulingsGateway.test.ts
use super::*;

#[test]
fn fermenter_cashout_is_a_single_action_without_a_purge_window() {
    ruling!([461], "Fermenter pays without opening a purge window");
    let mut g = table();
    let p = rig(&mut g, "fermenter");
    g.piece_mut(p).unwrap().virus = 3;
    activate(&mut g, p);
    assert!(has(&g.runner.discard, p));
    assert_eq!(g.runner.credits, 36);
    assert!(matches!(g.phase, Phase::Action | Phase::Response));
}

#[test]
fn leech_weakens_an_unrezzed_copy_from_hq() {
    ruling!(
        [463],
        "Leech can weaken an unrezzed ice encountered from HQ (fixture)"
    );
    let mut g = table();
    let p = rig(&mut g, "leech");
    g.piece_mut(p).unwrap().virus = 1;
    let ice = add(&mut g, "palisade");
    approach(&mut g, "hq");
    run::encounter_copy(&mut g, ice).unwrap();
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce) && g.side == Runner,
        |_, _| None,
    );
    assert!(!piece(&g, ice).rezzed);
    let copy = g.run.as_ref().unwrap().ice.unwrap();
    assert_ne!(copy, ice);
    let before = run::strength(&g, copy).unwrap();
    activate(&mut g, p);
    settle(&mut g);
    assert_eq!(run::strength(&g, copy), Some(before - 1));
    assert_eq!(run::strength(&g, ice), Some(before));
}

#[test]
fn replacing_hq_breach_preserves_docklands_until_a_real_breach() {
    ruling!(
        [470],
        "Stargate-like replacement on HQ preserves the Docklands bonus for the next breach (fixture)"
    );
    let mut g = table();
    for _ in 0..2 {
        add(&mut g, "hedge_fund");
    }
    rig(&mut g, "docklands_pass");
    g.begin_recording();
    approach(&mut g, "hq");
    g.run.as_mut().unwrap().prevent_breach = true;
    drive(&mut g, ended, |_, _| None);
    assert_eq!(access_count(&g), 0);
    pass(&mut g);
    approach(&mut g, "hq");
    drive(&mut g, ended, |_, _| None);
    assert_eq!(access_count(&g), 2);
}

#[test]
fn pantograph_install_misses_both_agenda_and_breach_registration() {
    ruling!(
        [485, 486],
        "Pantograph installs too late to change the access count or trigger on this agenda (fixture)"
    );
    // Docklands is a real extra-HQ-access effect, so run HQ for that branch.
    for (print, site) in [("mystic_maemi", "rd"), ("docklands_pass", "hq")] {
        let mut g = table();
        rig(&mut g, "pantograph");
        let tool = add(&mut g, print);
        if site == "rd" {
            g.corp.deck[0].id = id("offworld_office").unwrap();
        } else {
            for _ in 0..2 {
                add(&mut g, "offworld_office");
            }
        }
        g.begin_recording();
        approach(&mut g, site);
        drive(&mut g, ended, |g, m| {
            target(g, m, tool).or_else(|| prefer(m, Answer(true)))
        });
        assert!(has(&g.rig, tool), "{print}");
        assert_eq!(piece(&g, tool).credits, 0);
        assert_eq!(access_count(&g), 1);
    }
}

#[test]
fn conduit_gains_its_optional_virus_only_after_one_access() {
    ruling!([489], "Conduit places its virus after a one-card breach");
    let mut g = table();
    let p = rig(&mut g, "conduit");
    activate(&mut g, p);
    let mut count = None;
    drive(&mut g, done, |g, m| {
        if m.contains(&Answer(true))
            && let Some(r) = g.run.as_ref()
        {
            assert_eq!(r.phase, Window::RunEnd);
            assert_eq!(piece(g, p).virus, 0);
            count = Some(r.actual_accesses);
            return Some(Answer(true));
        }
        None
    });
    assert_eq!(count, Some(1));
    assert_eq!(piece(&g, p).virus, 1);
}

#[test]
fn mayfly_breaks_two_consecutive_ice_and_is_trashed_once() {
    ruling!(
        [497],
        "Mayfly can fully break consecutive ice before being trashed once"
    );
    let mut g = table();
    let p = rig(&mut g, "mayfly");
    rez(&mut g, "palisade", "hq");
    rez(&mut g, "karuna", "hq");
    let mut n = 0;
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| {
        let action = m
            .iter()
            .find(|a| matches!(a,Encounter(Choice::FullBreak{uid,..}) if *uid==p))?;
        n += 1;
        Some(action.clone())
    });
    assert_eq!(n, 2);
    assert!(!g.successful.is_empty());
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [p]
    );
}

#[test]
fn replacing_the_encounter_and_all_inner_ice_never_moves_a_fresh_install_ahead() {
    ruling!(
        [427, 502, 503],
        "Ansel and Drafter cannot move newly installed ice ahead by trashing inward ice and themselves"
    );
    use crate::corp_extra::orders::Choice as Order;
    for print in ["ansel_1_0", "drafter"] {
        let mut g = table();
        let inner = rez(&mut g, "palisade", "hq");
        let ice = rez(&mut g, print, "hq");
        let fresh = discard(&mut g, "karuna");
        approach(&mut g, "hq");
        drive(
            &mut g,
            |g| at(g, Window::Movement) && g.run.as_ref().unwrap().encounters > 0,
            |g, m| {
                assert!(
                    !m.iter()
                        .any(|a| matches!(a,Action::Rez{uid,..} if *uid==fresh)),
                    "{print}"
                );
                if g.phase == Phase::Replace {
                    return target(g, m, inner).or_else(|| target(g, m, ice));
                }
                if print == "drafter" && m.contains(&Action::CorpChoice(Order::Decline)) {
                    return Some(Action::CorpChoice(Order::Decline));
                }
                target(g, m, fresh).or_else(|| prefer(m, Answer(true)))
            },
        );
        let r = g.run.as_ref().unwrap();
        assert!(!r.prevent_steal);
        assert_eq!(r.encounters, 1);
        assert!(
            has(&g.corp.discard, inner) && has(&g.corp.discard, ice),
            "{print}"
        );
        assert!(has(&g.server("hq").unwrap().ice, fresh));
        pass(&mut g);
        assert!(!g.successful.is_empty());
    }
}

#[test]
fn diviner_reads_variable_credit_cost_as_zero_in_grip() {
    ruling!(
        [520],
        "Diviner treats variable cost as zero in the grip (fixture)"
    );
    let mut g = table();
    let ice = rez(&mut g, "diviner", "hq");
    let p = add(&mut g, "brute_force_hack");
    assert_eq!(piece(&g, p).id.card().cost, None);
    encounter(&mut g, ice);
    arrow(&mut g, ice, 0);
    assert!(!ended(&g));
    assert!(g.runner.hand.is_empty());
}

#[test]
fn karuna_jack_out_during_multiaccess_stops_further_access() {
    ruling!(
        [522],
        "A jack out offered by Karunā during access ends a multiaccess (fixture)"
    );
    let mut g = table();
    let ice = rez(&mut g, "karuna", "hq");
    grip(&mut g, 3);
    g.begin_recording();
    approach(&mut g, "rd");
    run::extra_access(&mut g, 2).unwrap();
    drive(&mut g, |g| at(g, Window::Access), |_, _| None);
    assert_eq!(g.run.as_ref().unwrap().total, 3);
    run::encounter_ice(&mut g, ice).unwrap();
    drive(&mut g, ended, |_, m| {
        prefer(m, Encounter(Choice::JackOut)).or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(access_count(&g), 1);
    assert_eq!(g.runner.hand.len(), 1);
}

#[test]
fn only_mandatory_tag_prevention_blocks_funhouse_cost() {
    ruling!(
        [533, 534],
        "Only mandatory tag avoidance blocks the nested cost (fixture)"
    );
    for mandatory in [false, true] {
        let mut g = table();
        rez(&mut g, "funhouse", "hq");
        if mandatory {
            let p = rig(&mut g, "dorm_computer");
            activate(&mut g, p);
        } else {
            rig(&mut g, "forger");
            approach(&mut g, "hq");
        }
        let mut offered = false;
        drive(&mut g, done, |g, m| {
            if at(g, Window::Enter) && m.contains(&Encounter(Choice::TakeTags(1))) {
                offered = true;
                return Some(Encounter(Choice::TakeTags(1)));
            }
            if m.contains(&Encounter(Choice::Pay(4))) {
                return Some(Encounter(Choice::Pay(4)));
            }
            m.iter()
                .find(|a| matches!(a,Action::Run(server)if server=="hq"))
                .cloned()
        });
        assert_eq!(offered, !mandatory);
        assert_eq!(g.successful.is_empty(), mandatory);
        assert_eq!(g.runner.tags, u16::from(!mandatory));
    }
}

#[test]
fn s_dobrado_bypasses_funhouse_without_taking_any_tag() {
    ruling!(
        [582],
        "Bypassing Funhouse prevents its encounter ability (fixture)"
    );
    let mut g = table();
    rez(&mut g, "funhouse", "hq");
    cast(&mut g, "s_dobrado");
    pass(&mut g);
    assert!(!g.successful.is_empty());
    assert_eq!(g.runner.tags, 0);
}

#[test]
fn an_event_returned_to_grip_before_cleanup_never_triggers_aniccam() {
    ruling!(
        [581],
        "An event that returns itself to the grip avoids Aniccam (fixture)"
    );
    let mut g = table();
    rig(&mut g, "aniccam");
    let e = add(&mut g, "sure_gamble");
    let card = g.runner.hand.remove(0);
    g.runner.resolving.push(card);
    g.queue.push(crate::effects::Task::FinishPlay {
        owner: Runner,
        source: e,
        remove_after: None,
    });
    let card = g.runner.resolving.pop().unwrap();
    g.runner.hand.push(card);
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.runner.hand[0].uid, e);
    assert!(!g.runner_state.event_trashed);
}
