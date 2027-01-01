//! A plan is a sequence of ordinary activations. Interrupting a payment
//! must preserve earlier activations and cannot spend a later one early.
use super::selective::spend_overclock;
use super::*;
use crate::{Cause, Occurrence};

pub(super) fn check_activations(g: &Game, print: &str, count: usize) {
    let mut uses = std::collections::HashSet::new();
    for event in &g.activity().events {
        let (Occurrence::Boost { source, .. } | Occurrence::Broken { source, .. }) = &event.fact
        else {
            continue;
        };
        assert_eq!(source.print.name(), print);
        assert_eq!(event.origin.cause, Cause::Card(*source));
        assert!(uses.insert(event.origin.invocation), "reused activation");
    }
    assert_eq!(uses.len(), count);
}

fn begin(g: &mut Game, clock: bool) {
    g.manual_funding[Runner as usize] = clock;
    super::selective::begin(g, false, clock);
    g.manual_windows[Runner as usize] = false;
    assert_eq!(g.phase_name(), "encounter-ice");
}

pub(super) fn quote(g: &Game, uid: Uid) -> Action {
    g.actions()
        .into_iter()
        .find(|a| {
            let v = action(g, a);
            v["card"] == g.uid(uid) && !v["breakQuote"].is_null()
        })
        .expect("a legal batch")
}

fn selection(g: &mut Game, uid: Uid, rows: &[usize]) -> Result<Vec<Action>> {
    let ice = g.run.as_ref().unwrap().ice.unwrap();
    g.apply_break(quote(g, uid), &g.uid(ice), rows.to_vec())
}

fn boosts(g: &Game) -> Vec<i16> {
    g.activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Boost { to, .. } => Some(to),
            _ => None,
        })
        .collect()
}

pub(super) fn broken(g: &Game) -> Vec<usize> {
    g.run
        .as_ref()
        .unwrap()
        .subs
        .iter()
        .enumerate()
        .filter_map(|(i, row)| row.broken.then_some(i))
        .collect()
}

fn power(g: &mut Game, print: &str, n: i16) -> Uid {
    let uid = install(g, print);
    g.piece_mut(uid).unwrap().power = n;
    uid
}

pub(super) fn decline_damage(g: &mut Game) {
    assert_eq!(g.side, Corp);
    let v = crate::view::view(g, Corp, &g.actions());
    let prompt = &v["promptMessage"];
    let question = if g.group_break_declines() {
        assert_eq!(prompt["key"], "{0} ({1} skips repeats during this break.)");
        assert_eq!(prompt["args"]["1"]["key"], "No");
        &prompt["args"]["0"]
    } else {
        prompt
    };
    assert_eq!(question["key"], "Do {0} meat damage?");
    assert_eq!(question["args"]["0"], 4);
    g.apply(Action::Answer(false)).unwrap();
}

