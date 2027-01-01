//! Native equivalents of tests/engine/counterBreakFees.test.ts.
use super::*;
use crate::Occurrence;
use runner::Choice::Pick;

fn midway(ice: &str, credits: i16) -> (Game, Uid, Uid) {
    let mut g = table();
    g.manual_funding[Runner as usize] = true;
    g.runner.credits = credits;
    let ice = install(&mut g, ice);
    install(&mut g, "midway_station_grid");
    let revolver = install(&mut g, "revolver");
    g.piece_mut(revolver).unwrap().power = 3;
    (g, ice, revolver)
}

fn bank(g: &mut Game) -> Uid {
    let uid = install(g, "ghost_runner");
    g.piece_mut(uid).unwrap().credits = 1;
    uid
}

fn power(g: &Game, uid: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Break { uid: p, .. }) if *p == uid))
}

fn boost(g: &mut Game, uid: Uid) {
    g.apply(Encounter(Choice::Pump {
        uid,
        amount: 3,
        cost: 2,
    }))
    .unwrap();
}

fn breaks(g: &Game) -> Vec<Vec<usize>> {
    g.activity()
        .events
        .iter()
        .filter_map(|entry| match &entry.fact {
            Occurrence::Broken { indices, .. } => Some(indices.clone()),
            _ => None,
        })
        .collect()
}

// Old positions kept the event link, ice, encounter and instruction.
// The checkpoint now stores ownership too, but neither pending question
// may change its signed representation when that ownership is restored.
fn legacy_payment(g: &Game, stored: &str, signed: &str) -> Game {
    let mut save = serde_json::to_value(g).unwrap();
    let clock = save.as_object_mut().unwrap().remove("run_clock").unwrap();
    assert_eq!(
        save["run"].as_object_mut().unwrap().remove("owner"),
        Some(clock.clone())
    );
    let interaction = save.pointer_mut(stored).unwrap();
    assert_eq!(
        interaction.as_object_mut().unwrap().remove("owner"),
        Some(clock)
    );
    assert_eq!(interaction.as_object().unwrap().len(), 4);
    assert_eq!(
        interaction.get("run"),
        Some(&serde_json::json!(active(g).unwrap().started))
    );
    let scope = serde_json::to_value(g.decision_scope()).unwrap();
    assert_eq!(scope.pointer(signed), Some(&*interaction));
    let prior = restore(&serde_json::from_value(save).unwrap());
    assert_eq!(serde_json::to_value(prior.decision_scope()).unwrap(), scope);
    assert_eq!(RunOwner::current(&prior), RunOwner::current(g));
    prior
}

#[test]
fn a_shared_virus_choice_keeps_its_signed_effect_and_encounter_after_an_upgrade() {
    let mut g = table();
    let ice = install(&mut g, "enigma");
    let uid = install(&mut g, "datasucker");
    let shared = install(&mut g, "hivemind");
    g.piece_mut(uid).unwrap().virus = 1;
    g.piece_mut(shared).unwrap().virus = 1;
    g.begin_recording();
    encounter(&mut g, "hq");
    let before = strength(&g, ice).unwrap();
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    let mut old = legacy_payment(
        &g,
        "/runner_pending/SpendVirus/then/Ability",
        "/8/SpendVirus/then/Ability",
    );
    for paid in [&mut g, &mut old] {
        paid.apply(Action::Runner(Pick(shared))).unwrap();
        assert_eq!(paid.piece(shared).unwrap().virus, 0);
        assert_eq!(paid.piece(uid).unwrap().virus, 1);
        assert_eq!(strength(paid, ice), Some(before - 1));
    }
}

