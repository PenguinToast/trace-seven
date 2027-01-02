use super::*;

fn play_event(g: &mut Game, name: &str) -> Uid {
    let event = id(name).unwrap();
    g.runner.hand[0].id = event;
    let uid = g.runner.hand[0].uid;
    g.apply(Action::Play {
        uid,
        cost: event.card().cost.unwrap_or(0),
    })
    .unwrap();
    uid
}

#[test]
fn a_turn_install_tracks_the_instance_and_does_not_charge_twice_when_restored() {
    use runner::Choice::{Area, Pick};
    for heap in [true, false] {
        let mut g = table();
        let mut card = g.runner.deck.pop().unwrap();
        card.id = id("torch").unwrap();
        let target = card.uid;
        if heap {
            card.faceup = true;
            g.runner.discard.push(card);
        } else {
            g.runner.deck.push(card);
        }
        play_event(&mut g, "test_run");
        let balance = g.runner.credits;
        g.apply(Action::Runner(Area(if heap {
            trace7_cards::selection::ProgramArea::Heap
        } else {
            trace7_cards::selection::ProgramArea::Stack
        })))
        .unwrap();
        let mut game = restore(&g);
        game.apply(Action::Runner(Pick(target))).unwrap();
        assert_eq!(game.runner.credits, balance);
        assert!(game.rig.iter().any(|p| p.uid == target));
        let mut left = restore(&game);
        let mut copy = left.leave_play(target).unwrap().unwrap();
        copy.faceup = true;
        left.rig.push(copy);
        for g in [&mut game, &mut left] {
            runner::turn_end(g).unwrap();
            g.settle().unwrap();
        }
        assert_eq!(game.runner.deck[0].uid, target);
        assert!(left.rig.iter().any(|p| p.uid == target));
    }
}

#[test]
fn a_first_encounter_loan_can_decline_the_heap_or_return_the_copy_to_the_stack() {
    use runner::Choice::{Area, Pass, Pick, Run};
    let mut g = table();
    install(&mut g, "enigma");
    let mut card = g.runner.deck.pop().unwrap();
    card.id = id("unity").unwrap();
    card.faceup = true;
    let program = card.uid;
    g.runner.discard.push(card);
    let source = play_event(&mut g, "compile");
    g.apply(Action::Runner(Run("hq".into()))).unwrap();
    for _ in 0..20 {
        if g.runner_pending.is_some() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    g.apply(Action::Runner(Area(
        trace7_cards::selection::ProgramArea::Heap,
    )))
    .unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&Action::Runner(Pass)));
    g.apply(Action::Runner(Pick(program))).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == program));
    events::finish(&mut g).unwrap();
    events::resolve(&mut g, Choice::Order(source)).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.deck.last().unwrap().uid, program);
}

#[test]
fn a_run_loan_trashes_only_programs_installed_at_its_encounters() {
    use runner::Choice::{Pick, Run};
    let mut g = table();
    install(&mut g, "enigma");
    let other = install(&mut g, "cleaver");
    g.runner.hand[1].id = id("gordian_blade").unwrap();
    let program = g.runner.hand[1].uid;
    let source = play_event(&mut g, "dianas_hunt");
    let balance = g.runner.credits;
    g.apply(Action::Runner(Run("hq".into()))).unwrap();
    for _ in 0..20 {
        if g.runner_pending.is_some() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    let mut g = restore(&g);
    g.apply(Action::Runner(Pick(program))).unwrap();
    // Manual windows review installed programs before committing the free install.
    assert!(
        g.actions()
            .contains(&Action::Runner(runner::Choice::Replace(other)))
    );
    g.apply(Action::Runner(runner::Choice::Keep)).unwrap();
    assert_eq!(g.runner.credits, balance);
    assert!(g.rig.iter().any(|p| p.uid == program));
    events::finish(&mut g).unwrap();
    events::resolve(&mut g, Choice::Order(source)).unwrap();
    g.settle().unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == program));
    assert!(g.rig.iter().any(|p| p.uid == other));
}

#[test]
fn a_run_cost_can_only_trash_a_program_used_during_that_run() {
    let mut g = table();
    let a = install(&mut g, "corroder");
    let b = install(&mut g, "corroder");
    let source = play_event(&mut g, "cold_read");
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a1| matches!(a1, Encounter(Choice::Pump { uid, .. }) if *uid == a))
        .unwrap();
    g.apply(pump).unwrap();
    assert_eq!(
        g.run.as_ref().unwrap().run_effects().marked_programs,
        vec![a]
    );
    events::finish(&mut g).unwrap();
    events::resolve(&mut g, Choice::Order(source)).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), vec![Action::Runner(runner::Choice::Pick(a))]);
    g.apply(Action::Runner(runner::Choice::Pick(a))).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == a));
    assert!(g.rig.iter().any(|p| p.uid == b));
}

#[test]
fn equal_cost_grants_preserve_duration_payment_and_recipient_on_reopen() {
    use crate::{Cause, Occurrence, PaymentReason, Source};
    let mut g = table();
    install(&mut g, "enigma");
    let host = install(&mut g, "baba_yaga");
    let short = install(&mut g, "corroder");
    let retained = install(&mut g, "gordian_blade");
    for child in [short, retained] {
        g.piece_mut(child).unwrap().host = Some(host);
    }
    g.apply(Action::Run("hq".into())).unwrap();
    let grant = |from, grant| {
        Encounter(Choice::Granted {
            uid: host,
            from,
            grant,
        })
    };
    let boost = Grant::Boost { cost: 1, amount: 1 };
    for (from, expected) in [(short, 0), (retained, 1)] {
        let mut after = restore(&g);
        after.apply(grant(from, boost)).unwrap();
        assert_eq!(strength(&after, host), Some(expected));
        assert_eq!(g.runner.credits - 1, after.runner.credits);
    }
    pass(&mut g, Window::EncounterIce);
    let recipient = Source::from(g.piece(host).unwrap());
    let mut previous = None;
    for from in 0..2 {
        g.begin_recording();
        g.apply(grant(retained, boost)).unwrap();
        let debit = g
            .activity()
            .events
            .iter()
            .find(|e| {
                matches!(e.fact, Occurrence::Credits(t)
                if t.delta == -1 && t.purpose == Some(PaymentReason::Ability {
                    source: host, stealth: false,
                }))
            })
            .unwrap();
        assert_eq!(debit.origin.cause, Cause::Card(recipient));
        assert_ne!(previous, Some(debit.origin.invocation));
        previous = Some(debit.origin.invocation);
        assert!(g.activity().events.iter().any(|e| {
            e.parent == Some(debit.id)
                && e.origin == debit.origin
                && matches!(e.fact, Occurrence::Boost { source, from: old, to, .. }
                    if source == recipient && old == from && to == from + 1)
        }));
    }
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(grant(
        retained,
        Grant::Break {
            cost: 1,
            count: trace7_cards::ice::BreakLimit::Fixed(1),
        },
    ))
    .unwrap();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    assert_eq!(active(&g).unwrap().subs[0].by, Some(host));
    let debit = g
        .activity()
        .events
        .iter()
        .find(|e| {
            matches!(e.fact, Occurrence::Credits(t)
            if t.delta == -1 && t.purpose == Some(PaymentReason::Ability {
                source: host, stealth: false,
            }))
        })
        .unwrap();
    assert_eq!(debit.origin.cause, Cause::Card(recipient));
    assert_ne!(previous, Some(debit.origin.invocation));
    assert!(g.activity().events.iter().any(|e| e.origin == debit.origin
        && matches!(e.fact, Occurrence::Broken { source, paid: 0, .. } if source == recipient)));
}