#[test]
fn propeller_buys_one_set_of_boosts_and_only_the_selected_rows() {
    let mut g = table();
    install(&mut g, "pharos");
    let source = power(&mut g, "propeller", 4);
    g.runner.credits = 2;
    begin(&mut g, false);
    let v = action(&g, &quote(&g, source));
    assert_eq!(v["dynamic"], "pump");
    assert_eq!(
        v["breakQuote"]["counterBoost"],
        serde_json::json!({"type":"power","count":3})
    );
    assert_eq!(v["breakQuote"]["max"], 2);
    assert!(full(&g, source).is_none());
    assert!(selection(&mut g, source, &[0, 1, 2]).is_err());
    assert_eq!(g.piece(source).unwrap().power, 4);
    selection(&mut g, source, &[1, 2]).unwrap();
    assert_eq!(boosts(&g), [2, 4, 6]);
    assert_eq!(broken(&g), [1, 2]);
    assert_eq!(g.piece(source).unwrap().power, 1);
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn hantu_pays_one_virus_whether_the_pump_is_bundled_or_separate() {
    for manual in [false, true] {
        let mut g = table();
        install(&mut g, "karuna");
        let source = install(&mut g, "hantu");
        g.piece_mut(source).unwrap().virus = 2;
        g.runner.credits = 10;
        begin(&mut g, false);
        if manual {
            g.apply(quote(&g, source)).unwrap();
        }
        let a = full(&g, source).unwrap();
        let v = action(&g, &a);
        assert_eq!(v["creditCost"], 2);
        assert_eq!(
            v["counterBoost"],
            if manual {
                serde_json::Value::Null
            } else {
                serde_json::json!({"type":"virus","count":1})
            }
        );
        g.apply(a).unwrap();
        assert_eq!(g.piece(source).unwrap().virus, 1);
        assert_eq!(g.runner.credits, 8);
        assert_eq!(broken(&g), [0, 1]);
    }
}

#[test]
fn hantu_can_pump_from_a_donor_without_spending_an_unrelated_virus() {
    let mut g = table();
    let ice = install(&mut g, "karuna");
    let source = install(&mut g, "hantu");
    let other = install(&mut g, "datasucker");
    let donor = install(&mut g, "hivemind");
    g.piece_mut(other).unwrap().virus = 4;
    g.runner.credits = 2;
    begin(&mut g, false);
    assert!(full(&g, source).is_none());
    g.piece_mut(donor).unwrap().virus = 1;
    let all = full(&g, source).unwrap();
    assert_eq!(action(&g, &all)["counterBoost"]["count"], 1);
    current(&mut g).unwrap().strengthen(ice, 2);
    assert!(full(&g, source).is_none());
    g.piece_mut(donor).unwrap().virus = 2;
    let all = full(&g, source).unwrap();
    assert_eq!(action(&g, &all)["counterBoost"]["count"], 2);
    g.apply(all).unwrap();
    assert_eq!(broken(&g), [0, 1]);
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.piece(source).unwrap().virus, 0);
    assert_eq!(g.piece(donor).unwrap().virus, 0);
    assert_eq!(g.piece(other).unwrap().virus, 4);
}

#[test]
fn hantu_waits_for_the_physical_holder_before_pumping_and_charging_selected_rows() {
    let mut g = table();
    install(&mut g, "karuna");
    let source = install(&mut g, "hantu");
    let donor = install(&mut g, "hivemind");
    g.piece_mut(source).unwrap().virus = 1;
    g.piece_mut(donor).unwrap().virus = 1;
    g.runner.credits = 2;
    begin(&mut g, false);
    let base = strength(&g, source).unwrap();
    let pick = |uid| Action::Runner(runner::Choice::Pick(uid));
    for count in 0..=2 {
        let mut game = g.clone();
        game.begin_recording();
        match count {
            0 => game.apply(quote(&game, source)).unwrap(),
            1 => drop(selection(&mut game, source, &[1]).unwrap()),
            _ => game.apply(full(&game, source).unwrap()).unwrap(),
        };
        assert_eq!(game.actions(), [pick(source), pick(donor)]);
        assert_eq!(strength(&game, source), Some(base));
        assert_eq!(game.runner.credits, 2);
        assert!(broken(&game).is_empty());
        let request = game.activity().break_activations.first().map(|a| a.request);
        assert_eq!(request.is_some(), count > 0);
        if let Some(request) = request {
            // A save written before receipt grouping signed the very same choice.
            let mut old = serde_json::to_value(&game.runner_pending).unwrap();
            let batch = old["SpendVirus"]["batch"].as_object_mut().unwrap();
            assert_eq!(batch.remove("request").unwrap(), request);
            let mut legacy = game.clone();
            legacy.runner_pending = serde_json::from_value(old).unwrap();
            assert_eq!(
                serde_json::to_vec(&game.decision_scope()).unwrap(),
                serde_json::to_vec(&legacy.decision_scope()).unwrap()
            );
            let mut resumed = restore(&legacy);
            resumed.apply(pick(donor)).unwrap();
            assert_eq!(resumed.runner.credits, 2 - count);
            assert_eq!(resumed.piece(donor).unwrap().virus, 0);
            assert_eq!(broken(&resumed).len(), count as usize);
        }
        for pending in [restore(&game), game] {
            for uid in [source, donor] {
                let mut paid = pending.clone();
                paid.begin_recording();
                paid.apply(pick(uid)).unwrap();
                assert_eq!(paid.piece(source).unwrap().virus, i16::from(uid != source));
                assert_eq!(paid.piece(donor).unwrap().virus, i16::from(uid != donor));
                assert_eq!(strength(&paid, source), Some(base + 2));
                assert_eq!(paid.runner.credits, 2 - count);
                assert_eq!(
                    broken(&paid),
                    match count {
                        0 => vec![],
                        1 => vec![1],
                        _ => vec![0, 1],
                    }
                );
                let events = &paid.activity().events;
                let debit = events.iter().find(|e| matches!(e.fact,
                    Occurrence::Counter { card, kind: crate::CounterKind::Virus, delta: -1, .. } if card.uid == uid
                )).unwrap();
                let boost = events
                    .iter()
                    .find(|e| matches!(e.fact, Occurrence::Boost { .. }))
                    .unwrap();
                assert_eq!(boost.parent, Some(debit.id));
                if let Some(request) = request {
                    assert_eq!(boost.origin.invocation, request);
                    let parts = &paid.activity().break_activations;
                    assert_eq!(parts.len(), count as usize);
                    assert!(
                        parts
                            .iter()
                            .all(|a| a.request == request && a.activation != request)
                    );
                }
            }
        }
    }
}