#[test]
fn a_copied_break_funds_its_ability_then_its_fee_and_keeps_the_selected_row() {
    use crate::{Cause, PaymentReason, Source};
    let mut g = table();
    g.manual_funding[Runner as usize] = true;
    g.runner.credits = 2;
    let ice = install(&mut g, "enigma");
    install(&mut g, "midway_station_grid");
    let host = install(&mut g, "baba_yaga");
    let from = install(&mut g, "gordian_blade");
    g.piece_mut(from).unwrap().host = Some(host);
    let account = bank(&mut g);
    encounter(&mut g, "hq");
    current(&mut g)
        .unwrap()
        .break_history_mut()
        .strengthen(host, 2)
        .unwrap();
    let activation = Encounter(Choice::Granted {
        uid: host,
        from,
        grant: Grant::Break {
            cost: 2,
            count: BreakLimit::Fixed(1),
        },
    });
    let target = g.uid(ice);
    let recipient = Source::from(g.piece(host).unwrap());
    let mut exact = restore(&g);
    exact.runner.credits = 1;
    exact.begin_recording();
    exact
        .apply_break(activation.clone(), &target, vec![1])
        .unwrap();
    g.begin_recording();
    g.apply_break(activation, &target, vec![1]).unwrap();
    assert_eq!(g.funding.as_ref().unwrap().cost, 1);

    // A saved allocation that already quotes the complete two credits
    // settles as a single purchase, without reopening a second charge.
    let mut combined = g.clone();
    combined.funding.as_mut().unwrap().cost = 2;
    let mut combined = restore(&combined);
    combined.begin_recording();
    combined.apply(Action::Funding(0)).unwrap();
    assert_eq!(combined.runner.credits, 0);
    assert_eq!(combined.piece(account).unwrap().credits, 1);
    assert_eq!(breaks(&combined), [vec![1]]);

    // With exact funds there is still a choice of which bank to spend
    // first. Its empty reaction waits for the fee.
    exact.apply(Action::Funding(1)).unwrap();
    assert!(exact.runner.discard.iter().any(|p| p.uid == account));
    assert_eq!(exact.runner.credits, 0);
    assert_eq!(breaks(&exact), [vec![1]]);

    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!(g.runner.credits, 1);
    assert!(breaks(&g).is_empty());
    assert_eq!(g.funding.as_ref().unwrap().cost, 1);
    let origin = g
        .activity()
        .events
        .iter()
        .find_map(|e| {
            matches!(e.fact, Occurrence::Credits(t) if t.delta == -1
            && t.purpose == Some(PaymentReason::Ability {source: host, stealth:false}))
            .then_some(e.origin)
        })
        .unwrap();
    assert_eq!(origin.cause, Cause::Card(recipient));
    let signed = serde_json::to_value(g.decision_scope()).unwrap();
    let allocation = signed.pointer("/12/0/BreakFee").unwrap();
    assert!(allocation.get("group").is_none());
    let mut previous = serde_json::to_value(g.funding.as_ref().unwrap()).unwrap();
    previous["resume"]["BreakFee"]
        .as_object_mut()
        .unwrap()
        .remove("installations");
    assert!(
        previous["resume"]["BreakFee"]
            .as_object_mut()
            .unwrap()
            .remove("group")
            .is_some()
    );
    previous["batch"]["source"] = host.into();
    let mut legacy = g.clone();
    assert!(matches!(
        legacy.queue.pop(),
        Some(crate::effects::Task::CostObservers(_))
    ));
    legacy.runner_state.interface_payments = false;
    legacy.funding = Some(serde_json::from_value(previous.clone()).unwrap());
    let mut old = legacy_payment(
        &legacy,
        "/funding/resume/BreakFee/after",
        "/12/0/BreakFee/after",
    );
    assert_eq!(serde_json::to_value(&old.funding).unwrap(), previous);
    old.begin_recording();
    old.apply(Action::Funding(1)).unwrap();
    assert_eq!(breaks(&old), [vec![1]]);
    assert_eq!(old.runner.credits, 1);
    let mut changed = g.clone();
    changed.piece_mut(from).unwrap().host = None;
    assert!(changed.apply(Action::Funding(1)).is_err());
    assert_eq!(changed.piece(account).unwrap().credits, 1);

    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(g.runner.credits, 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == account));
    assert_eq!(breaks(&g), [vec![1]]);
    assert!(g.activity().events.iter().any(|e| e.origin == origin &&
        matches!(e.fact, Occurrence::Credits(t) if t.delta == -1 && t.purpose == Some(PaymentReason::Break))));
    assert!(g.activity().events.iter().any(|e| e.origin == origin
        && matches!(e.fact, Occurrence::Broken{source,paid:1,..} if source == recipient)));
}

