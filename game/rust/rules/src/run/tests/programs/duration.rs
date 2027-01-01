use super::*;

fn quote(g: &Game, choice: &Action, expected: Option<BoostDuration>) -> serde_json::Value {
    assert!(
        g.actions().contains(choice),
        "{choice:?} in {:?}",
        g.actions()
    );
    let observed = g.observe(Runner, std::slice::from_ref(choice)).unwrap();
    assert_eq!(observed.offers[0].boost_duration, expected);
    action(g, choice)["terms"]["detail"].clone()
}

fn seizure(g: &mut Game) {
    let mut card = g.runner.hand.pop().unwrap();
    card.id = id("system_seizure").unwrap();
    g.play_card(card).unwrap();
    g.settle().unwrap();
}

#[test]
fn seizure_checks_the_turns_first_increase_even_before_the_current_enters_play() {
    for (early, expected) in [(0, BoostDuration::Run), (1, BoostDuration::Encounter)] {
        let mut g = table();
        let original = install(&mut g, "corroder");
        let other = install(&mut g, "cleaver");
        install(&mut g, "ice_wall");
        g.grant_strength(original, StrengthGrant::Turn(early))
            .unwrap();
        seizure(&mut g);
        encounter(&mut g, "hq");
        assert_eq!(restore(&g).pump_duration(other), expected);
    }
}