#[test]
fn pump_counters_cannot_be_combined_between_identical_installed_copies() {
    let mut g = table();
    let ice = install(&mut g, "pharos");
    let short = power(&mut g, "propeller", 2);
    let ready = power(&mut g, "propeller", 3);
    g.runner.credits = 10;
    begin(&mut g, false);
    let offers: Vec<_> = g
        .actions()
        .into_iter()
        .filter(|a| action(&g, a)["card"] == g.uid(short))
        .collect();
    assert_eq!(offers.len(), 1);
    assert_eq!(action(&g, &offers[0])["dynamic"], "pump");
    assert!(
        g.apply_break(offers[0].clone(), &g.uid(ice), vec![1])
            .is_err()
    );
    g.apply(full(&g, ready).unwrap()).unwrap();
    assert_eq!(g.piece(short).unwrap().power, 2);
    assert_eq!(g.piece(ready).unwrap().power, 0);
    assert_eq!(g.runner.credits, 7);
    assert_eq!(broken(&g), [0, 1, 2]);
}

#[test]
fn restoring_a_propeller_plan_does_not_repeat_the_paid_boosts() {
    let mut g = table();
    install(&mut g, "pharos");
    let source = power(&mut g, "propeller", 4);
    begin(&mut g, true);
    selection(&mut g, source, &[0, 2]).unwrap();
    assert_eq!(g.piece(source).unwrap().power, 1);
    let mut resumed = restore(&g);
    resumed.begin_recording();
    for game in [&mut g, &mut resumed] {
        for _ in 0..2 {
            spend_overclock(game, 1, 1);
            decline_damage(game);
        }
        assert_eq!(game.piece(source).unwrap().power, 1);
        assert_eq!(broken(game), [0, 2]);
    }
    assert_eq!(
        serde_json::to_value(&g).unwrap(),
        serde_json::to_value(resumed).unwrap()
    );
    check_activations(&g, "propeller", 5);
}

