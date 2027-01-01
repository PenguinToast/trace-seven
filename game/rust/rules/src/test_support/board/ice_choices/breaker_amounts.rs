//! Amount recommendations are optional. Check the projected suggestion
//! against a typed legal answer and let the engine resolve that answer.
use super::triggers::{ability, as_corp};
use super::*;
use crate::{Event, runner, view};

fn recommended(g: &Game, menu: &[Action], n: i16) -> Option<Action> {
    let offers = view::action_offers(g, menu);
    let chosen = offers
        .iter()
        .enumerate()
        .filter(|(_, o)| o["amountOffer"]["preferred"] == true)
        .collect::<Vec<_>>();
    assert_eq!(chosen.len(), 1, "{offers:?}");
    let (index, row) = chosen[0];
    assert_eq!(row["amountOffer"]["value"], n);
    let action = match g.side {
        Runner => Action::Runner(runner::Choice::Amount(n)),
        Corp => Action::CorpChoice(Order::Amount(n)),
    };
    assert_eq!(menu[index], action);
    Some(action)
}

fn can_break(g: &Game, program: Uid) -> bool {
    g.actions()
        .iter()
        .any(|a| matches!(a, Action::Encounter(Choice::Break {uid, ..}) if *uid == program))
}

#[test]
fn atman_prefers_an_affordable_current_match_then_the_most_common_strength() {
    for (during, credits, expected) in [(true, 6, 5), (false, 6, 3), (true, 4, 3), (false, 2, 2)] {
        let mut g = table();
        let wall = rez(&mut g, "ice_wall", "rd");
        g.piece_mut(wall).unwrap().advancement = 4;
        rez(&mut g, "wall_of_static", "hq");
        rez(&mut g, "architect", "archives");
        rez(&mut g, "turing", "hq");
        if during {
            encounter(&mut g, wall);
        }
        let atman = add(&mut g, "atman");
        g.runner.credits = credits;
        runner::install_free(&mut g, atman).unwrap();
        play(&mut g, |g, a| recommended(g, a, expected));
        assert_eq!(g.runner.credits, credits - expected);
        assert_eq!(run::strength(&g, atman), Some(expected));
        if expected == 5 {
            assert!(can_break(&g, atman), "{:?}", g.actions());
        }
    }
}

#[test]
fn draco_outgrows_only_faceup_compatible_breakers() {
    for shown in [true, false] {
        let mut g = table();
        let mimic = put(&mut g, "mimic", "");
        g.piece_mut(mimic).unwrap().faceup = shown;
        put(&mut g, "yog_0", "");
        let draco = put(&mut g, "draco", "rd");
        g.corp.credits = 6;
        let cost = g.discounted_rez_cost(g.piece(draco).unwrap(), 0).unwrap();
        g.begin_rez(draco, cost).unwrap();
        let expected = if shown { 4 } else { 0 };
        play(&mut g, |g, a| recommended(g, a, expected));
        assert_eq!(run::strength(&g, draco), Some(expected));
        assert_eq!(g.corp.credits, 6 - cost - expected);
        if shown {
            encounter(&mut g, draco);
            assert_eq!(g.side, Runner);
            assert!(!can_break(&g, mimic));
            assert!(run::break_plan(&g, mimic).is_none());
        }
    }
}

fn install_atman(g: &mut Game, n: i16) -> Uid {
    let atman = add(g, "atman");
    runner::install_free(g, atman).unwrap();
    let amount = Action::Runner(runner::Choice::Amount(n));
    play(g, |_, menu| menu.iter().find(|a| **a == amount).cloned());
    assert_eq!(run::strength(g, atman), Some(n));
    atman
}

#[test]
fn troubleshooter_suggests_a_common_amount_without_selecting_the_ice() {
    let mut g = table();
    let wall = rez(&mut g, "ice_wall", "rd");
    let other = rez(&mut g, "ice_wall", "rd");
    let boost = rez(&mut g, "corporate_troubleshooter", "rd");
    let corroder = put(&mut g, "corroder", "");
    let atman = install_atman(&mut g, 3);
    let credits = g.corp.credits;
    as_corp(&mut g);
    g.after_action().unwrap();
    ability(&mut g, boost);
    let mut distinct = g.clone();
    distinct.piece_mut(other).unwrap().advancement = 4;
    assert_eq!(distinct.breaker_amount_hint(), None);
    assert!(
        distinct
            .actions()
            .contains(&Action::CorpChoice(Order::Amount(3)))
    );
    play(&mut g, |g, a| {
        pick(a, wall).or_else(|| recommended(g, a, 3))
    });
    assert!(has(&g.corp.discard, boost));
    assert_eq!(g.corp.credits, credits - 3);
    let strength = run::strength(&g, wall).unwrap();
    assert_eq!(strength, 4);
    assert!(strength > run::strength(&g, corroder).unwrap());
    assert_ne!(strength, run::strength(&g, atman).unwrap());
    assert_eq!(run::strength(&g, other), Some(1));
}