#[test]
fn takobi_commits_the_first_increase_to_the_target_and_keeps_it_only_for_this_run() {
    let mut g = table();
    let uid = install(&mut g, "corroder");
    let other = install(&mut g, "cleaver");
    let support = install(&mut g, "takobi");
    g.piece_mut(support).unwrap().power = 2;
    install(&mut g, "ice_wall");
    install(&mut g, "ice_wall");
    seizure(&mut g);
    encounter(&mut g, "hq");
    let base = strength(&g, uid).unwrap();
    g.apply(Action::Ability {
        uid: support,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.piece(support).unwrap().power, 0);
    assert_eq!(g.pump_duration(other), BoostDuration::Run);
    for mut branch in [g.clone(), restore(&g)] {
        branch
            .apply(Action::Runner(runner::Choice::Pick(uid)))
            .unwrap();
        assert_eq!(branch.piece(support).unwrap().power, 0);
        assert_eq!(branch.pump_duration(other), BoostDuration::Encounter);
        assert_eq!(branch.pump_duration(uid), BoostDuration::Run);
        branch.apply(full(&branch, uid).unwrap()).unwrap();
        branch.apply(Action::Answer(false)).unwrap();
        pass(&mut branch, Window::Movement);
        let mut next = restore(&branch);
        pass(&mut next, Window::EncounterIce);
        assert_eq!(strength(&next, uid), Some(base + 3));
        assert_eq!(next.piece(support).unwrap().power, 0);
        for _ in 0..32 {
            if next.phase == crate::Phase::Action {
                break;
            }
            next.apply(Continue).unwrap();
        }
        assert!(next.run.is_none());
        assert_eq!(strength(&next, uid), Some(base));
        encounter(&mut next, "hq");
        assert_eq!(next.pump_duration(uid), BoostDuration::Encounter);
    }
}

#[test]
fn a_retained_grip_formula_follows_the_hand_until_the_host_leaves() {
    let mut g = table();
    let uid = install(&mut g, "corroder");
    let host = install(&mut g, "gebrselassie");
    g.piece_mut(host).unwrap().host = Some(uid);
    install(&mut g, "ice_wall");
    encounter(&mut g, "hq");
    let base = strength(&g, uid).unwrap();
    let hand = g.runner.hand.len() as i16;
    assert!(hand > 0);
    g.grant_strength(uid, StrengthGrant::Grip).unwrap();
    assert_eq!(strength(&g, uid), Some(base + hand));
    for _ in 0..16 {
        if g.run.is_none() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert!(g.run.is_none());
    let mut g = restore(&g);
    assert_eq!(strength(&g, uid), Some(base + hand));
    g.runner.discard.push(g.runner.hand.pop().unwrap());
    assert_eq!(strength(&g, uid), Some(base + hand - 1));
    g.trash_by(Runner, host).unwrap();
    g.settle().unwrap();
    assert_eq!(strength(&restore(&g), uid), Some(base));
}

#[test]
fn gamedragon_extends_a_granted_increase_without_owning_the_original_encounter() {
    let mut g = table();
    let uid = install(&mut g, "gordian_blade");
    let host = install(&mut g, "gamedragon_pro");
    g.piece_mut(host).unwrap().host = Some(uid);
    install(&mut g, "enigma");
    encounter(&mut g, "hq");
    g.grant_strength(uid, StrengthGrant::Encounter(3)).unwrap();
    assert_eq!(strength(&g, uid), Some(6));
    for early in [true, false] {
        let mut g = restore(&g);
        if early {
            g.trash_by(Runner, host).unwrap();
            g.settle().unwrap();
            assert_eq!(strength(&g, uid), Some(5));
        }
        g.apply(full(&g, uid).unwrap()).unwrap();
        pass(&mut g, Window::Movement);
        if !early {
            assert_eq!(strength(&restore(&g), uid), Some(6));
            g.trash_by(Runner, host).unwrap();
            g.settle().unwrap();
        }
        assert_eq!(strength(&restore(&g), uid), Some(2));
    }
}

#[test]
fn an_approach_grip_payment_quotes_the_lifetime_that_survives_the_pick() {
    for retained in [false, true] {
        let mut g = table();
        let uid = install(&mut g, "audrey_v2");
        install(&mut g, "ice_wall");
        if retained {
            seizure(&mut g);
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::ApproachIce);
        let base = strength(&g, uid).unwrap();
        let pump = Action::Ability { uid, index: 0 };
        let (duration, label) = if retained {
            (BoostDuration::Run, "this run")
        } else {
            (BoostDuration::Immediate, "expires immediately")
        };
        assert_eq!(quote(&g, &pump, Some(duration))["key"], label);
        let card = g.runner.hand[0].uid;
        g.apply(pump).unwrap();
        let mut paid = restore(&g);
        paid.apply(Action::Runner(runner::Choice::Pick(card)))
            .unwrap();
        assert!(paid.runner.discard.iter().any(|p| p.uid == card));
        let mut g = restore(&paid);
        pass(&mut g, Window::EncounterIce);
        assert_eq!(strength(&g, uid), Some(base + if retained { 3 } else { 0 }));
        for _ in 0..16 {
            if g.run.is_none() {
                break;
            }
            g.apply(Continue).unwrap();
        }
        assert!(g.run.is_none());
        assert_eq!(strength(&g, uid), Some(base));
    }
}

#[test]
fn a_turn_pump_can_be_paid_before_the_run_and_stored_power_is_not_a_pump() {
    let mut g = table();
    let uid = install(&mut g, "corroder");
    let host = install(&mut g, "gebrselassie");
    let stored = install(&mut g, "hyperbaric");
    g.piece_mut(host).unwrap().host = Some(uid);
    g.phase = crate::Phase::Response;
    let charge = Action::Ability {
        uid: stored,
        index: 0,
    };
    let pump = Encounter(Choice::Pump {
        uid,
        cost: 1,
        amount: 1,
    });
    assert!(quote(&g, &charge, None).is_null());
    assert_eq!(
        quote(&g, &pump, Some(BoostDuration::Turn))["key"],
        "until the end of this turn"
    );
    let pool = g.runner.credits;
    let base = strength(&g, uid).unwrap();
    g.apply(pump).unwrap();
    let g = restore(&g);
    assert_eq!(g.runner.credits, pool - 1);
    assert_eq!(strength(&g, uid), Some(base + 1));
}

#[test]
fn a_strength_instruction_does_not_implicitly_opt_in_to_pump_shortcuts_or_smart_pass() {
    let mut g = table();
    let grip = install(&mut g, "audrey_v2");
    let virus = install(&mut g, "yusuf");
    g.piece_mut(virus).unwrap().virus = 1;
    g.phase = crate::Phase::Response;
    let spend = Action::Ability {
        uid: virus,
        index: 1,
    };
    assert_eq!(
        quote(&g, &spend, Some(BoostDuration::Immediate))["key"],
        "expires immediately"
    );
    assert!(g.action_terms(&spend).dynamic_ability.is_none());
    assert!(crate::priority::smart_ability(
        &g,
        virus,
        1,
        crate::priority::PaidWindow::Response
    ));
    assert!(!crate::priority::smart_ability(
        &g,
        grip,
        0,
        crate::priority::PaidWindow::Response
    ));
    let pump = Action::Ability {
        uid: grip,
        index: 0,
    };
    assert_eq!(action(&g, &pump)["gripPump"], 3);
}

#[test]
fn the_granted_instruction_has_its_own_printed_duration() {
    let mut g = table();
    let uid = install(&mut g, "gordian_blade");
    let from = install(&mut g, "dedicated_processor");
    g.piece_mut(from).unwrap().host = Some(uid);
    install(&mut g, "enigma");
    encounter(&mut g, "hq");
    let ability = Encounter(Choice::Granted {
        uid,
        from,
        grant: Grant::Ability(0),
    });
    assert!(quote(&g, &ability, Some(BoostDuration::Encounter)).is_null());
    let base = strength(&g, uid).unwrap();
    g.apply(ability).unwrap();
    assert_eq!(strength(&restore(&g), uid), Some(base + 4));
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Pump {
        uid,
        cost: 1,
        amount: 1,
    }))
    .unwrap();
    assert_eq!(strength(&g, uid), Some(base + 5));
    g.apply(full(&g, uid).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    assert_eq!(strength(&restore(&g), uid), Some(base + 1));
}

#[test]
fn copied_mixed_stealth_keeps_its_printed_duration_through_funding() {
    for (print, cost, amount) in [("houdini", 2, 4), ("fawkes", 3, 3)] {
        let mut g = table();
        let uid = install(&mut g, "baba_yaga");
        let from = install(&mut g, print);
        g.piece_mut(from).unwrap().host = Some(uid);
        let battery = install(&mut g, "penumbral_toolkit");
        g.piece_mut(battery).unwrap().credits = 3;
        install(&mut g, "ice_wall");
        g.manual_funding[Runner as usize] = true;
        g.apply(Action::Run("hq".into())).unwrap();
        let base = strength(&g, uid).unwrap();
        let pool = g.runner.credits;
        let grant = if print == "fawkes" {
            Grant::Boost { cost: 0, amount: 0 }
        } else {
            Grant::Boost { cost, amount }
        };
        let pump = Encounter(Choice::Granted { uid, from, grant });
        let detail = quote(&g, &pump, Some(BoostDuration::Run));
        assert_eq!(detail["args"]["1"]["args"]["1"]["key"], "this run");
        g.apply(pump).unwrap();
        if print == "fawkes" {
            g.apply(Action::Runner(runner::Choice::Amount(cost)))
                .unwrap();
        }
        let mut g = restore(&g);
        assert_eq!(strength(&g, uid), Some(base));
        g.apply(Action::Funding(0)).unwrap();
        assert_eq!(g.runner.credits, pool - (cost - 1));
        assert_eq!(g.piece(battery).unwrap().credits, 2);
        let mut g = restore(&g);
        pass(&mut g, Window::EncounterIce);
        assert_eq!(strength(&g, uid), Some(base + amount));
    }
}

#[test]
fn an_attachment_extends_strength_through_a_redirect_or_nested_encounter() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    let outer = install(&mut g, "ice_wall");
    let uid = install(&mut g, "corroder");
    let other = install(&mut g, "cleaver");
    let hardware = install(&mut g, "gamedragon_pro");
    let base = strength(&g, uid).unwrap();
    g.piece_mut(hardware).unwrap().host = Some(uid);
    encounter(&mut g, "hq");
    assert_eq!(active(&g).unwrap().ice, Some(outer));
    let pump = Encounter(Choice::Pump {
        uid,
        cost: 1,
        amount: 1,
    });
    assert_eq!(
        quote(&g, &pump, Some(BoostDuration::Run))["key"],
        "this run"
    );
    g.apply(pump).unwrap();
    // The hardware supplies one point and extends the paid point.
    assert_eq!(strength(&g, uid), Some(base + 2));
    let mut redirected = restore(&g);
    reroute::redirect_outside(&mut redirected, "rd").unwrap();
    redirected.settle().unwrap();
    // Priority remains open, but no new pump can belong to the old ice.
    assert_eq!(redirected.pump_duration(other), BoostDuration::Immediate);
    pass(&mut redirected, Window::ApproachServer);
    assert_eq!(strength(&restore(&redirected), uid), Some(base + 2));
    redirected.trash_by(Runner, hardware).unwrap();
    redirected.settle().unwrap();
    assert_eq!(strength(&redirected, uid), Some(base));

    forced::encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    let mut nested = restore(&g);
    assert_eq!(active(&nested).unwrap().ice, Some(inner));
    assert_eq!(strength(&nested, uid), Some(base + 2));
    nested.trash_by(Runner, hardware).unwrap();
    nested.settle().unwrap();
    assert_eq!(strength(&nested, uid), Some(base));
    nested.apply(full(&nested, uid).unwrap()).unwrap();
    // Losing the extension does not erase the original encounter bonus.
    for _ in 0..16 {
        if active(&nested).unwrap().ice == Some(outer) {
            break;
        }
        nested.apply(Continue).unwrap();
    }
    assert_eq!(active(&nested).unwrap().ice, Some(outer));
    assert_eq!(strength(&restore(&nested), uid), Some(base + 1));
}