#[test]
fn revolver_pays_per_row_and_retains_the_independent_trash_ability() {
    for count in [1, 2] {
        let mut g = table();
        install(&mut g, "karuna");
        let source = power(&mut g, "revolver", count);
        g.runner.credits = 2;
        begin(&mut g, false);
        let q = action(&g, &quote(&g, source));
        let q = &q["breakQuote"];
        assert_eq!(q["max"], count);
        assert_eq!(
            q["breakCounter"],
            serde_json::json!({"type":"power","count":1})
        );
        assert_eq!(q["price"], 0);
        assert_eq!(q["boost"], 2);
        let all = full(&g, source);
        if count == 1 {
            assert!(all.is_none());
            assert!(selection(&mut g, source, &[0, 1]).is_err());
            selection(&mut g, source, &[1]).unwrap();
            assert_eq!(broken(&g), [1]);
            let remains: Vec<_> = g
                .actions()
                .iter()
                .map(|a| action(&g, a))
                .filter(|v| v["id"] == "revolver")
                .collect();
            assert_eq!(remains.len(), 1);
            assert_eq!(remains[0]["abilityMode"], "trash");
        } else {
            let all = all.unwrap();
            assert_eq!(
                action(&g, &all)["breakCounter"],
                serde_json::json!({"type":"power","count":2})
            );
            g.apply(all).unwrap();
            assert_eq!(broken(&g), [0, 1]);
        }
        assert_eq!(g.piece(source).unwrap().power, 0);
        let reopened = restore(&g);
        for seat in [Corp, Runner] {
            let board = crate::view::view(&reopened, seat, &[]);
            let counters = &board["rig"][0]["counters"];
            assert_eq!(counters["power"], 0);
            assert!(counters.get("virus").is_none());
        }
        assert_eq!(g.runner.credits, 0);
        assert!(g.run.as_ref().unwrap().subs[1].broken);
        assert_eq!(boosts(&g), [4]);
    }
}

#[test]
fn revolver_defers_spending_counters_until_the_credit_reaction_resolves() {
    let mut g = table();
    install(&mut g, "karuna");
    let source = power(&mut g, "revolver", 3);
    begin(&mut g, true);
    g.apply(full(&g, source).unwrap()).unwrap();
    spend_overclock(&mut g, 2, 2);
    assert_eq!(g.piece(source).unwrap().power, 3);
    let mut resumed = restore(&g);
    resumed.begin_recording();
    for game in [&mut g, &mut resumed] {
        decline_damage(game);
        assert_eq!(game.piece(source).unwrap().power, 1);
        assert_eq!(broken(game), [0, 1]);
    }
    assert_eq!(
        serde_json::to_value(&g).unwrap(),
        serde_json::to_value(resumed).unwrap()
    );
    check_activations(&g, "revolver", 3);
}

#[test]
fn counter_breakers_quote_the_live_target_count_but_pay_the_printed_batch() {
    for program in ["cerberus_lady_h1", "audrey_v2"] {
        let mut g = table();
        install(&mut g, "ice_wall");
        let source = install(&mut g, program);
        let p = g.piece_mut(source).unwrap();
        if program == "audrey_v2" {
            p.virus = 1;
        } else {
            p.power = 1;
        }
        begin(&mut g, false);
        if program == "audrey_v2" {
            g.apply(Action::Ability {
                uid: source,
                index: 0,
            })
            .unwrap();
            g.apply(Action::Runner(runner::Choice::Pick(g.runner.hand[0].uid)))
                .unwrap();
        }
        let v = action(&g, &quote(&g, source));
        assert_eq!(v["breakCount"], 1);
        assert_eq!(v["breakQuote"]["per"], 2);
        assert_eq!(v["breakQuote"]["max"], 1);
        assert_eq!(v["fullBreakActivation"], true);
        selection(&mut g, source, &[0]).unwrap();
        assert_eq!(broken(&g), [0]);
        let p = g.piece(source).unwrap();
        assert_eq!((p.power, p.virus), (0, 0));
    }
}

#[test]
fn a_counter_tool_keeps_its_batch_size_when_fewer_rows_are_selectable() {
    for (ice, max, full) in [("lotus_field", 1, true), ("pharos", 2, false)] {
        let mut g = table();
        install(&mut g, ice);
        let source = power(&mut g, "endurance", 2);
        begin(&mut g, false);
        let offer = quote(&g, source);
        let v = action(&g, &offer);
        assert_eq!(v["breakCount"], 2);
        assert_eq!(v["breakQuote"]["per"], 2);
        assert_eq!(v["breakQuote"]["max"], max);
        assert_eq!(v["fullBreakActivation"].as_bool().unwrap_or(false), full);
        assert_eq!(super::full(&g, source).is_some(), full);
        let mut g = restore(&g);
        let rows: Vec<_> = (0..=max as usize).collect();
        assert!(selection(&mut g, source, &rows).is_err());
        assert_eq!(g.piece(source).unwrap().power, 2);
        selection(&mut g, source, &[0]).unwrap();
        assert_eq!(broken(&g), [0]);
        assert_eq!(g.piece(source).unwrap().power, 0);
    }
}