#[test]
fn an_attachment_and_a_bypass_use_their_recipient_as_the_source() {
    let mut g = table();
    install(&mut g, "enigma");
    let host = install(&mut g, "baba_yaga");
    let child = install(&mut g, "abagnale");
    let processor = install(&mut g, "dedicated_processor");
    g.piece_mut(child).unwrap().host = Some(host);
    g.piece_mut(processor).unwrap().host = Some(child);
    encounter(&mut g, "hq");
    let activation = |from| {
        Encounter(Choice::Granted {
            uid: host,
            from,
            grant: Grant::Ability(0),
        })
    };
    let mut g = restore(&g);
    let grant = activation(processor);
    let terms = |g: &Game| serde_json::to_vec(&g.offer_terms(&grant)).unwrap();
    let original = terms(&g);
    let mut moved = g.clone();
    let other = install(&mut moved, "abagnale");
    moved.piece_mut(other).unwrap().host = Some(host);
    moved.piece_mut(processor).unwrap().host = Some(other);
    assert!(moved.actions().contains(&grant));
    assert_ne!(terms(&moved), original);
    moved.piece_mut(other).unwrap().host = None;
    assert!(!moved.actions().contains(&grant));
    assert!(crate::run::granted::ability(&moved, host, processor, 0).is_none());
    g.apply(grant).unwrap();
    assert_eq!(strength(&g, host), Some(4));
    g.apply(activation(child)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == host));
}

#[test]
fn an_attached_break_uses_the_grant_id_and_pays_from_its_recipient() {
    let mut g = table();
    let ice = install(&mut g, "enigma");
    let host = install(&mut g, "corroder");
    let from = install(&mut g, "adjusted_matrix");
    g.piece_mut(from).unwrap().host = Some(host);
    encounter(&mut g, "hq");
    let grant = |index| {
        Encounter(Choice::Granted {
            uid: host,
            from,
            grant: Grant::Ability(index),
        })
    };
    let ability = trace7_cards::definition(g.piece(from).unwrap().id)
        .unwrap()
        .grants_host[0]
        .id;
    let mut g = restore(&g);
    let clicks = g.runner.clicks;
    let target = g.uid(ice);
    assert!(g.apply_break(grant(usize::MAX), &target, vec![1]).is_err());
    assert_eq!(g.runner.clicks, clicks);
    g.begin_recording();
    g.apply_break(grant(ability), &target, vec![1]).unwrap();
    assert_eq!(g.runner.clicks, clicks - 1);
    assert!(active(&g).unwrap().run_effects().clicks_to_break);
    assert!(g.activity().events.iter().any(|e| matches!(
        e.fact, crate::Occurrence::Broken { source, clicks: 1, .. } if source.uid == host
    )));
    let subs = &active(&g).unwrap().subs;
    assert!(!subs[0].broken);
    assert_eq!(subs[1].by, Some(host));
}

#[test]
fn prevention_does_not_rewrite_a_previously_broken_instruction() {
    let mut g = table();
    install(&mut g, "eli_1_0");
    let source = install(&mut g, "banner");
    encounter(&mut g, "hq");
    g.apply(Encounter(Choice::ClickBreak(1))).unwrap();
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    let g = restore(&g);
    let seen = g.observe(g.side, &g.actions()).unwrap();
    let ice = seen.run.unwrap().ice.unwrap();
    assert!(!ice.subs[0].displayed_end);
    assert!(ice.subs[1].broken && ice.subs[1].displayed_end);
}

#[test]
fn paid_prevention_remains_on_the_fired_instruction_after_a_damage_subroutine() {
    let mut g = table();
    install(&mut g, "hakarl_1_0");
    let source = install(&mut g, "banner");
    encounter(&mut g, "hq");
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.core, 1);
    let g = restore(&g);
    let seen = g.observe(g.side, &g.actions()).unwrap();
    let rows = &seen.servers.iter().find(|s| s.id == "hq").unwrap().ice[0].subs;
    assert!(rows[0].fired && rows[0].effect.core);
    assert!(
        rows[1].fired && !rows[1].displayed_end,
        "{:?}",
        active(&g).unwrap().subs
    );
}

#[test]
fn the_run_source_observes_a_firing_only_after_the_trace_resolves() {
    let mut g = table();
    install(&mut g, "hunter");
    g.begin_recording();
    let event = play_event(&mut g, "raindrops_cut_stone");
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    pass(&mut g, Window::Fire);
    let firing = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Fired { .. }))
        .unwrap()
        .id;
    assert_eq!(g.piece(event).unwrap().power, 0);
    g.apply(Action::Bid(0)).unwrap();
    let mut g = restore(&g);
    assert!(!active(&g).unwrap().run_effects().resolved_subroutine);
    assert_eq!(g.piece(event).unwrap().power, 0);
    // A late result cannot award the same physical source a counter in a
    // different turn or on a subsequent visit to the same server.
    for next_turn in [false, true] {
        let mut stale = restore(&g);
        if next_turn {
            stale.serial += 1;
        } else {
            stale.run.as_mut().unwrap().owner = stale.open_attack().unwrap();
        }
        stale.apply(Action::Bid(0)).unwrap();
        assert!(!active(&stale).unwrap().run_effects().resolved_subroutine);
        assert_eq!(stale.piece(event).unwrap().power, 0);
    }
    let mut absent = restore(&g);
    let card = absent.runner.resolving.pop().unwrap();
    assert_eq!(card.uid, event);
    absent.runner.discard.push(card);
    absent.apply(Action::Bid(0)).unwrap();
    assert!(active(&absent).unwrap().run_effects().resolved_subroutine);
    assert_eq!(absent.piece(event).unwrap().power, 0);
    g.begin_recording();
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(g.piece(event).unwrap().power, 1);
    assert!(active(&g).unwrap().run_effects().resolved_subroutine);
    let gain = g.activity().events.iter().find(|e| matches!(e.fact,
        crate::Occurrence::Counter { card, kind: crate::CounterKind::Power, delta: 1, .. } if card.uid == event
    )).unwrap();
    assert_eq!(gain.parent, Some(firing));
}

#[test]
fn prevent_end_is_an_encounter_permission_not_a_break_or_a_permanent_shield() {
    let mut g = table();
    install(&mut g, "ice_wall");
    install(&mut g, "ice_wall");
    let source = install(&mut g, "banner");
    let ability = Action::Ability {
        uid: source,
        index: 0,
    };
    encounter(&mut g, "hq");
    let credits = g.runner.credits;
    g.apply(ability.clone()).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.runner.credits, credits - 2);
    assert!(!g.actions().contains(&ability));
    assert!(!active(&g).unwrap().subs[0].broken);
    pass(&mut g, Window::Movement);
    let seen = g.observe(g.side, &g.actions()).unwrap();
    let fired = &seen.run.as_ref().unwrap().ice.as_ref().unwrap().subs[0];
    assert!(fired.fired && !fired.displayed_end);
    pass(&mut g, Window::EncounterIce);
    assert!(g.actions().contains(&ability));
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert!(g.run.is_none());
}

#[test]
fn suppressing_ice_keeps_printed_subroutines_and_moves_with_the_attachment() {
    let mut g = table();
    let wall = install(&mut g, "ice_wall");
    let bioroid = install(&mut g, "eli_1_0");
    let host = install(&mut g, "hush");
    g.piece_mut(wall).unwrap().advancement = 2;
    g.piece_mut(host).unwrap().host = Some(wall);
    assert_eq!(strength(&g, wall), Some(1));
    g.apply(Action::Ability {
        uid: host,
        index: 0,
    })
    .unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(bioroid)))
        .unwrap();
    assert_eq!(strength(&g, wall), Some(3));
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    encounter(&mut g, "hq");
    assert_eq!(active(&g).unwrap().subs.len(), 2);
    assert!(!g.actions().contains(&Encounter(Choice::ClickBreak(1))));
    g.trash(host).unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&Encounter(Choice::ClickBreak(1))));
}