#[test]
fn a_paid_copy_keeps_its_conditional_draw_when_the_grantor_leaves() {
    use super::plans::{broken, decline_damage};
    use super::selective::{begin, spend_overclock};
    let mut g = table();
    install(&mut g, "enigma");
    let host = install(&mut g, "baba_yaga");
    let from = install(&mut g, "umbrella");
    g.piece_mut(from).unwrap().host = Some(host);
    begin(&mut g, true, true);
    current(&mut g)
        .unwrap()
        .break_history_mut()
        .strengthen(host, 2)
        .unwrap();
    let before = g.runner.credits;
    g.apply(Encounter(Choice::Granted {
        uid: host,
        from,
        grant: Grant::Break {
            cost: 4,
            count: BreakLimit::Fixed(3),
        },
    }))
    .unwrap();
    // Pay the base from the pool, then the whole fee from Overclock.
    // Only the fee should open a Shackleton decision.
    spend_overclock(&mut g, 2, 0);
    let mut g = restore(&g);
    spend_overclock(&mut g, 2, 2);
    let mut copy = g.take(from).unwrap();
    copy.host = None;
    g.runner.discard.push(copy);
    let mut g = restore(&g);
    decline_damage(&mut g);
    assert_eq!(
        g.actions(),
        [Encounter(Choice::Sub(0)), Encounter(Choice::Sub(1))]
    );
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Done)).unwrap();
    assert_eq!(g.runner.credits, before - 2);
    assert_eq!(broken(&g), [1]);
    assert_eq!(active(&g).unwrap().subs[1].by, Some(host));
    let hands = (g.runner.hand.len(), g.corp.hand.len());
    g.apply(Action::Answer(false)).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(
        (g.runner.hand.len(), g.corp.hand.len()),
        (hands.0, hands.1 + 1)
    );
}

#[test]
fn only_an_unpaid_copied_break_fee_still_needs_both_installations() {
    use super::plans::{broken, decline_damage};
    use super::selective::{begin, spend_overclock};
    let mut start = table();
    let ice = install(&mut start, "enigma");
    let host = install(&mut start, "baba_yaga");
    let from = install(&mut start, "gordian_blade");
    start.piece_mut(from).unwrap().host = Some(host);
    let account = start.runner.hand[0].uid;
    // Interrupt 0 adds a two-credit surcharge. Shackleton observes either
    // charge, but cannot intervene before the other one is paid.
    begin(&mut start, true, true);
    current(&mut start)
        .unwrap()
        .break_history_mut()
        .strengthen(host, 2)
        .unwrap();
    let activation = Encounter(Choice::Granted {
        uid: host,
        from,
        grant: Grant::Break {
            cost: 3,
            count: BreakLimit::Fixed(1),
        },
    });
    let reinstall = |g: &mut Game, uid| {
        // Keep the handle, print and host relation unchanged.
        let slot = g.rig.iter().position(|p| p.uid == uid).unwrap();
        let card = g.take(uid).unwrap();
        g.rig.insert(slot, card);
        assert_eq!(g.piece(from).unwrap().host, Some(host));
    };
    for planned in [false, true] {
        let mut g = restore(&start);
        if planned {
            g.apply_break(activation.clone(), &g.uid(ice), vec![1])
                .unwrap();
        } else {
            g.apply(activation.clone()).unwrap();
        }
        let mut first = restore(&g);
        spend_overclock(&mut first, 1, 1);
        assert_eq!(first.side, Runner);
        assert_eq!(first.funding.as_ref().unwrap().cost, 2);
        let mut completed = restore(&first);
        spend_overclock(&mut completed, 2, 0);
        assert_eq!(completed.runner.credits, start.runner.credits - 2);
        assert_eq!(completed.piece(account).unwrap().credits, 4);
        assert!(broken(&completed).is_empty());
        decline_damage(&mut completed);
        if !planned {
            completed.apply(Encounter(Choice::Sub(1))).unwrap();
        }
        assert_eq!(broken(&completed), [1]);
        spend_overclock(&mut g, 1, 0);
        let mut paid = restore(&g);
        spend_overclock(&mut paid, 2, 2);
        for uid in [host, from] {
            let mut interrupted = restore(&first);
            reinstall(&mut interrupted, uid);
            assert!(interrupted.apply(Action::Funding(0)).is_err());
            assert!(broken(&interrupted).is_empty());
            assert_eq!(interrupted.piece(account).unwrap().credits, 4);
            assert_eq!(interrupted.runner.credits, start.runner.credits);

            let mut waiting = restore(&g);
            reinstall(&mut waiting, uid);
            assert!(waiting.apply(Action::Funding(2)).is_err());
            assert!(broken(&waiting).is_empty());
            assert_eq!(waiting.piece(account).unwrap().credits, 5);
            assert_eq!(waiting.runner.credits, start.runner.credits - 1);

            let mut complete = paid.clone();
            reinstall(&mut complete, uid);
            for mut state in [restore(&complete), complete] {
                decline_damage(&mut state);
                if !planned {
                    state.apply(Encounter(Choice::Sub(1))).unwrap();
                }
                assert_eq!(broken(&state), [1]);
                assert!(state.funding.is_none());
                assert_eq!(state.piece(account).unwrap().credits, 3);
                assert_eq!(state.runner.credits, start.runner.credits - 1);
            }
        }
    }
}