#[test]
fn a_run_extension_cannot_give_a_late_payment_a_new_encounter_lifetime() {
    let mut g = table();
    let uid = install(&mut g, "corroder");
    let hardware = install(&mut g, "gamedragon_pro");
    let base = strength(&g, uid).unwrap();
    g.piece_mut(hardware).unwrap().host = Some(uid);
    install(&mut g, "ice_wall");
    encounter(&mut g, "hq");
    // Isolate a cost reaction that leaves the run intact but ends
    // the encounter and begins a fresh encounter with the same ice.
    let owner = BoostOwner::capture(&g, uid).unwrap();
    current(&mut g).unwrap().encounter_index = active(&g).unwrap().active_encounter() + 1;
    assert!(!g.paid_boost(uid, 1, None, Some(owner), false).unwrap());
    assert_eq!(strength(&g, uid), Some(base + 2));
    let mut g = restore(&g);
    g.trash_by(Runner, hardware).unwrap();
    g.settle().unwrap();
    assert_eq!(strength(&g, uid), Some(base));
}

fn extended_pump(print: &str, ice: &str) -> (Game, Uid, Uid, i16) {
    let mut g = table();
    let uid = install(&mut g, print);
    let hardware = install(&mut g, "gebrselassie");
    g.piece_mut(hardware).unwrap().host = Some(uid);
    install(&mut g, ice);
    encounter(&mut g, "hq");
    let base = strength(&g, uid).unwrap();
    let pool = g.runner.credits;
    g.apply(Encounter(Choice::Pump {
        uid,
        cost: 1,
        amount: 1,
    }))
    .unwrap();
    assert_eq!(g.runner.credits, pool - 1);
    assert!(g.has_scoped_turn_pumps());
    assert_eq!(strength(&g, uid), Some(base + 1));
    (restore(&g), uid, hardware, base)
}