#[test]
fn borrowed_boost_stays_manual_until_it_can_help_the_recipient() {
    use crate::terms::{DynamicAbility, Priority};
    let mut g = table();
    install(&mut g, "ice_wall");
    let uid = install(&mut g, "baba_yaga");
    let from = install(&mut g, "corroder");
    let other = install(&mut g, "gordian_blade");
    for child in [from, other] {
        g.piece_mut(child).unwrap().host = Some(uid);
    }
    let copy = |from| {
        Encounter(Choice::Granted {
            uid,
            from,
            grant: Grant::Boost { cost: 1, amount: 1 },
        })
    };
    let pump = copy(from);
    g.apply(Action::Run("hq".into())).unwrap();
    for window in [Window::Initiation, Window::ApproachIce] {
        pass(&mut g, window);
        assert!(g.actions().contains(&pump));
        let terms = g.action_terms(&pump);
        assert_eq!(terms.priority, Priority::NoCurrentBenefit);
        assert_eq!(terms.dynamic_ability, Some(DynamicAbility::Pump));
        assert!(!terms.preparable(&g));
        assert!(!crate::priority::smart_stop(
            &g,
            Runner,
            g.paid_window().unwrap(),
            std::slice::from_ref(&pump)
        ));
        assert_eq!(action(&g, &pump)["dynamic"], "pump");
        assert_eq!(action(&g, &pump)["secondary"], true);
        // A key issued before copied timing was corrected still names the
        // same physical activation, at the same price.
        let signed = serde_json::to_value(g.offer_terms(&pump)).unwrap();
        assert_eq!(signed[3][0]["price"]["secondary"], false);
        assert_ne!(
            signed,
            serde_json::to_value(g.offer_terms(&copy(other))).unwrap()
        );
        let mut manual = restore(&g);
        manual.apply(pump.clone()).unwrap();
        assert_eq!(manual.runner.credits, g.runner.credits - 1);
        assert_eq!(strength(&manual, uid), Some(0));
        assert_eq!(strength(&manual, from), Some(2));
    }
    pass(&mut g, Window::EncounterIce);
    // Even the decoder's boost can now help the recipient's barrier break.
    for choice in [&pump, &copy(other)] {
        let terms = g.action_terms(choice);
        assert!(terms.preparable(&g));
        assert!(terms.breaks.is_none());
        assert!(action(&g, choice)["secondary"].is_null());
    }
    g.apply(pump.clone()).unwrap();
    let g = restore(&g);
    assert_eq!(strength(&g, uid), Some(1));
    assert!(!g.action_terms(&pump).preparable(&g));
    let break_one = Encounter(Choice::Granted {
        uid,
        from,
        grant: Grant::Break {
            cost: 1,
            count: BreakLimit::Fixed(1),
        },
    });
    assert!(g.actions().contains(&break_one));
    assert_eq!(
        g.action_terms(&break_one).dynamic_ability,
        Some(DynamicAbility::Break)
    );
}

#[test]
fn a_copied_printed_boost_preserves_its_own_threshold_and_use_limit() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    let uid = install(&mut g, "baba_yaga");
    let from = install(&mut g, "pressure_spike");
    g.piece_mut(from).unwrap().host = Some(uid);
    encounter(&mut g, "hq");
    let printed = Encounter(Choice::Granted {
        uid,
        from,
        grant: Grant::Ability(0),
    });
    let ordinary = Encounter(Choice::Granted {
        uid,
        from,
        grant: Grant::Boost { cost: 2, amount: 3 },
    });
    g.corp.points = 3;
    assert!(!g.actions().contains(&printed));
    g.corp.points = 4;
    assert!(g.actions().contains(&printed));
    assert!(g.action_terms(&printed).counts_for_priority());
    assert_eq!(action(&g, &printed)["abilityMode"], "threat-pump");
    let signed = serde_json::to_value(g.offer_terms(&printed)).unwrap();
    assert_eq!(signed[3][0]["price"]["secondary"], true);
    assert_ne!(
        signed,
        serde_json::to_value(g.offer_terms(&ordinary)).unwrap()
    );
    let before = g.runner.credits;
    g.apply(printed.clone()).unwrap();
    let g = restore(&g);
    assert_eq!(strength(&g, uid), Some(9));
    assert_eq!(g.runner.credits, before - 2);
    assert!(!g.actions().contains(&printed));
    assert!(g.actions().contains(&ordinary));
}

#[test]
fn combined_copy_checks_the_recipient_before_and_after_paying() {
    use crate::terms::DynamicAbility;
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let uid = install(&mut g, "baba_yaga");
    let from = install(&mut g, "paperclip");
    g.piece_mut(from).unwrap().host = Some(uid);
    encounter(&mut g, "hq");
    let copy = Encounter(Choice::Granted {
        uid,
        from,
        grant: Grant::Boost { cost: 0, amount: 0 },
    });
    let check = |game: &Game, role, mode| {
        assert!(game.actions().contains(&copy));
        let quote = game.action_terms(&copy);
        assert_eq!(quote.dynamic_ability, Some(role));
        assert_eq!(quote.combined_target, Some(ice));
        assert_eq!(quote.credits, Some(1));
        let seat = game.observe(Runner, std::slice::from_ref(&copy)).unwrap();
        assert_eq!(seat.offers[0].playback_ability_mode(), Some(mode));
        let row = action(game, &copy);
        assert_eq!(row["encounterBreak"], game.uid(ice));
        assert_eq!(row["dynamic"] == "pump", role == DynamicAbility::Pump);
        assert_eq!(row["breakCount"] == 1, role == DynamicAbility::Break);
    };
    assert_eq!(strength(&g, uid), Some(0));
    assert_eq!(strength(&g, from), Some(1));
    check(&g, DynamicAbility::Pump, "pump");
    let before = g.runner.credits;
    g.apply(copy.clone()).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.runner.credits, before);
    g.apply(Action::Runner(runner::Choice::Amount(1))).unwrap();
    let mut decline = restore(&g);
    decline.apply(Encounter(Choice::Done)).unwrap();
    assert_eq!(decline.runner.credits, before - 1);
    assert_eq!(strength(&decline, uid), Some(1));
    assert!(!active(&decline).unwrap().subs[0].broken);
    check(&decline, DynamicAbility::Break, "break");
    let mut take = restore(&g);
    take.apply(Encounter(Choice::Sub(0))).unwrap();
    assert_eq!(take.runner.credits, before - 1);
    assert_eq!(active(&take).unwrap().subs[0].by, Some(uid));
}

#[test]
fn a_combined_activation_changes_mode_when_it_can_already_break() {
    for (wall, mode) in [("ice_wall", "break"), ("palisade", "pump")] {
        let mut g = table();
        install(&mut g, wall);
        let uid = install(&mut g, "paperclip");
        encounter(&mut g, "hq");
        let g = restore(&g);
        let menu = g.actions();
        let index = menu
            .iter()
            .position(|a| {
                matches!(a,
                    Encounter(Choice::Pump { uid: id, .. }) if *id == uid
                )
            })
            .unwrap();
        let seat = g.observe(Runner, &menu).unwrap();
        assert_eq!(seat.offers[index].playback_ability_mode(), Some(mode));
    }
}

#[test]
fn matching_ice_allows_install_from_heap_without_a_click_and_boost_can_decline_the_break() {
    for (print, wall, cost, boost) in [
        ("paperclip", "ice_wall", 1, 1),
        ("black_orchestra", "enigma", 3, 2),
        ("mkultra", "rototurret", 3, 2),
    ] {
        let mut g = table();
        g.pool_version = 6;
        g.manual_windows = [false; 2];
        install(&mut g, wall);
        let mut discarded = g.runner.deck.pop().unwrap();
        discarded.id = crate::id(print).unwrap();
        discarded.faceup = true;
        let source = discarded.uid;
        g.runner.discard.push(discarded);
        g.runner.clicks = 1;
        encounter(&mut g, "hq");
        let mut g = restore(&g);
        assert_eq!(g.runner.clicks, 0);
        g.apply(Action::Runner(runner::Choice::Confirm(true)))
            .unwrap();
        assert_eq!(g.runner.clicks, 0);
        assert!(g.rig.iter().any(|p| p.uid == source && p.faceup));
        let balance = g.runner.credits;
        let before = strength(&g, source).unwrap();
        if print == "paperclip" {
            g.apply(Encounter(Choice::Pump {
                uid: source,
                cost: 0,
                amount: 0,
            }))
            .unwrap();
            g = restore(&g);
            g.apply(Action::Runner(runner::Choice::Amount(1))).unwrap();
        } else {
            g.apply(Encounter(Choice::Pump {
                uid: source,
                cost,
                amount: boost,
            }))
            .unwrap();
        }
        let mut g = restore(&g);
        assert_eq!(g.runner.credits, balance - cost);
        assert_eq!(strength(&g, source), Some(before + boost));
        g.apply(Encounter(Choice::Done)).unwrap();
        assert!(active(&g).unwrap().subs.iter().all(|sub| !sub.broken));
        assert_eq!(strength(&g, source), Some(before + boost));
    }
}