/// Midway quotes one credit per Revolver activation and preserves each payment through reopening.
#[test]
fn counter_payment_reopens_for_each_selected_or_automatic_break() {
    let (mut start, ice, uid) = midway("rototurret", 2);
    let account = bank(&mut start);
    encounter(&mut start, "hq");
    let all = full(&start, uid).unwrap();
    let one = power(&start, uid).unwrap();
    let offer = action(&start, &one);
    assert_eq!(action(&start, &all)["creditCost"], 2);
    assert_eq!(offer["creditCost"], 1);
    let q = &offer["breakQuote"];
    assert_eq!(q["per"], 1);
    assert_eq!(q["max"], 2);
    assert_eq!(q["price"], 1);
    assert_eq!(
        q["breakCounter"],
        serde_json::json!({"type":"power","count":1})
    );
    for automatic in [false, true] {
        let mut g = restore(&start);
        if automatic {
            g.apply(all.clone()).unwrap();
        } else {
            g.apply_break(one.clone(), &g.uid(ice), vec![0, 1]).unwrap();
        }
        let mut rows = Vec::new();
        for amount in [0, 1] {
            assert_eq!(g.funding.as_ref().unwrap().cost, 1);
            g = restore(&g);
            g.begin_recording();
            g.apply(Action::Funding(amount)).unwrap();
            rows.extend(breaks(&g));
        }
        assert_eq!(g.runner.credits, 1);
        assert_eq!(g.piece(uid).unwrap().power, 1);
        assert!(g.runner.discard.iter().any(|p| p.uid == account));
        assert_eq!(rows, [vec![0], vec![1]]);
    }
}