#[test]
fn endurance_buys_only_complete_activations_for_the_selected_rows() {
    for rows in [vec![0, 2], vec![0, 1, 2]] {
        let mut g = table();
        install(&mut g, "pharos");
        let source = power(&mut g, "endurance", 4);
        g.runner.credits = 0;
        begin(&mut g, false);
        let v = action(&g, &quote(&g, source));
        let q = &v["breakQuote"];
        assert_eq!(
            q["breakCounter"],
            serde_json::json!({"type":"power","count":2})
        );
        assert_eq!(q["per"], 2);
        selection(&mut g, source, &rows).unwrap();
        assert_eq!(
            g.piece(source).unwrap().power,
            if rows.len() == 2 { 2 } else { 0 }
        );
        let batches: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match &e.fact {
                Occurrence::Broken { indices, .. } => Some(indices.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            batches,
            rows.chunks(2).map(<[usize]>::to_vec).collect::<Vec<_>>()
        );
    }
}

fn extras() -> (Game, Uid, Uid, String) {
    let mut g = table();
    let ice = install(&mut g, "endless_eula");
    let breaker = install(&mut g, "corroder");
    let payment = install(&mut g, "e3_feedback_implants");
    g.runner.credits = 20;
    begin(&mut g, false);
    selection(&mut g, breaker, &[0, 1]).unwrap();
    let handle = g.uid(ice);
    (g, breaker, payment, handle)
}

fn skip_repeats(g: &mut Game) {
    assert_eq!(
        crate::view::view(g, Runner, &g.actions())["promptMessage"]["key"],
        "{0} ({1} skips repeats during this break.)"
    );
    g.apply(Action::Answer(false)).unwrap();
}

#[test]
fn declining_an_extra_break_only_skips_repeats_of_the_current_plan() {
    let (mut g, breaker, _, _) = extras();
    skip_repeats(&mut g);
    assert_eq!(broken(&g), [0, 1]);
    assert_eq!(g.runner.credits, 18);
    selection(&mut g, breaker, &[2, 3]).unwrap();
    let mut saved = restore(&g);
    skip_repeats(&mut saved);
    assert_eq!(broken(&saved), [0, 1, 2, 3]);
    assert_eq!(saved.runner.credits, 16);
}

#[test]
fn a_forced_encounter_of_the_same_ice_cannot_share_extra_break_declines() {
    let (g, breaker, extra, _) = extras();
    let ice = active(&g).unwrap().ice.unwrap();
    for already_declined in [false, true] {
        let mut child = restore(&g);
        if already_declined {
            child.remember_break_decline();
        }
        // Isolate the timing boundary by parking the outer question and
        // entering the same ice. Buy one ordinary row in the child.
        let parked = child.prompt.take().unwrap();
        child.phase = Phase::Run;
        encounter_ice(&mut child, ice).unwrap();
        child.settle().unwrap();
        let purchase = quote(&child, breaker);
        child.apply(purchase).unwrap();
        child.apply(Encounter(Choice::Sub(0))).unwrap();
        let mut child = restore(&child);
        assert_eq!(child.prompt.unwrap().source, extra);
        assert!(!child.group_break_declines());
        assert!(!child.declined_break_reaction());
        child.apply(Action::Answer(false)).unwrap();
        assert_eq!(broken(&child), [0]);

        forced::resume(&mut child).unwrap();
        child.phase = Phase::Choice;
        child.prompt = Some(parked);
        assert!(child.group_break_declines());
        assert_eq!(child.declined_break_reaction(), already_declined);
        child.apply(Action::Answer(false)).unwrap();
        assert_eq!(broken(&child), [0, 1]);
        assert_eq!(child.runner.credits, 17);
    }
}

#[test]
fn one_extra_row_is_bound_to_the_offer_and_does_not_replace_the_queued_plan() {
    let (mut original, breaker, extra, ice) = extras();
    let yes = Action::Answer(true);
    assert_eq!(original.offered_break().unwrap().eligible, [1, 2, 3, 4, 5]);
    assert!(original.group_break_declines());
    for rows in [vec![], vec![0], vec![1, 4], vec![6]] {
        assert!(original.apply_break(yes.clone(), &ice, rows).is_err());
    }
    assert!(original.apply_break(yes.clone(), "other", vec![4]).is_err());
    assert!(
        original
            .apply_break(Action::Answer(false), &ice, vec![4])
            .is_err()
    );
    for bundled in [true, false] {
        let mut g = restore(&original);
        if bundled {
            g.apply_break(yes.clone(), &ice, vec![4]).unwrap();
        } else {
            g.apply(yes.clone()).unwrap();
            g.apply(Encounter(Choice::Sub(4))).unwrap();
        }
        let mut g = restore(&g);
        assert_eq!(g.runner.credits, 18);
        assert_eq!(g.run.as_ref().unwrap().subs[4].by, Some(extra));
        assert!(!g.run.as_ref().unwrap().subs[1].broken);
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(broken(&g), [0, 1, 4]);
        assert_eq!(g.run.as_ref().unwrap().subs[1].by, Some(breaker));
        assert_eq!(g.runner.credits, 17);
        assert!(g.offered_break().is_none());
    }
}

#[test]
fn restoring_a_repeated_extra_break_requires_distinct_rows_by_that_copy() {
    let (mut g, breaker, _, ice) = extras();
    for row in [3, 4] {
        g.apply_break(Action::Answer(true), &ice, vec![row])
            .unwrap();
    }
    let mut resumed = restore(&g);
    resumed.apply(Action::Answer(false)).unwrap();
    assert_eq!(resumed.runner.credits, 16);
    assert_eq!(broken(&resumed), [0, 1, 3, 4]);
    g.run.as_mut().unwrap().subs[3].by = Some(breaker);
    let mut invalid: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    assert_eq!(
        invalid.bind("production-rules", [&g.formats[0], &g.formats[1]]),
        Err("Invalid trigger progress")
    );
}

#[test]
fn interleaved_payment_and_break_reactions_restore_only_the_consent_given() {
    for grouped in [Corp, Runner] {
        let mut g = table();
        install(&mut g, "endless_eula");
        let breaker = install(&mut g, "corroder");
        install(&mut g, "e3_feedback_implants");
        g.runner.credits = 10;
        begin(&mut g, true);
        g.manual_windows = [false; 2];
        g.set_encounter_smart([grouped == Corp, grouped == Runner]);

        selection(&mut g, breaker, &[0, 1]).unwrap();
        spend_overclock(&mut g, 1, 1);
        for actor in [Corp, Runner] {
            assert_eq!(g.side, actor);
            assert_eq!(g.group_break_declines(), actor == grouped);
            let legal = g.legal_actions();
            assert_eq!(legal, [Action::Answer(true), Action::Answer(false)]);
            let mut opposite = g.clone();
            opposite.set_encounter_smart([grouped != Corp, grouped != Runner]);
            assert_eq!(opposite.group_break_declines(), actor != grouped);
            assert_eq!(opposite.legal_actions(), legal);
            assert!(opposite.observe(actor, &legal).unwrap() == g.observe(actor, &legal).unwrap());
            for action in &legal {
                assert_eq!(
                    serde_json::to_value(g.offer_terms(action)).unwrap(),
                    serde_json::to_value(opposite.offer_terms(action)).unwrap()
                );
            }
            g.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(broken(&g), [0]);

        let mut resumed = restore(&g);
        spend_overclock(&mut resumed, 1, 1);
        assert_eq!(resumed.side, grouped.other());
        assert!(!resumed.group_break_declines());
        assert_eq!(
            resumed.legal_actions(),
            [Action::Answer(true), Action::Answer(false)]
        );
        resumed.apply(Action::Answer(false)).unwrap();
        assert_eq!(broken(&resumed), [0, 1]);
        assert!(resumed.prompt.is_none());
        assert_eq!(resumed.runner.credits, 9);
    }
}

#[test]
fn a_payment_interrupt_invalidates_only_the_extra_break_target() {
    let mut g = table();
    let ice = install(&mut g, "endless_eula");
    let breaker = install(&mut g, "corroder");
    let extra = install(&mut g, "e3_feedback_implants");
    install(&mut g, "stick_and_poke");
    begin(&mut g, true);
    assert!(active(&g).unwrap().subs[0].granted);
    selection(&mut g, breaker, &[1]).unwrap();
    spend_overclock(&mut g, 1, 0);
    let credits = g.runner.credits;
    for planned in [false, true] {
        let mut paid = restore(&g);
        if planned {
            paid.apply_break(Action::Answer(true), &g.uid(ice), vec![0])
                .unwrap();
        } else {
            paid.apply(Action::Answer(true)).unwrap();
        }
        let mut paid = restore(&paid);
        spend_overclock(&mut paid, 1, 1);
        assert_eq!(active(&paid).unwrap().phase, Window::EncounterIce);
        assert_eq!(broken(&paid), [1]);
        for remove in [false, true] {
            let mut resumed = restore(&paid);
            if remove {
                current(&mut resumed)
                    .unwrap()
                    .run_effects_mut()
                    .grants
                    .clear();
                crate::run::encounter::refresh_rows(&mut resumed).unwrap();
            }
            decline_damage(&mut resumed);
            let mut resumed = restore(&resumed);
            if remove || !planned {
                assert_eq!(active(&resumed).unwrap().phase, Window::Break);
                resumed
                    .apply(Encounter(Choice::Sub(if remove { 2 } else { 0 })))
                    .unwrap();
            }
            let expected = if remove { [0, 2] } else { [0, 1] };
            assert_eq!(broken(&resumed), expected);
            assert_eq!(
                active(&resumed).unwrap().subs[if remove { 2 } else { 0 }].by,
                Some(extra)
            );
            assert_eq!(resumed.runner.credits, credits);
            assert_eq!(crate::view::recorded(&resumed, Runner)["run"]["credits"], 4);
        }
    }
}

#[test]
fn an_extra_break_covering_the_last_selected_row_cancels_the_second_payment() {
    let mut g = table();
    let ice = install(&mut g, "eli_1_0");
    let breaker = install(&mut g, "corroder");
    let extra = install(&mut g, "e3_feedback_implants");
    begin(&mut g, false);
    selection(&mut g, breaker, &[0, 1]).unwrap();
    let before = g.runner.credits;
    g.apply_break(Action::Answer(true), &g.uid(ice), vec![1])
        .unwrap();
    assert_eq!(g.runner.credits, before - 1);
    let rows = &g.run.as_ref().unwrap().subs;
    assert_eq!(rows[0].by, Some(breaker));
    assert_eq!(rows[1].by, Some(extra));
    for _ in 0..2 {
        if g.phase_name() == "movement" {
            break;
        }
        let menu = g.actions();
        let crate::priority::Decision::Pass(n) =
            crate::priority::policy(&g, &menu, crate::priority::Mode::Smart, true)
        else {
            panic!("unexpected stop: {menu:?}")
        };
        g.apply(menu[n].clone()).unwrap();
    }
    assert_eq!(g.phase_name(), "movement");
}

#[test]
fn printed_break_caps_do_not_block_granted_rows_on_an_extra_break() {
    let mut g = table();
    let ice = install(&mut g, "afshar");
    let breaker = install(&mut g, "unity");
    install(&mut g, "stick_and_poke");
    let extra = install(&mut g, "e3_feedback_implants");
    begin(&mut g, false);
    selection(&mut g, breaker, &[1]).unwrap();
    assert_eq!(g.offered_break().unwrap().eligible, [0]);
    let before = g.runner.credits;
    let target = g.uid(ice);
    assert!(
        g.apply_break(Action::Answer(true), &target, vec![2])
            .is_err()
    );
    g.apply_break(Action::Answer(true), &target, vec![0])
        .unwrap();
    assert_eq!(g.runner.credits, before - 1);
    let rows = &g.run.as_ref().unwrap().subs;
    assert_eq!(rows[0].by, Some(extra));
    assert_eq!(rows[1].by, Some(breaker));
    assert_eq!(rows[2].by, None);
}