#[test]
fn manual_boost_reads_the_paid_sources_instead_of_available_stealth() {
    let mut g = table();
    install(&mut g, "ice_wall");
    let source = install(&mut g, "blackat");
    let battery = install(&mut g, "penumbral_toolkit");
    g.piece_mut(battery).unwrap().credits = 3;
    g.manual_funding[Runner as usize] = true;
    encounter(&mut g, "hq");
    let strength_before = strength(&g, source).unwrap();
    g.apply(Encounter(Choice::Pump {
        uid: source,
        cost: 2,
        amount: 1,
    }))
    .unwrap();
    let mut pool = restore(&g);
    pool.apply(Action::Funding(0)).unwrap();
    assert_eq!(strength(&pool, source), Some(strength_before + 1));
    let mut hosted = restore(&g);
    hosted.apply(Action::Funding(1)).unwrap();
    assert_eq!(strength(&hosted, source), Some(strength_before + 2));
}

#[test]
fn a_grip_payment_can_lower_the_memory_limit_before_the_next_break() {
    use runner::Choice::{Pick, Trash};
    let mut g = table();
    install(&mut g, "bastion");
    install(&mut g, "reboot_ekomind");
    let source = install(&mut g, "reboot_faust");
    let retained = install(&mut g, "mimic");
    let overflow = ["medium", "medium", "reboot_faust"].map(|p| install(&mut g, p));
    encounter(&mut g, "hq");
    assert_eq!((runner::memory(&g), runner::max_memory(&g)), (5, 5));
    g.apply(Encounter(Choice::Pump {
        uid: source,
        cost: 0,
        amount: 2,
    }))
    .unwrap();
    for i in 0..3 {
        assert_eq!(g.runner.hand.len(), 5);
        g.apply(Action::Runner(Pick(g.runner.hand[i].uid))).unwrap();
    }
    // CR 9.11.1a and 10.3.1e. The cost is paid, but the checkpoint
    // precedes the boost and any further paid ability.
    let mut g = restore(&g);
    let activate = Encounter(Choice::Interface(source));
    assert_eq!(strength(&g, source), Some(2));
    assert_eq!((runner::memory(&g), runner::max_memory(&g)), (5, 2));
    assert_eq!(g.actions().len(), 5);
    assert!(g.actions().contains(&Action::Runner(Trash(source))));
    assert!(g.actions().contains(&Action::Runner(Trash(retained))));
    let mut lost = restore(&g);
    for uid in [source, overflow[0], overflow[1]] {
        lost.apply(Action::Runner(Trash(uid))).unwrap();
        lost = restore(&lost);
    }
    assert_eq!(lost.runner.hand.len(), 2);
    assert!(lost.runner.discard.iter().any(|p| p.uid == source));
    assert!(
        !lost
            .run
            .as_ref()
            .unwrap()
            .boosts
            .iter()
            .any(|(id, _)| *id == source)
    );
    for uid in overflow {
        assert_eq!(strength(&g, source), Some(2));
        assert!(!g.actions().contains(&activate));
        g.apply(Action::Runner(Trash(uid))).unwrap();
        g = restore(&g);
    }
    assert_eq!((runner::memory(&g), runner::max_memory(&g)), (2, 2));
    assert_eq!(g.runner.hand.len(), 2);
    assert_eq!(strength(&g, source), Some(4));
    assert!(g.actions().contains(&activate));
}

#[test]
fn a_printed_grip_pump_expires_when_its_breaker_pays_the_memory_shortfall() {
    use runner::Choice::{Pick, Trash};
    let mut g = table();
    install(&mut g, "ice_wall");
    install(&mut g, "reboot_ekomind");
    let source = install(&mut g, "audrey_v2");
    let other = install(&mut g, "mimic");
    while runner::memory(&g) < runner::max_memory(&g) {
        install(&mut g, "medium");
    }
    encounter(&mut g, "hq");
    let base = strength(&g, source).unwrap();
    let card = g.runner.hand[0].uid;
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Runner(Pick(card))).unwrap();
    for mut paid in [restore(&g), g] {
        assert!(paid.runner.discard.iter().any(|p| p.uid == card));
        assert_eq!(strength(&paid, source), Some(base));
        let mut keep = restore(&paid);
        keep.apply(Action::Runner(Trash(other))).unwrap();
        assert_eq!(strength(&keep, source), Some(base + 3));
        paid.apply(Action::Runner(Trash(source))).unwrap();
        assert!(paid.runner.discard.iter().any(|p| p.uid == source));
        assert!(
            !active(&paid)
                .unwrap()
                .boosts
                .iter()
                .any(|(uid, _)| *uid == source)
        );
        assert_eq!(paid.runner.hand.len(), 4);
    }
}

#[test]
fn grip_payment_waits_for_the_entire_batch_and_uses_the_printed_cost() {
    for (print, price) in [("faust", 1), ("reboot_faust", 3)] {
        let mut g = table();
        install(&mut g, "ice_wall");
        let source = install(&mut g, print);
        encounter(&mut g, "hq");
        let strength_before = strength(&g, source).unwrap();
        let cards: Vec<_> = g.runner.hand.iter().take(price).map(|p| p.uid).collect();
        g.apply(Encounter(Choice::Pump {
            uid: source,
            cost: 0,
            amount: 2,
        }))
        .unwrap();
        for uid in cards {
            let mut restored = restore(&g);
            assert_eq!(restored.runner.hand.len(), 5);
            assert_eq!(strength(&restored, source), Some(strength_before));
            restored
                .apply(Action::Runner(runner::Choice::Pick(uid)))
                .unwrap();
            g = restored;
        }
        assert_eq!(g.runner.discard.len(), price);
        assert_eq!(strength(&g, source), Some(strength_before + 2));
        g.apply(Encounter(Choice::Interface(source))).unwrap();
        let uid = g.runner.hand[0].uid;
        g.apply(Action::Runner(runner::Choice::Pick(uid))).unwrap();
        assert!(active(&g).unwrap().subs[0].broken);
        assert_eq!(g.runner.discard.len(), price + 1);
    }
}

#[test]
fn trashing_an_installed_card_only_breaks_a_subroutine_that_ends_the_run() {
    let mut g = table();
    install(&mut g, "enigma");
    let source = install(&mut g, "endless_hunger");
    let sacrifice = install(&mut g, "daily_casts");
    encounter(&mut g, "hq");
    g.apply(Encounter(Choice::Interface(source))).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(sacrifice)))
        .unwrap();
    let subs = &active(&g).unwrap().subs;
    assert!(!subs[0].broken);
    assert!(subs[1].broken);
    assert!(g.runner.discard.iter().any(|p| p.uid == sacrifice));
}

#[test]
fn a_single_payment_breaks_exactly_x_rows_and_consumes_one_copy_or_run_limit() {
    for print in ["utae", "matryoshka"] {
        let mut g = table();
        g.pool_version = 6;
        let ice = install(&mut g, "enigma");
        let source = install(&mut g, print);
        if print == "matryoshka" {
            // The combined action window also offers paid boosts before any copies are hosted.
            g.combined = true;
            assert!(g.actions().contains(&Encounter(Choice::Pump {
                uid: source,
                cost: 1,
                amount: 1
            })));
            g.combined = false;
            assert!(!g.actions().contains(&Action::Ability {
                uid: source,
                index: 0
            }));
            g.runner.hand[0].id = crate::id(print).unwrap();
            g.apply(Action::Ability {
                uid: source,
                index: 0,
            })
            .unwrap();
            assert!(g.hosted.iter().any(|p| p.host == Some(source) && p.faceup));
            g.apply(Action::Continue).unwrap();
            g.apply(Action::Continue).unwrap();
        }
        encounter(&mut g, "hq");
        while strength(&g, source).unwrap() < strength(&g, ice).unwrap() {
            g.apply(Encounter(Choice::Pump {
                uid: source,
                cost: 1,
                amount: 1,
            }))
            .unwrap();
        }
        let pool = g.runner.credits;
        let buy = |count: u8| {
            Encounter(Choice::PerRow {
                uid: source,
                index: usize::from(print == "matryoshka"),
                cost: i16::from(count),
                count: usize::from(count),
            })
        };
        let mut one = restore(&g);
        one.apply(buy(1)).unwrap();
        one.apply(Encounter(Choice::Sub(0))).unwrap();
        pass(&mut one, Window::EncounterIce);
        assert!(!one.actions().contains(&buy(1)));
        g.apply(buy(2)).unwrap();
        assert_eq!(g.runner.credits, pool - 2);
        let mut g = restore(&g);
        g.apply(Encounter(Choice::Sub(0))).unwrap();
        // The last required row is forced, with no opportunity to stop early.
        assert!(active(&g).unwrap().subs.iter().all(|sub| sub.broken));
        if print == "matryoshka" {
            assert!(g.hosted.iter().any(|p| p.host == Some(source) && !p.faceup));
        } else {
            assert!(
                active(&g)
                    .unwrap()
                    .run_effects()
                    .activated
                    .contains(&source)
            );
        }
    }
}