#[test]
fn boost_and_surcharged_counter_break_share_the_manual_budget() {
    let (mut g, ice, uid) = midway("tsurugi", 3);
    encounter(&mut g, "hq");
    assert!(full(&g, uid).is_none());
    let pump = Encounter(Choice::Pump {
        uid,
        amount: 3,
        cost: 2,
    });
    let quote = &action(&g, &pump)["breakQuote"];
    assert_eq!(quote["boost"], 2);
    assert_eq!(quote["price"], 1);
    assert_eq!(quote["breakCounter"]["count"], 1);
    assert_eq!(quote["max"], 1);
    let mut combined = restore(&g);
    let target = g.uid(ice);
    assert!(
        combined
            .apply_break(pump.clone(), &target, vec![1, 2])
            .is_err()
    );
    assert_eq!(combined.runner.credits, 3);
    assert_eq!(combined.piece(uid).unwrap().power, 3);
    combined.apply_break(pump, &target, vec![2]).unwrap();
    boost(&mut g, uid);
    let one = power(&g, uid).unwrap();
    assert_eq!(action(&g, &one)["breakQuote"]["max"], 1);
    assert!(full(&g, uid).is_none());
    assert!(g.apply_break(one.clone(), &g.uid(ice), vec![1, 2]).is_err());
    g.apply_break(one, &g.uid(ice), vec![2]).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.piece(uid).unwrap().power, 2);
    assert_eq!(combined.runner.credits, 0);
    assert_eq!(combined.piece(uid).unwrap().power, 2);
    for branch in [&g, &combined] {
        assert_eq!(
            active(branch)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, false, true, false]
        );
    }
    let g = restore(&g);
    assert!(full(&g, uid).is_none());
    assert!(!g.actions().iter().any(|a| {
        let v = action(&g, a);
        !v["breakQuote"].is_null() || !v["breakCount"].is_null()
    }));
}

/// Spending the remaining fee on E3 stops the original plan before spending another counter.
#[test]
fn extra_break_payment_stops_the_unaffordable_counter_plan() {
    let (mut g, ice, uid) = midway("tsurugi", 4);
    let extra = install(&mut g, "e3_feedback_implants");
    encounter(&mut g, "hq");
    boost(&mut g, uid);
    let one = power(&g, uid).unwrap();
    let target = g.uid(ice);
    g.apply_break(one.clone(), &target, vec![0, 2]).unwrap();
    assert_eq!(g.runner.credits, 1);
    let mut g = restore(&g);
    g.apply_break(Action::Answer(true), &target, vec![1])
        .unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.piece(uid).unwrap().power, 2);
    assert_eq!(
        active(&g)
            .unwrap()
            .subs
            .iter()
            .map(|s| s.by)
            .collect::<Vec<_>>(),
        [Some(uid), Some(extra), None, None]
    );
    assert!(g.apply_break(one, &target, vec![2]).is_err());
}

#[test]
fn a_new_fee_after_the_grip_payment_stops_only_the_shortcut() {
    let mut g = table();
    g.runner.credits = 2;
    install(&mut g, "spiderweb");
    let grid = install(&mut g, "midway_station_grid");
    g.piece_mut(grid).unwrap().rezzed = false;
    let uid = install(&mut g, "audrey_v2");
    g.piece_mut(uid).unwrap().virus = 2;
    encounter(&mut g, "hq");
    let pump = Action::Ability { uid, index: 0 };
    let first = g.action_terms(&pump).grip_pump.unwrap();
    let card = g.runner.hand[0].uid;
    g.apply(pump).unwrap();
    g.apply(Action::Runner(Pick(card))).unwrap();
    let rows = &[0, 2];
    let original = power(&g, uid).unwrap();
    assert!(first.follow(&g, &original, 0, rows).is_some());

    // Isolate a price change while the rows, encounter and balances still fit.
    g.piece_mut(grid).unwrap().rezzed = true;
    let current = power(&g, uid).unwrap();
    assert!(matches!(current, Encounter(Choice::Break { cost: 1, .. })));
    assert!(first.follow(&g, &original, 0, rows).is_none());
    assert!(first.follow(&g, &current, 0, rows).is_none());
    assert_eq!(g.runner.discard.last().unwrap().uid, card);
    assert_eq!(g.piece(uid).unwrap().virus, 2);
    assert_eq!(g.runner.credits, 2);
    assert!(g.run.as_ref().unwrap().subs.iter().all(|s| !s.broken));
}

