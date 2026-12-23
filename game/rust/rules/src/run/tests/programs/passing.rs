use super::*;

#[test]
fn equal_cost_grants_preserve_duration_payment_and_recipient_on_reopen() {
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
    g.apply(grant(retained, boost)).unwrap();
    g.apply(grant(retained, boost)).unwrap();
    let mut g = restore(&g);
    g.apply(grant(retained, Grant::Break { cost: 1, count: 1 }))
        .unwrap();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    assert_eq!(active(&g).unwrap().subs[0].by, Some(host));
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
    g.apply(activation(processor)).unwrap();
    assert_eq!(strength(&g, host), Some(4));
    g.apply(activation(child)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == host));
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
                count,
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
            assert!(active(&g).unwrap().activated.contains(&source));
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
        g.apply(action).unwrap();
        if print == "fawkes" {
            let mut variable = restore(&g);
            variable
                .apply(Action::Runner(runner::Choice::Amount(price)))
                .unwrap();
            g = variable;
        }
        let mut g = restore(&g);
        assert_eq!(g.piece(battery).unwrap().credits, 2);
        assert_eq!(strength(&g, source), Some(start));
        assert!(g.funding.is_some());
        g.apply(Action::Funding(0)).unwrap();
        assert_eq!(g.runner.credits, pool - (price - 1));
        assert_eq!(g.piece(battery).unwrap().credits, 2);
        assert_eq!(strength(&g, source), Some(start + boost));
        assert_eq!(g.run.as_ref().unwrap().ice, Some(ice));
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
    let mut spent = restore(&g);
    spent.apply(Encounter(Choice::BypassPower)).unwrap();
    assert_eq!(spent.piece(tool).unwrap().power, 1);
    assert_eq!(spent.piece(tool).unwrap().used, Some(spent.serial));
    assert_eq!(active(&spent).unwrap().bypassed, Some(ice));
    let mut last = restore(&g);
    last.piece_mut(tool).unwrap().power = 1;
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
    let ice = install(&mut g, "enigma");
    encounter(&mut g, "hq");
    assert!(full(&g, source).is_none());
    let before = (g.runner.hand.len(), g.corp.hand.len());
    g.trigger_on(source, crate::Event::Break, Some(ice))
        .unwrap();
    g.settle().unwrap();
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
    assert_eq!(decline.runner_state.install_discount, 0);
    assert!(decline.runner.deck.iter().any(|p| p.uid == wanted));
    g.apply(pick(wanted)).unwrap();
    // The replacement source is itself a program. Manual timing
    // offers the normal replacement review before paying the install.
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Keep)).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.runner_state.install_discount, 0);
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
    let (index, &name) = names
        .iter()
        .enumerate()
        .find(|(_, n)| !g.ice_has_type(g.piece(ice).unwrap(), n))
        .unwrap();
    g.apply(Action::Runner(runner::Choice::Amount(index as i16)))
        .unwrap();
    let g = restore(&g);
    assert_eq!(g.piece(source).unwrap().used, Some(g.serial));
    assert!(g.ice_has_type(g.piece(ice).unwrap(), name));
}