#[test]
fn a_mixed_boost_pays_one_stealth_credit_then_allocates_the_balance() {
    for (print, price, boost) in [("houdini", 2, 4), ("blackstone", 3, 4), ("fawkes", 3, 3)] {
        let mut g = table();
        let ice = install(&mut g, "ice_wall");
        let source = install(&mut g, print);
        let battery = install(&mut g, "penumbral_toolkit");
        g.manual_funding[Runner as usize] = true;
        encounter(&mut g, "hq");
        let start = strength(&g, source).unwrap();
        let pool = g.runner.credits;
        let action = if print == "fawkes" {
            Encounter(Choice::Pump {
                uid: source,
                cost: 0,
                amount: 0,
            })
        } else {
            Encounter(Choice::Pump {
                uid: source,
                cost: price,
                amount: boost,
            })
        };
        assert!(!g.actions().contains(&action));
        g.piece_mut(battery).unwrap().credits = 3;
        g.begin_recording();
        g.apply(action).unwrap();
        if print == "fawkes" {
            let mut variable = restore(&g);
            variable.begin_recording();
            variable
                .apply(Action::Runner(runner::Choice::Amount(price)))
                .unwrap();
            g = variable;
        }
        let first = g
            .activity()
            .events
            .iter()
            .find(|entry| {
                matches!(entry.fact, crate::Occurrence::Credits(t)
                if t.delta == -1 && t.purpose == Some(crate::PaymentReason::Ability {
                    source, stealth: true,
                }))
            })
            .unwrap();
        let (payment, origin) = (first.id, first.origin);
        let mut g = restore(&g);
        assert_eq!(g.piece(battery).unwrap().credits, 2);
        assert_eq!(strength(&g, source), Some(start));
        assert!(g.funding.is_some());
        let mut later = restore(&g);
        let owner = later.open_attack().unwrap();
        current(&mut later).unwrap().owner = owner;
        later.apply(Action::Funding(0)).unwrap();
        assert_eq!(later.runner.credits, pool - (price - 1));
        assert_eq!(later.piece(battery).unwrap().credits, 2);
        assert_eq!(strength(&later, source), Some(start));
        g.begin_recording();
        g.apply(Action::Funding(0)).unwrap();
        assert_eq!(g.runner.credits, pool - (price - 1));
        assert_eq!(g.piece(battery).unwrap().credits, 2);
        assert_eq!(strength(&g, source), Some(start + boost));
        assert_eq!(g.run.as_ref().unwrap().ice, Some(ice));
        let funded = g
            .activity()
            .events
            .iter()
            .filter(|e| e.parent == Some(payment) && e.origin == origin)
            .map(|e| &e.fact)
            .collect::<Vec<_>>();
        assert!(
            matches!(funded.as_slice(),
                [crate::Occurrence::Credits(t), crate::Occurrence::Boost { source: card, .. }]
                    if t.delta == 1 - price && card.uid == source
            ),
            "{print}: {funded:?}"
        );
    }
}

#[test]
fn last_power_and_threat_removal_bypass_are_independent_choices() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let tool = install(&mut g, "malandragem");
    g.piece_mut(tool).unwrap().power = 2;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    assert!(!g.actions().contains(&Encounter(Choice::BypassRemove)));
    let signed =
        |g: &Game| serde_json::to_vec(&g.offer_terms(&Encounter(Choice::BypassPower))).unwrap();
    let mut spent = restore(&g);
    assert_eq!(signed(&spent), signed(&g));
    spent.apply(Encounter(Choice::BypassPower)).unwrap();
    assert_eq!(spent.piece(tool).unwrap().power, 1);
    assert_eq!(spent.piece(tool).unwrap().used, Some(spent.serial));
    assert_eq!(active(&spent).unwrap().bypassed, Some(ice));
    let mut last = restore(&g);
    last.piece_mut(tool).unwrap().power = 1;
    assert_ne!(
        signed(&last),
        signed(&g),
        "removing the source needs fresh consent"
    );
    last.apply(Encounter(Choice::BypassPower)).unwrap();
    assert!(last.runner.removed.iter().any(|p| p.uid == tool));

    g.corp.points = 4;
    let serial = g.serial;
    g.piece_mut(tool).unwrap().used = Some(serial);
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Encounter(Choice::BypassPower)));
    g.apply(Encounter(Choice::BypassRemove)).unwrap();
    assert!(g.runner.removed.iter().any(|p| p.uid == tool));
}

#[test]
fn a_power_trash_uses_the_printed_cost_and_only_stealth_credits() {
    let mut g = table();
    let source = install(&mut g, "lampades");
    let budget = install(&mut g, "penumbral_toolkit");
    g.piece_mut(source).unwrap().power = 2;
    g.piece_mut(budget).unwrap().credits = 4;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let target = g.accessed_card().unwrap();
    let cost = g.piece(target).unwrap().id.card().cost.unwrap();
    assert_eq!(cost, 5);
    let steal = Encounter(Choice::TrashWithStealth { uid: source, cost });
    assert!(!g.actions().contains(&steal));
    g.piece_mut(budget).unwrap().credits = cost + 1;
    let mut g = restore(&g);
    let pool = g.runner.credits;
    assert_eq!(action(&g, &steal)["creditCost"], cost);
    g.apply(steal).unwrap();
    assert_eq!(g.runner.credits, pool);
    assert_eq!(g.piece(budget).unwrap().credits, 1);
    assert_eq!(g.piece(source).unwrap().power, 1);
    assert!(g.corp.discard.iter().any(|p| p.uid == target));
}