#[test]
fn mammon_budgets_for_pumps_before_buying_counters_that_expire_at_turn_end() {
    for (hive, credits, power) in [(true, 9, 5), (true, 8, 1), (false, 9, 0)] {
        let mut g = table();
        let mammon = put(&mut g, "mammon", "");
        if hive {
            rez(&mut g, "hive", "rd");
            rez(&mut g, "ice_wall", "hq");
        } else {
            put(&mut g, "hive", "rd");
        }
        rez(&mut g, "swordsman", "archives");
        g.runner.credits = credits;
        g.trigger(mammon, Event::TurnStarted).unwrap();
        play(&mut g, |g, a| recommended(g, a, power));
        assert_eq!(g.piece(mammon).unwrap().power, power);
        assert_eq!(g.runner.credits, credits - power);
        g.trigger(mammon, Event::DiscardEnded).unwrap();
        play(&mut g, |_, _| None);
        assert_eq!(g.piece(mammon).unwrap().power, 0);
        assert_eq!(
            g.piece(mammon).unwrap().counter(crate::CounterKind::Power),
            (power > 0).then_some(0)
        );
    }
}

#[test]
fn atman_ignores_the_encountered_swordsman() {
    let mut g = table();
    let swordsman = rez(&mut g, "swordsman", "rd");
    rez(&mut g, "ice_wall", "hq");
    encounter(&mut g, swordsman);
    let atman = add(&mut g, "atman");
    runner::install_free(&mut g, atman).unwrap();
    play(&mut g, |g, a| recommended(g, a, 1));
    assert_eq!(run::strength(&g, atman), Some(1));
}

#[test]
fn fawkes_matches_the_gap_and_paperclip_covers_only_remaining_rows() {
    for (program, target, expected) in [("fawkes", "architect", 2), ("paperclip", "hive", 4)] {
        let mut g = table();
        let ice = rez(&mut g, target, "rd");
        let source = put(&mut g, program, "");
        if program == "fawkes" {
            put(&mut g, "mantle", "");
        }
        encounter(&mut g, ice);
        if program == "paperclip" {
            g.run.as_mut().unwrap().subs[0].broken = true;
        }
        let before = run::strength(&g, source).unwrap();
        let action = Action::Encounter(Choice::Pump {
            uid: source,
            cost: 0,
            amount: 0,
        });
        assert!(g.actions().contains(&action), "{:?}", g.actions());
        g.apply(action).unwrap();
        let mut selected = false;
        play(&mut g, |g, a| {
            if a.iter()
                .any(|m| matches!(m, Action::Runner(runner::Choice::Amount(_))))
            {
                selected = true;
                recommended(g, a, expected)
            } else {
                None
            }
        });
        assert!(selected);
        assert_eq!(run::strength(&g, source).unwrap() - before, expected);
        if program == "paperclip" {
            let subs = &g.run.as_ref().unwrap().subs;
            assert_eq!(subs.len(), 5);
            assert!(subs.iter().all(|s| s.broken));
        } else {
            assert!(can_break(&g, source), "{:?}", g.actions());
        }
    }
}

#[test]
fn troubleshooter_fallback_ignores_an_exact_match_that_cannot_break_the_target() {
    for print in ["turing", "ice_wall"] {
        let mut g = table();
        let ice = rez(&mut g, print, "rd");
        let boost = rez(&mut g, "corporate_troubleshooter", "rd");
        let base = run::strength(&g, ice).unwrap();
        install_atman(&mut g, base + 1);
        let expected = if print == "turing" { 1 } else { 2 };
        as_corp(&mut g);
        g.after_action().unwrap();
        ability(&mut g, boost);
        play(&mut g, |g, a| {
            pick(a, ice).or_else(|| recommended(g, a, expected))
        });
        assert_eq!(run::strength(&g, ice), Some(base + expected));
    }
}

#[test]
fn a_pump_signature_binds_the_paid_amount_fee_source_and_encounter_target() {
    let mut g = table();
    let ice = rez(&mut g, "hive", "rd");
    let other = rez(&mut g, "hive", "hq");
    let source = put(&mut g, "paperclip", "");
    let copy = put(&mut g, "paperclip", "");
    encounter(&mut g, ice);
    g.runner.credits = 8;
    g.apply(Action::Encounter(Choice::Pump {
        uid: source,
        cost: 0,
        amount: 0,
    }))
    .unwrap();
    let amount = |n| Action::Runner(runner::Choice::Amount(n));
    let terms = |g: &Game, n| {
        assert!(g.actions().contains(&amount(n)));
        serde_json::to_vec(&(g.decision_scope(), g.offer_terms(&amount(n)))).unwrap()
    };
    let original = terms(&g, 2);
    assert_ne!(original, terms(&g, 3));
    assert!(!g.actions().contains(&amount(0)));
    assert!(!g.actions().contains(&amount(9)));
    g.run.as_mut().unwrap().ice = Some(other);
    assert_ne!(original, terms(&g, 2));
    g.run.as_mut().unwrap().ice = Some(ice);
    g.runner_pending = Some(runner::Pending::CombinedPump {
        source: copy,
        from: copy,
        fee: 0,
    });
    assert_ne!(original, terms(&g, 2));
    g.runner_pending = Some(runner::Pending::CombinedPump {
        source,
        from: source,
        fee: 1,
    });
    assert_ne!(original, terms(&g, 2));
    assert!(!g.actions().contains(&amount(8)));
    assert_eq!(view::action(&g, &amount(2))["amountOffer"]["pay"], 3);
    g.apply(amount(2)).unwrap();
    assert_eq!(g.runner.credits, 5);
}