/// Audrey can still boost explicitly and choose a virus source for each paid pair.
#[test]
fn audited_virus_batches_reopen_with_distinct_targets() {
    let mut g = table();
    g.runner.credits = 2;
    install(&mut g, "spiderweb");
    install(&mut g, "midway_station_grid");
    let uid = install(&mut g, "audrey_v2");
    let shared = install(&mut g, "hivemind");
    g.piece_mut(uid).unwrap().virus = 2;
    g.piece_mut(shared).unwrap().virus = 1;
    encounter(&mut g, "hq");
    let pump = Action::Ability { uid, index: 0 };
    assert_eq!(action(&g, &pump)["gripPump"], 3);
    let q = &action(&g, &pump)["gripBreak"];
    assert_eq!(q["cards"], 1);
    assert_eq!(q["price"], 1);
    assert_eq!(q["max"], 3);
    assert_eq!(q["breakCounter"]["count"], 1);
    g.apply(pump).unwrap();
    g.apply(Action::Runner(Pick(g.runner.hand[0].uid))).unwrap();
    let all = full(&g, uid).unwrap();
    assert_eq!(action(&g, &all)["creditCost"], 2);
    assert_eq!(action(&g, &all)["breakCounter"]["count"], 2);
    g.apply(all).unwrap();
    let mut invalid = serde_json::to_value(&g).unwrap();
    let batch = &mut invalid["runner_pending"]["SpendVirus"]["batch"]["rows"];
    assert_eq!(batch.as_array().unwrap().len(), 3);
    batch[1] = batch[0].clone();
    assert!(serde_json::from_value::<Game>(invalid).is_err());
    let mut rows = Vec::new();
    for source in [uid, shared] {
        assert!(matches!(
            g.runner_pending,
            Some(runner::Pending::SpendVirus(_))
        ));
        g = restore(&g);
        g.begin_recording();
        g.apply(Action::Runner(Pick(source))).unwrap();
        rows.extend(breaks(&g));
    }
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.piece(uid).unwrap().virus, 1);
    assert_eq!(g.piece(shared).unwrap().virus, 0);
    assert_eq!(
        restore(&g)
            .piece(shared)
            .unwrap()
            .counter(crate::CounterKind::Virus),
        Some(0)
    );
    assert_eq!(rows, [vec![0, 1], vec![2]]);
}

/// Interrupt 0 and Midway charge together even when the base cost is a counter.
#[test]
fn stacked_fees_are_charged_before_spending_the_counter() {
    for credits in [2, 3] {
        let (mut g, _, uid) = midway("rototurret", credits);
        let account = (credits == 3).then(|| bank(&mut g));
        install(&mut g, "interrupt_0");
        encounter(&mut g, "hq");
        pass(&mut g, Window::Movement);
        pass(&mut g, Window::EncounterIce);
        assert_eq!(active(&g).unwrap().run_effects().breaker_tax, 2);
        assert!(full(&g, uid).is_none());
        if let Some(account) = account {
            let one = power(&g, uid).unwrap();
            assert_eq!(action(&g, &one)["creditCost"], 3);
            g.apply(one).unwrap();
            let mut g = restore(&g);
            assert_eq!(g.funding.as_ref().unwrap().cost, 3);
            g.apply(Action::Funding(0)).unwrap();
            let mut g = restore(&g);
            g.apply(Encounter(Choice::Sub(1))).unwrap();
            assert_eq!(g.runner.credits, 0);
            assert_eq!(g.piece(account).unwrap().credits, 1);
            assert_eq!(g.piece(uid).unwrap().power, 2);
            assert!(active(&g).unwrap().subs[1].broken);
        } else {
            assert!(power(&g, uid).is_none());
            assert_eq!(g.piece(uid).unwrap().power, 3);
        }
    }
}

/// A pool-eight recording resumes with the actual activation price in the new quote.
#[test]
fn archived_full_break_quotes_the_actual_cost_after_resume() {
    let (mut g, _, uid) = midway("rototurret", 2);
    g.pool_version = 8;
    encounter(&mut g, "hq");
    let all = full(&g, uid).unwrap();
    assert_eq!(action(&g, &all)["creditCost"], 2);
    let mut saved = restore(&g);
    saved.apply(all).unwrap();
    assert_eq!(saved.runner.credits, 0);
    assert_eq!(saved.piece(uid).unwrap().power, 1);
}