#[test]
fn the_first_stealth_reaction_sees_the_whole_access_cost() {
    use runner::{
        Choice::Mode,
        Mode::{Draw, Load},
    };

    let mut start = table();
    let source = install(&mut start, "lampades");
    let first = install(&mut start, "penumbral_toolkit");
    let other = install(&mut start, "net_mercur");
    start.piece_mut(source).unwrap().power = 2;
    start.apply(Action::Run("rd".into())).unwrap();
    pass(&mut start, Window::Access);
    let target = start.accessed_card().unwrap();
    let trash = Encounter(Choice::TrashWithStealth {
        uid: source,
        cost: 5,
    });
    let credits = |g: &Game| [first, other].map(|u| g.piece(u).unwrap().credits);
    // A meaningful choice between Stealth accounts needs consent even
    // with review off. A single eligible account can settle immediately.
    for (manual, balances, recording) in [
        (false, [6, 0], false),
        (false, [6, 0], true),
        (false, [4, 4], false),
        (true, [4, 4], false),
        (true, [4, 4], true),
    ] {
        let mut g = start.clone();
        g.manual_windows[Runner as usize] = manual;
        g.manual_funding[Runner as usize] = manual;
        g.piece_mut(first).unwrap().credits = balances[0];
        g.piece_mut(other).unwrap().credits = balances[1];
        let left = balances.iter().sum::<i16>() - 5;
        let mut leave = restore(&g);
        leave.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(credits(&leave), balances);
        assert_eq!(leave.piece(source).unwrap().power, 2);
        let apply = |g: &mut Game, action| {
            if recording {
                g.begin_recording();
            }
            g.apply(action).unwrap();
        };
        apply(&mut g, trash.clone());
        if balances[1] > 0 {
            assert_eq!(credits(&g), balances);
            assert_eq!(g.piece(source).unwrap().power, 2);
            assert!(g.actions().contains(&Action::Funding(2)));
            g = restore(&g);
            apply(&mut g, Action::Funding(2));
            if g.funding.is_some() {
                g = restore(&g);
                apply(&mut g, Action::Funding(3));
            }
            let mut split = credits(&g);
            split.sort();
            assert_eq!(split, [1, 2]);
        }
        // The first observer has control. Both seats see the completed
        // price even though only the Runner can choose how to respond.
        for observed in [&g, &restore(&g)] {
            for seat in [Corp, Runner] {
                let board = crate::view::view(observed, seat, &observed.actions());
                let rig = board["rig"].as_array().unwrap();
                let counters = |uid| {
                    let name = observed.uid(uid);
                    &rig.iter().find(|p| p["uid"] == name).unwrap()["counters"]
                };
                assert_eq!(counters(source)["power"], 1);
                if balances[1] == 0 {
                    // A source that has never held credits has no counter.
                    assert_eq!(counters(first)["credit"], 1);
                    assert!(counters(other).get("credit").is_none());
                } else {
                    let mut split =
                        [first, other].map(|uid| counters(uid)["credit"].as_i64().unwrap());
                    split.sort();
                    assert_eq!(split, [1, 2]);
                }
                let decisions = board["actions"].as_array().map_or(0, Vec::len);
                assert_eq!(decisions, if seat == Corp { 0 } else { 2 });
            }
        }
        // Simulate another effect closing this access and moving its
        // target while the observer owns the prompt. Never hit the new
        // top card, refund a component or treat the move as a trash.
        let mut moved = g.clone();
        crate::run::finish_access(&mut moved, target).unwrap();
        let card = moved.take(target).unwrap();
        moved.corp.hand.push(card);
        let next = moved.corp.deck.first().map(|p| p.uid);
        let mut moved = restore(&moved);
        moved.apply(Action::Runner(Mode(Draw))).unwrap();
        assert!(moved.corp.hand.iter().any(|p| p.uid == target));
        assert_eq!(moved.corp.deck.first().map(|p| p.uid), next);
        assert_eq!(moved.corp.discard.len(), g.corp.discard.len());
        assert_eq!(credits(&moved).iter().sum::<i16>(), left);
        assert_eq!(moved.piece(source).unwrap().power, 1);

        // An older save taken at this very choice has the credit debit,
        // but its continuation still owns the counter. Preserve that debt.
        let mut legacy = g.clone();
        legacy.piece_mut(source).unwrap().power = 2;
        use crate::effects::Task;
        let pending = legacy
            .queue
            .iter_mut()
            .find(|t| matches!(t, Task::PaidAbilityTrash(id) if *id == target))
            .unwrap();
        *pending = Task::PowerTrashAccess {
            source,
            target,
            credits: 5,
            retired: false,
        };
        // In an earlier split the source could also disappear or lose
        // its last counter during the spending window. Never charge a card
        // in grip, award a free trash or refund the Stealth credits.
        for (moved, reinstalled) in [(false, false), (true, false), (true, true)] {
            let mut short = restore(&legacy);
            if moved {
                let mut card = short.take(source).unwrap();
                if reinstalled {
                    card.faceup = true;
                    card.power = 2;
                    short.rig.push(card);
                } else {
                    short.runner.hand.push(card);
                }
            } else {
                short.piece_mut(source).unwrap().power = 0;
            }
            let power = short.piece(source).unwrap().power;
            let mut short = restore(&short);
            apply(&mut short, Action::Runner(Mode(Draw)));
            assert_eq!(credits(&short).iter().sum::<i16>(), left);
            assert_eq!(short.piece(source).unwrap().power, power);
            assert_eq!(short.corp.deck.first().unwrap().uid, target);
            assert!(short.accessed_card().is_none());
            assert!(!short.corp.discard.iter().any(|p| p.uid == target));
        }
        let mut legacy = restore(&legacy);
        legacy.apply(Action::Runner(Mode(Draw))).unwrap();
        assert_eq!(credits(&legacy).iter().sum::<i16>(), left);
        assert_eq!(legacy.piece(source).unwrap().power, 1);
        assert_eq!(
            legacy
                .corp
                .discard
                .iter()
                .filter(|p| p.uid == target)
                .count(),
            1
        );
        for choice in [Draw, Load] {
            let action = Action::Runner(Mode(choice));
            assert!(g.actions().contains(&action), "{:?}", g.actions());
            for mut after in [g.clone(), restore(&g)] {
                assert_eq!(credits(&after).iter().sum::<i16>(), left);
                assert_eq!(after.piece(source).unwrap().power, 1);
                assert_eq!(after.accessed_card(), Some(target));
                assert!(after.corp.deck.iter().any(|p| p.uid == target));
                apply(&mut after, action.clone());
                assert_eq!(after.piece(source).unwrap().power, 1);
                assert_eq!(after.runner.credits, start.runner.credits);
                assert_eq!(
                    credits(&after).iter().sum::<i16>(),
                    left + i16::from(choice == Load)
                );
                assert_eq!(
                    after
                        .corp
                        .discard
                        .iter()
                        .filter(|p| p.uid == target)
                        .count(),
                    1
                );
            }
        }
    }
}

#[test]
fn grappling_hook_pays_for_every_tag_granted_row_before_break_income() {
    let mut g = table();
    let ice = install(&mut g, "starlit_knight");
    install(&mut g, "henry_phillips");
    let hook = install(&mut g, "grappling_hook");
    install(&mut g, "obelus");
    let agenda = install(&mut g, "armored_servers");
    let mut scored = g.take(agenda).unwrap();
    scored.faceup = true;
    scored.rezzed = false;
    scored.agenda = 1;
    g.corp.scored.push(scored);
    g.corp.points = 4;
    g.runner.tags = 256;
    while g.runner.hand.len() < 257 {
        let card = g.create_copy(id("sure_gamble").unwrap()).unwrap();
        g.runner.hand.push(card);
    }
    encounter(&mut g, "hq");
    assert_eq!(active(&g).unwrap().subs.len(), 258);
    g.side = Corp;
    g.apply(Action::Ability {
        uid: agenda,
        index: 0,
    })
    .unwrap();
    g.side = Runner;
    let before = g.corp.credits;
    let keep = Encounter(Choice::KeepSub {
        uid: hook,
        except: 0,
    });
    assert!(g.actions().contains(&keep));
    g.begin_recording();
    g.apply(keep).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == hook));
    assert!(g.activity().events.iter().any(|e| matches!(
        &e.fact,
        crate::Occurrence::Broken { source, ice: target, indices, live: 1, .. }
            if source.uid == hook && target.uid == ice && indices.iter().copied().eq(1..258)
    )));
    let mut g = restore(&g);
    let picks: Vec<_> = g
        .runner
        .hand
        .iter()
        .map(|p| Action::Select(p.uid))
        .collect();
    for pick in picks {
        assert_eq!(g.corp.credits, before);
        g.apply(pick).unwrap();
    }
    assert!(g.runner.hand.is_empty());
    assert_eq!(g.corp.credits, before + 2 * 257);
    let rows = &active(&g).unwrap().subs;
    assert!(!rows[0].broken);
    assert!(rows[1..].iter().all(|s| s.broken && s.by == Some(hook)));
}

#[test]
fn a_negative_strength_breaker_does_not_quote_an_unaffordable_tag_based_gap() {
    use runner::Pending;
    let mut g = table();
    let ice = install(&mut g, "resistor");
    let exact = install(&mut g, "atman");
    let temporary = install(&mut g, "mammon");
    let variable = install(&mut g, "fawkes");
    g.runner.tags = 40_000;
    encounter(&mut g, "hq");
    let agenda = install(&mut g, "stegodon_mk_iv");
    let scored = g.take(agenda).unwrap();
    g.corp.scored.push(scored);
    current(&mut g).unwrap().run_effects_mut().derezzed_ice = true;
    g.side = Runner;
    assert_eq!(strength(&g, ice), Some(i16::MAX));
    assert_eq!(strength(&g, exact), Some(-2));
    let amount = |n| Some(Action::Runner(runner::Choice::Amount(n)));
    g.runner_pending = Some(Pending::BuyPower { source: exact });
    assert_eq!(g.breaker_amount_hint(), amount(6));
    g.runner_pending = Some(Pending::BuyPower { source: temporary });
    assert_eq!(g.breaker_amount_hint(), amount(0));
    g.runner_pending = Some(Pending::VariablePump {
        source: variable,
        from: variable,
    });
    assert_eq!(g.breaker_amount_hint(), None);
}

