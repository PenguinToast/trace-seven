use super::*;

fn used(g: &Game, side: Side, uid: Uid, field: &str) -> Option<bool> {
    board(g, side)["rig"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["uid"] == g.uid(uid))
        .unwrap()[field][0]["used"]
        .as_bool()
}

fn paid(menu: &[Action]) -> Option<Action> {
    menu.iter()
        .find(|a| matches!(a, Action::Encounter(Choice::PerRow { cost: 2, .. })))
        .cloned()
}

// runLimits:6
#[test]
fn two_runs_reset_the_paid_break_and_first_encounter_but_keep_the_refund_spent() {
    let mut g = table();
    let refund = put(&mut g, "makler", "");
    let decoder = put(&mut g, "utae", "");
    let power = put(&mut g, "baklan_bochkin", "");
    rez(&mut g, "whitespace", "hq");
    let outer = rez(&mut g, "palisade", "hq");
    let state = |g: &Game| {
        (
            used(g, Corp, refund, "turnLimits").unwrap(),
            used(g, Corp, decoder, "runLimits"),
            used(g, Corp, power, "runLimits"),
        )
    };
    assert_eq!(state(&g), (false, None, None));
    for n in [1, 2] {
        let before = g.runner.credits;
        approach(&mut g, "hq");
        let mut stages = vec![];
        finish(&mut g, |g, a| {
            if g.side == Runner && at(g, Window::Initiation) {
                stages.push(state(g));
            }
            if a.contains(&Action::Encounter(Choice::JackOut)) {
                stages.push(state(g));
                if g.run.as_ref().unwrap().ice != Some(outer) {
                    return Some(Action::Encounter(Choice::JackOut));
                }
            }
            a.iter()
                .find(|a| matches!(a,Action::Encounter(Choice::FullBreak{uid,..}) if *uid==refund))
                .cloned()
                .or_else(|| paid(a))
        });
        assert_eq!(
            stages,
            [
                (n == 2, Some(false), Some(false)),
                (true, Some(false), Some(true)),
                (true, Some(true), Some(true))
            ]
        );
        assert_eq!(state(&g), (true, None, None));
        assert_eq!(piece(&g, power).power, n);
        assert_eq!(before - g.runner.credits, if n == 1 { 3 } else { 4 });
    }
}

// runLimits:43
#[test]
fn reinstalling_the_same_decoder_restores_its_paid_break_for_the_next_gate() {
    let mut g = table();
    let decoder = put(&mut g, "utae", "");
    let chip = put(&mut g, "simulchip", "");
    for _ in 0..2 {
        rez(&mut g, "whitespace", "hq");
    }
    let mut breaks = 0;
    approach(&mut g, "hq");
    finish(&mut g, |g, a| {
        if let Some(action) = paid(a) {
            assert_eq!(used(g, Runner, decoder, "runLimits"), Some(false));
            breaks += 1;
            return Some(action);
        }
        let ability = Action::Ability {
            uid: chip,
            index: 0,
        };
        if at(g, Window::Movement) && a.contains(&ability) {
            assert_eq!(used(g, Runner, decoder, "runLimits"), Some(true));
            return Some(ability);
        }
        None
    });
    assert_eq!(breaks, 2);
    assert!(g.runner.discard.iter().any(|p| p.uid == chip));
    assert_eq!(g.runner.credits, 26);
}

// runLimits:68
#[test]
fn installing_after_the_first_encounter_shows_the_limit_spent_without_earning_power() {
    let mut g = table();
    g.runner.identity.id = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
    let source = add(&mut g, "baklan_bochkin");
    rez(&mut g, "whitespace", "hq");
    rez(&mut g, "f2p", "hq");
    let mut seen = Vec::new();
    approach(&mut g, "hq");
    finish(&mut g, |g, a| {
        if a.contains(&Action::Encounter(Choice::JackOut)) {
            seen.push(used(g, Runner, source, "runLimits"));
        }
        None
    });
    assert_eq!(seen, [Some(true), Some(true)]);
    assert_eq!(piece(&g, source).power, 0);
}

// runLimits:82
#[test]
fn a_threat_boost_consumes_the_limit_only_after_funding_commits() {
    let mut g = table();
    let spike = put(&mut g, "pressure_spike", "");
    rez(&mut g, "palisade", "hq");
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    for points in [3, 4] {
        g.corp.points = points;
        let mut stages = Vec::new();
        let mut payments = 0;
        approach(&mut g, "hq");
        finish(&mut g, |g, a| {
            if g.funding.is_some() {
                assert_eq!(
                    used(g, Runner, spike, "runLimits"),
                    (points == 4).then_some(false)
                );
                payments += 1;
                return Some(Action::Funding(i16::from(stages.len() != 1)));
            }
            if g.side != Runner || !at(g, Window::EncounterIce) {
                return None;
            }
            stages.push(used(g, Runner, spike, "runLimits"));
            a.iter()
                .find(|a| match a {
                    Action::Encounter(Choice::Pump { uid, .. }) => {
                        *uid == spike && stages.len() == 1
                    }
                    Action::Ability { uid, .. } => *uid == spike && stages.len() > 1,
                    _ => false,
                })
                .cloned()
        });
        if points == 3 {
            assert_eq!(stages, [None, None]);
        } else {
            assert_eq!(stages, [Some(false), Some(false), Some(true)]);
        }
        assert!(payments > 0);
    }
}

// runLimits:106
#[test]
fn reinstalling_during_the_encounter_resets_both_strength_and_the_threat_boost() {
    let mut g = table();
    let spike = put(&mut g, "pressure_spike", "");
    let chip = put(&mut g, "simulchip", "");
    rez(&mut g, "palisade", "hq");
    g.runner.points = 4;
    let mut strengths = Vec::new();
    approach(&mut g, "hq");
    finish(&mut g, |g, a| {
        if g.side != Runner || !at(g, Window::EncounterIce) {
            return None;
        }
        strengths.push(run::strength(g, spike).unwrap());
        let pump = Action::Ability {
            uid: spike,
            index: 0,
        };
        let swap = Action::Ability {
            uid: chip,
            index: 0,
        };
        assert_eq!(
            used(g, Runner, spike, "runLimits"),
            Some(!a.contains(&pump))
        );
        [pump, swap].into_iter().find(|a2| a.contains(a2))
    });
    assert_eq!(strengths, [1, 10, 1, 10]);
}

// runLimits:153
#[test]
fn a_forced_encounter_outside_a_run_has_no_run_limits_or_first_encounter_power() {
    let mut g = table();
    let source = put(&mut g, "baklan_bochkin", "");
    let ice = rez(&mut g, "whitespace", "hq");
    put(&mut g, "utae", "");
    run::encounter_ice(&mut g, ice).unwrap();
    g.settle().unwrap();
    let mut checked = false;
    finish(&mut g, |g, _| {
        checked = true;
        assert!(
            board(g, Runner)["rig"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p.get("runLimits").is_none())
        );
        None
    });
    assert!(checked);
    assert_eq!(piece(&g, source).power, 0);
}