#[test]
fn losing_a_turn_extension_preserves_exactly_the_underlying_increases() {
    for (breaker, ice, run_bonus) in [("corroder", "ice_wall", 0), ("gordian_blade", "enigma", 1)] {
        let (mut g, uid, hardware, base) = extended_pump(breaker, ice);
        // A separately granted encounter bonus does not inherit the
        // printed lifetime of the receiving breaker.
        g.grant_strength(uid, StrengthGrant::Encounter(2)).unwrap();
        assert_eq!(strength(&restore(&g), uid), Some(base + 3));
        g.trash_by(Runner, hardware).unwrap();
        g.settle().unwrap();
        let mut g = restore(&g);
        let mut sources = [0, 0, 0];
        let value = with_sources(&g, g.piece(uid).unwrap(), |s, n| match s {
            StrengthSource::Encounter => sources[0] += n,
            StrengthSource::Run => sources[1] += n,
            StrengthSource::Turn => sources[2] += n,
            _ => {}
        });
        assert_eq!(value, Some(base + 3));
        assert_eq!(sources, [3 - run_bonus, run_bonus, 0]);
        g.apply(full(&g, uid).unwrap()).unwrap();
        pass(&mut g, Window::Movement);
        assert_eq!(strength(&restore(&g), uid), Some(base + run_bonus));
        for _ in 0..24 {
            if g.run.is_none() {
                break;
            }
            if g.actions().contains(&Encounter(Choice::Leave)) {
                g.apply(Encounter(Choice::Leave)).unwrap();
            } else {
                g.apply(Continue).unwrap();
            }
        }
        assert!(g.run.is_none());
        assert_eq!(strength(&g, uid), Some(base));
        assert!(!g.has_scoped_turn_pumps());
    }
}