#[test]
fn a_protected_break_names_the_trashed_hook_and_resumes_only_unprotected_rows() {
    let mut g = table();
    install(&mut g, "heimdall_1_0");
    let guard = install(&mut g, "tyrs_hand");
    let spare = install(&mut g, "grappling_hook");
    let source = install(&mut g, "grappling_hook");
    encounter(&mut g, "hq");
    g.apply(Encounter(Choice::KeepSub {
        uid: source,
        except: 1,
    }))
    .unwrap();
    assert!(g.rig.iter().any(|p| p.uid == spare));
    assert!(g.runner.discard.iter().any(|p| p.uid == source));

    let mut resume = restore(&g);
    let options = resume
        .actions()
        .into_iter()
        .filter_map(|a| {
            let row = action(&resume, &a);
            let i = row["protectSub"].as_u64()?;
            assert_eq!(row["breakingCard"], resume.uid(source));
            Some((i, a))
        })
        .collect::<Vec<_>>();
    assert_eq!(options.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 2]);
    assert!(resume.breaking_card(1).is_none());
    let broken = |g: &Game| {
        active(g)
            .unwrap()
            .subs
            .iter()
            .map(|s| s.broken)
            .collect::<Vec<_>>()
    };
    resume.apply(options[1].1.clone()).unwrap();
    assert_eq!(broken(&resume), [true, false, false]);
    assert!(resume.corp.discard.iter().any(|p| p.uid == guard));

    // Moving the selected printed rows while prevention is pending must
    // not offer protection of a newly inserted row or the original exception.
    let mut shifted = restore(&g);
    install(&mut shifted, "warden_fatuma");
    crate::run::encounter::refresh_rows(&mut shifted).unwrap();
    let mut shifted = restore(&shifted);
    let targets = shifted
        .actions()
        .into_iter()
        .filter_map(|a| action(&shifted, &a)["protectSub"].as_u64().map(|i| (i, a)))
        .collect::<Vec<_>>();
    assert_eq!(targets.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [1, 3]);
    assert!(shifted.breaking_card(0).is_none());
    assert!(shifted.breaking_card(2).is_none());
    shifted.apply(targets[1].1.clone()).unwrap();
    assert_eq!(broken(&shifted), [false, true, false, false]);

    // A private copy cannot be linked even if a mark still shows its face.
    let mut private = restore(&g);
    let card = private.runner.discard.pop().unwrap();
    private.runner.hand.push(card);
    assert!(
        action(&private, &options[0].1)
            .get("breakingCard")
            .is_none()
    );
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(broken(&g), [true, false, true]);
}

#[test]
fn a_broken_subroutine_still_names_a_legal_exception_for_a_paid_trash() {
    let mut g = table();
    install(&mut g, "enigma");
    let hook = install(&mut g, "grappling_hook");
    encounter(&mut g, "hq");
    let leave = |except| Encounter(Choice::KeepSub { uid: hook, except });
    assert!(g.actions().contains(&leave(1)));
    current(&mut g).unwrap().subs[0].broken = true;
    let mut g = restore(&g);
    assert!(!g.actions().contains(&leave(1)));
    assert!(g.actions().contains(&leave(0)));
    let row = action(&g, &leave(0));
    assert_eq!(row["exceptSub"], 0);
    assert_eq!(row["terms"]["detail"]["key"], "Broken");
    g.apply(leave(0)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == hook));
    let run = active(&g).unwrap();
    assert_eq!(run.subs[0].by, None);
    assert_eq!(run.subs[1].by, Some(hook));
}

fn hook_draw(except: usize, guard: bool) -> (Game, Uid, Uid, Action, crate::Origin) {
    let mut g = table();
    install(&mut g, "heimdall_1_0");
    let warden = install(&mut g, "warden_fatuma");
    if guard {
        install(&mut g, "tyrs_hand");
    }
    install(&mut g, "reaver");
    install(&mut g, "the_class_act");
    let hook = install(&mut g, "grappling_hook");
    encounter(&mut g, "hq");
    assert_eq!(active(&g).unwrap().subs.len(), 4);
    g.begin_recording();
    g.apply(Encounter(Choice::KeepSub { uid: hook, except }))
        .unwrap();
    let mut receipts = g.activity().events.iter().filter_map(|e| {
        matches!(e.fact, crate::Occurrence::Trash { card, .. } if card.uid == hook)
            .then_some(e.origin)
    });
    let cost = receipts.next().unwrap();
    assert!(receipts.next().is_none());
    assert!(g.has_paid_exception());
    assert!(super::plans::broken(&g).is_empty());
    let bottom = Action::Select(g.runner.deck[0].uid);
    assert!(g.actions().contains(&bottom));
    (g, hook, warden, bottom, cost)
}

#[test]
fn a_lost_hook_exception_reopens_only_the_paid_choice_then_protects_the_announced_rows() {
    use super::plans::broken;
    let (g, hook, warden, bottom, cost) = hook_draw(0, true);
    let mut g = restore(&g);
    // Exercise a grant disappearing during the real Reaver/Class Act pause.
    g.derez(warden).unwrap();
    let mut private = restore(&g);
    let card = private.runner.discard.pop().unwrap();
    assert_eq!(card.uid, hook);
    private.runner.hand.push(card);
    private.apply(bottom.clone()).unwrap();
    let runner = crate::view::view(&private, Runner, &private.actions());
    assert_eq!(runner["focus"]["id"], "heimdall_1_0");
    let peer = crate::view::view(&private, Corp, &[]);
    assert!(peer["focus"].is_null());
    g.apply(bottom).unwrap();
    assert!(broken(&g).is_empty());
    assert!(g.has_paid_exception());
    let keep = |i| Encounter(Choice::KeepPaid(i));
    assert_eq!(g.actions(), [keep(0), keep(1), keep(2)]);
    let mut g = restore(&g);
    let menu = g.actions();
    let actor = g.observe(Runner, &menu).unwrap();
    assert!(g.observe(Corp, &menu).is_err());
    for row in actor.offers {
        assert_eq!(row.sub_operation, Some(crate::terms::RowAction::KeepPaid));
        assert!(row.sub_index.is_none() && row.card.is_none());
        let wire = serde_json::to_value(row).unwrap();
        assert_eq!(wire["sub_operation"], "keep-paid");
    }
    let offer = action(&g, &keep(1));
    assert_eq!(offer["kind"], "choice");
    assert!(offer.get("card").is_none() && offer.get("exceptSub").is_none());
    assert!(offer.get("terms").is_none());
    g.apply(keep(1)).unwrap();
    assert!(!g.has_paid_exception());
    assert_eq!(g.side, Corp);
    assert!(g.breaking_card(0).is_some() && g.breaking_card(2).is_some());
    assert!(g.breaking_card(1).is_none());
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(0),
    ))
    .unwrap();
    assert_eq!(broken(&g), [2]);
    assert_eq!(active(&g).unwrap().subs[2].by, Some(hook));
    assert_eq!(g.runner.discard.iter().filter(|p| p.uid == hook).count(), 1);
    let reports = g
        .activity()
        .events
        .iter()
        .filter_map(|e| {
            matches!(&e.fact, crate::Occurrence::Broken { indices, .. } if indices == &[2])
                .then_some(e.origin)
        })
        .collect::<Vec<_>>();
    assert_eq!(reports, [cost]);
    assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
}