#[test]
fn turn_and_run_extensions_expire_independently_across_a_redirect() {
    let (mut g, uid, turn, base) = extended_pump("corroder", "ice_wall");
    let run = install(&mut g, "gamedragon_pro");
    g.piece_mut(run).unwrap().host = Some(uid);
    reroute::redirect_outside(&mut g, "rd").unwrap();
    g.settle().unwrap();
    pass(&mut g, Window::ApproachServer);
    for (first, second, gain) in [(turn, run, 2), (run, turn, 1)] {
        let mut branch = restore(&g);
        assert_eq!(strength(&branch, uid), Some(base + 2));
        branch.trash_by(Runner, first).unwrap();
        branch.settle().unwrap();
        assert_eq!(strength(&restore(&branch), uid), Some(base + gain));
        branch.trash_by(Runner, second).unwrap();
        branch.settle().unwrap();
        assert_eq!(strength(&restore(&branch), uid), Some(base));
    }
}

#[test]
fn suspended_turn_extensions_return_only_to_their_own_encounter() {
    let (mut g, uid, turn, base) = extended_pump("corroder", "ice_wall");
    let outer = active(&g).unwrap().encounter_owner();
    let inner = install(&mut g, "ice_wall");
    forced::encounter_ice(&mut g, inner).unwrap();
    g.settle().unwrap();
    assert_eq!(strength(&g, uid), Some(base + 1));
    g.trash_by(Runner, turn).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(strength(&g, uid), Some(base));
    g.apply(full(&g, uid).unwrap()).unwrap();
    for _ in 0..16 {
        if outer.is_current(&g) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert!(outer.is_current(&g));
    assert_eq!(strength(&restore(&g), uid), Some(base + 1));
}

#[test]
fn only_the_original_run_can_claim_a_first_pump_while_turn_strength_survives() {
    let mut g = table();
    seizure(&mut g);
    let uid = install(&mut g, "corroder");
    let hardware = install(&mut g, "gebrselassie");
    g.piece_mut(hardware).unwrap().host = Some(uid);
    install(&mut g, "ice_wall");
    encounter(&mut g, "hq");
    let base = strength(&g, uid).unwrap();
    let owner = BoostOwner::capture(&g, uid).unwrap();
    for same_run in [true, false] {
        let mut branch = restore(&g);
        if same_run {
            current(&mut branch).unwrap().encounter_index =
                active(&g).unwrap().active_encounter() + 1;
        } else {
            let next = branch.open_attack().unwrap();
            current(&mut branch).unwrap().owner = next;
        }
        assert!(!branch.paid_boost(uid, 1, None, Some(owner), false).unwrap());
        assert_eq!(strength(&branch, uid), Some(base + 1));
        assert!(branch.runner_state.this_turn.increased_breaker);
        assert_eq!(branch.has_scoped_turn_pumps(), same_run);
        if !same_run {
            // Nothing from the new run is required to read this increase.
            let legacy = serde_json::json!([[uid, 1]]);
            assert_eq!(
                serde_json::to_value(&branch.runner_state.turn_effects.pumps).unwrap(),
                legacy
            );
            branch.runner_state.turn_effects.pumps = serde_json::from_value(legacy).unwrap();
        }
        let mut branch = restore(&branch);
        branch.trash_by(Runner, hardware).unwrap();
        branch.settle().unwrap();
        assert_eq!(strength(&branch, uid), Some(base + i16::from(same_run)));
        let expected = if same_run {
            BoostDuration::Run
        } else {
            BoostDuration::Encounter
        };
        assert_eq!(branch.pump_duration(uid), expected);
    }
}