#[test]
fn a_paid_hook_follows_a_shifted_exception_but_never_a_later_encounter_even_on_import() {
    use crate::effects::Task;
    let (g, hook, warden, bottom, _) = hook_draw(2, false);
    let run = active(&g).unwrap();
    let (ice, except) = (run.ice.unwrap(), run.row_id(2).unwrap());
    for legacy in [false, true] {
        let mut pending = restore(&g);
        if legacy {
            let task = pending
                .queue
                .iter_mut()
                .find(|t| matches!(t, Task::PaidActivation(_)))
                .unwrap();
            *task = Task::BreakExcept {
                source: hook,
                ice,
                except,
            };
            assert!(!pending.has_paid_exception());
        }
        // The queued instruction is below a nested encounter. Even an
        // older save must bind it to the interrupted parent on import.
        forced::encounter_ice(&mut pending, ice).unwrap();
        assert_eq!(active(&pending).unwrap().row_index(except), None);
        pending = restore(&pending);
        assert!(pending.has_paid_exception());
        forced::resume(&mut pending).unwrap();
        assert_eq!(active(&pending).unwrap().row_index(except), Some(2));
        let mut shifted = restore(&pending);
        shifted.derez(warden).unwrap();
        shifted.apply(bottom.clone()).unwrap();
        assert_eq!(super::plans::broken(&shifted), [0, 2]);
        assert_eq!(active(&shifted).unwrap().row_index(except), Some(1));
        assert!(!shifted.has_paid_exception());

        let later = current(&mut pending).unwrap();
        later.run_effects_mut().encounters += 1;
        later.encounter_index = later.run_effects().encounters;
        let mut pending = restore(&pending);
        pending.apply(bottom.clone()).unwrap();
        assert!(super::plans::broken(&pending).is_empty());
        assert!(!pending.has_paid_exception());
        assert!(pending.runner.discard.iter().any(|p| p.uid == hook));
    }
}

#[test]
fn a_lost_hook_exception_with_only_one_result_does_not_prompt_or_repay() {
    let (mut g, hook, warden, bottom, _) = hook_draw(0, false);
    // Both other exceptions are already broken and yield the same target.
    let r = current(&mut g).unwrap();
    r.subs[1].broken = true;
    r.subs[2].broken = true;
    g.derez(warden).unwrap();
    let mut g = restore(&g);
    g.apply(bottom).unwrap();
    let r = active(&g).unwrap();
    assert_eq!(r.phase, Window::EncounterIce);
    assert_eq!(
        r.subs.iter().map(|s| s.by).collect::<Vec<_>>(),
        [None, None, Some(hook)]
    );
    assert!(!g.has_paid_exception());
}

#[test]
fn losing_an_announced_hook_target_does_not_reopen_the_exception_or_break_a_new_row() {
    let (mut g, _, warden, bottom, _) = hook_draw(2, true);
    g.apply(bottom).unwrap();
    assert_eq!(g.side, Corp);
    assert!(g.breaking_card(0).is_some());
    assert!(g.breaking_card(2).is_none());

    let mut lost = restore(&g);
    lost.derez(warden).unwrap();
    lost.begin_recording();
    lost.apply(Action::Answer(false)).unwrap();
    assert_eq!(super::plans::broken(&lost), [0, 2]);
    assert!(lost.activity().events.iter().any(|e| matches!(&e.fact,
        crate::Occurrence::Broken { indices, .. } if indices == &[0, 2]
    )));

    // Once Tyr's Hand has seen the announced rows, even another instance
    // of the same grant is a different target.
    let mut g = restore(&g);
    let original = active(&g).unwrap().row_id(0).unwrap();
    g.derez(warden).unwrap();
    crate::run::encounter::refresh_rows(&mut g).unwrap();
    g.rez(warden, 0).unwrap();
    crate::run::encounter::refresh_rows(&mut g).unwrap();
    assert_ne!(active(&g).unwrap().row_id(0), Some(original));
    let mut g = restore(&g);
    assert!(g.breaking_card(0).is_none());
    assert!(g.breaking_card(1).is_some() && g.breaking_card(3).is_some());
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(super::plans::broken(&g), [1, 3]);
    assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
}

#[test]
fn choosing_a_new_host_pays_only_after_a_fresh_legal_target() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let other = install(&mut g, "enigma");
    let source = install(&mut g, "ika");
    g.piece_mut(source).unwrap().host = Some(ice);
    g.phase = crate::Phase::Response;
    let activate = Action::Ability {
        uid: source,
        index: 0,
    };
    g.runner.credits = 1;
    assert!(!g.actions().contains(&activate));
    g.runner.credits = 2;
    g.apply(activate).unwrap();
    let mut g = restore(&g);
    let pick = |uid| Action::Runner(runner::Choice::Pick(uid));
    assert_eq!(g.runner.credits, 2);
    assert!(!g.actions().contains(&pick(ice)));
    g.apply(pick(other)).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.piece(source).unwrap().host, Some(other));
}

#[test]
fn both_players_commit_to_drawing_before_either_sees_the_card() {
    let mut g = table();
    let source = install(&mut g, "umbrella");
    let host = install(&mut g, "baba_yaga");
    g.piece_mut(source).unwrap().host = Some(host);
    let ice = install(&mut g, "enigma");
    encounter(&mut g, "hq");
    assert!(full(&g, source).is_none());
    let before = (g.runner.hand.len(), g.corp.hand.len());
    // The host copies the paid text including the conditional draw, but
    // not Umbrella's separate restriction on interfacing without a trojan.
    current(&mut g)
        .unwrap()
        .break_history_mut()
        .strengthen(host, 2)
        .unwrap();
    g.apply(Encounter(Choice::Granted {
        uid: host,
        from: source,
        grant: Grant::Break {
            cost: 2,
            count: BreakLimit::Fixed(3),
        },
    }))
    .unwrap();
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    g.apply(Encounter(Choice::Done)).unwrap();
    assert_eq!(active(&g).unwrap().ice, Some(ice));
    assert_eq!(active(&g).unwrap().subs[0].by, Some(host));
    assert_eq!(g.runner.credits, 10);
    assert_eq!(g.side, Runner);
    g.apply(Action::Answer(true)).unwrap();
    let mut decline = restore(&g);
    assert_eq!(g.side, Corp);
    assert_eq!((g.runner.hand.len(), g.corp.hand.len()), before);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.runner.hand.len(), before.0 + 1);
    assert_eq!(decline.corp.hand.len(), before.1);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(
        (g.runner.hand.len(), g.corp.hand.len()),
        (before.0 + 1, before.1 + 1)
    );
}

#[test]
fn replacement_search_uses_the_trashed_cards_type_and_clears_a_declined_discount() {
    let mut g = table();
    let source = install(&mut g, "world_tree");
    let old = install(&mut g, "datasucker");
    g.runner.deck[0].id = id("corroder").unwrap();
    g.runner.deck[1].id = id("telework_contract").unwrap();
    let wanted = g.runner.deck[0].uid;
    let other = g.runner.deck[1].uid;
    g.runner.credits = 0;
    g.trigger(source, crate::Event::FirstSuccessfulRun).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let pick = |uid| Action::Runner(runner::Choice::Pick(uid));
    assert!(!g.actions().contains(&pick(source)));
    g.apply(pick(old)).unwrap();
    let mut g = restore(&g);
    assert!(g.runner.discard.iter().any(|p| p.uid == old));
    assert!(g.actions().contains(&pick(wanted)));
    assert!(!g.actions().contains(&pick(other)));
    let mut decline = restore(&g);
    decline.apply(Action::Runner(runner::Choice::Pass)).unwrap();
    assert_eq!(decline.runner_state.install_discount(), 0);
    assert!(decline.runner.deck.iter().any(|p| p.uid == wanted));
    g.apply(pick(wanted)).unwrap();
    // The replacement source is itself a program. Manual timing
    // offers the normal replacement review before paying the install.
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Keep)).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.runner_state.install_discount(), 0);
    assert!(g.rig.iter().any(|p| p.uid == wanted));
}

#[test]
fn granting_an_ice_subtype_is_optional_and_cannot_grant_a_primary_class() {
    let mut g = table();
    let source = install(&mut g, "panchatantra");
    let ice = install(&mut g, "ice_wall");
    encounter(&mut g, "hq");
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.piece(source).unwrap().used, None);
    let names = g.secondary_subtypes();
    assert!(
        names
            .iter()
            .all(|n| !matches!(*n, "barrier" | "code gate" | "sentry"))
    );
    let name = names
        .into_iter()
        .find(|n| !g.ice_has_type(g.piece(ice).unwrap(), n))
        .unwrap();
    assert!(g.apply(runner::subtype_choice("barrier")).is_err());
    g.apply(runner::subtype_choice(name)).unwrap();
    let g = restore(&g);
    assert_eq!(g.piece(source).unwrap().used, Some(g.serial));
    assert!(g.ice_has_type(g.piece(ice).unwrap(), name));
}
