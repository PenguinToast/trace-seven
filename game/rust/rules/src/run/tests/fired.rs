use super::*;
use trace7_cards::ice::CopyScope;

#[test]
fn the_firing_shows_the_capped_loss_and_excludes_the_identity_reward() {
    use crate::run::cascade::Change;
    let mut g = table();
    g.corp.identity.id = id("gamenet_where_dreams_are_real").unwrap();
    g.runner.credits = 1;
    install(&mut g, "whitespace");
    let before = g.corp.credits;
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let rows = &g.cascades().next().unwrap().rows;
    assert!(matches!(
        rows[0].effects.as_slice(),
        [Change::Credits {
            side: Runner,
            before: 1,
            after: 0
        }]
    ));
    assert!(matches!(rows[1].effects.as_slice(), [Change::EndRun]));
    assert_eq!(g.corp.credits, before + 1);
}

#[test]
fn a_granted_operation_keeps_its_own_receipt_and_contributes_to_the_firing() {
    use crate::run::cascade::Change;
    let mut g = table();
    g.corp.credits = 10;
    install(&mut g, "reboot_dark_pool");
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Fire);
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    let chosen = g.corp.deck[0].uid;
    g.apply(Action::Select(chosen)).unwrap();
    let rows = &g.cascades().next().unwrap().rows;
    assert!(matches!(
        rows[0].effects.as_slice(),
        [
            Change::Credits {
                side: Corp,
                before: 10,
                after: 5
            },
            Change::Credits {
                side: Corp,
                before: 5,
                after: 14
            }
        ]
    ));
    assert!(g.activity().events.iter().any(|entry| matches!(
        entry.origin.cause, crate::Cause::Play(card) if card.uid == chosen
    )));
}

#[test]
fn damage_prevention_stays_with_the_hit_and_the_interrupt_keeps_its_payout() {
    use crate::run::cascade::{Change, Prevented, Status};
    let mut g = table();
    install(&mut g, "prana_condenser");
    install(&mut g, "tithe");
    let before = g.corp.credits;
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Fire);
    let paused = g.cascades().next().unwrap();
    assert_eq!(paused.rows[0].status, Status::Resolving);
    assert_eq!(paused.rows[1].status, Status::Live);
    let first = paused.firing.unwrap();
    assert_eq!(paused.rows[0].receipt, Some(first.id));
    assert!(
        g.activity().events.iter().any(
            |e| e.id == first.id && matches!(e.fact, crate::Occurrence::Fired { index: 0, .. })
        )
    );
    let mut restored = restore(&g);
    restored.begin_recording();
    assert!(
        restored
            .pending_receipts()
            .any(|r| r == crate::Receipt::Event(first.id))
    );
    restored.apply(Action::Answer(true)).unwrap();
    let done = restored.cascades().next().unwrap();
    assert!(done.complete && done.seq == paused.seq);
    let second = done.firing.unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(done.rows[0].receipt, Some(first.id));
    assert_eq!(done.rows[1].receipt, Some(second.id));
    assert!(
        restored
            .activity()
            .events
            .iter()
            .any(|e| e.id == second.id
                && matches!(e.fact, crate::Occurrence::Fired { index: 1, .. }))
    );
    assert!(done.rows[0].effects.is_empty());
    assert!(matches!(
        done.rows[0].prevented.as_slice(),
        [Prevented::Damage { source, amount: 1, kind: crate::DamageType::Net }]
            if source.name() == "prana_condenser"
    ));
    assert!(matches!(
        done.rows[1].effects.as_slice(),
        [Change::Credits {side: Corp, before: a, after: b}] if *a == before + 3 && *b == before + 4
    ));
}

#[test]
fn copied_trace_keeps_the_encounter_and_uses_the_selected_source() {
    let mut g = table();
    g.begin_recording();
    let target = install(&mut g, "hunter");
    let hidden = install(&mut g, "ice_wall");
    g.piece_mut(hidden).unwrap().rezzed = false;
    let outer = install(&mut g, "wormhole");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::CopyIce(CopyScope::Other));
    assert_eq!(g.actions(), [Action::Select(target)]);
    g.apply(Action::Select(target)).unwrap();
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().ice, Some(outer));
    assert_eq!(active(&g).unwrap().focus, Some(target));
    g.begin_recording();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, target);
    let before = crate::view::view(&g, Corp, &[]);
    let pair = before["cascades"].as_array().unwrap();
    assert_eq!(pair[0]["ice"]["uid"], g.uid(outer));
    assert_eq!(pair[1]["ice"]["uid"], g.uid(target));
    assert_eq!(pair[1]["standalone"], true);
    for c in pair {
        assert_eq!(c["complete"], false);
        assert_eq!(c["rows"][0]["status"], "resolving");
    }
    g.begin_recording();
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(g.runner.tags, 1);
    let after = crate::view::view(&g, Runner, &[]);
    for (i, c) in after["cascades"].as_array().unwrap().iter().enumerate() {
        assert_eq!(c["seq"], pair[1 - i]["seq"]);
        assert_eq!(c["complete"], true);
        assert_eq!(c["rows"][0]["status"], "fired");
    }
    assert_eq!(
        after["cascades"][0]["rows"][0]["effects"][0]["kind"],
        "tags"
    );
    assert!(after["cascades"][1]["rows"][0].get("effects").is_none());
    g.begin_recording();
    assert!(g.cascades().next().is_none());
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    pass(&mut g, Window::EncounterIce);
    assert_eq!(active(&g).unwrap().ice, Some(target));
    assert!(!active(&g).unwrap().subs[0].fired);
}

#[test]
fn a_chosen_core_hit_belongs_to_the_selected_ice_until_prevention_finishes() {
    let mut g = table();
    let filter = install(&mut g, "feedback_filter");
    let source = install(&mut g, "fairchild_3_0");
    let outer = install(&mut g, "wormhole");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::CopyIce(CopyScope::Other));
    g.apply(Action::Select(source)).unwrap();
    g.apply(Encounter(Choice::Sub(2))).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Corp);
    let hit = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::CoreDamage(_))))
        .unwrap();
    g.apply(hit).unwrap();
    for prevent in [true, false] {
        let mut branch = restore(&g);
        assert_eq!(active(&branch).unwrap().ice, Some(outer));
        assert_eq!(branch.incoming_damage().unwrap().source, Some(source));
        assert_eq!(branch.side, Runner);
        assert_eq!(branch.actions(), [Action::Prevent(0), Action::Prevent(1)]);
        branch.apply(Action::Prevent(usize::from(prevent))).unwrap();
        assert_eq!(branch.runner.core, u8::from(!prevent));
        assert_eq!(
            branch.runner.discard.iter().any(|p| p.uid == filter),
            prevent
        );
        assert_eq!(active(&branch).unwrap().phase, Window::Movement);
        assert!(branch.incoming_damage().is_none());
    }
}

#[test]
fn a_deep_chain_of_chosen_copies_can_finish_after_restore() {
    let mut g = table();
    let exit = install(&mut g, "tree_line");
    let inner = install(&mut g, "wormhole");
    let outer = install(&mut g, "wormhole");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::CopyIce(CopyScope::Other));

    // Each copy was a separate Corp decision. Finishing the last one
    // must also settle all of the suspended callers.
    let mut point = crate::DecisionPoint::new(g);
    for target in [inner, outer].into_iter().cycle().take(1_050) {
        let pick = point
            .menu()
            .iter()
            .position(|a| *a == Action::Select(target))
            .unwrap();
        point = point.play(pick).unwrap();
        assert_eq!(point.menu(), [Encounter(Choice::Sub(0))]);
        point = point.play(0).unwrap();
    }
    let mut g = restore(point.game());
    let credits = g.corp.credits;
    g.apply(Action::Select(exit)).unwrap();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    assert_eq!(g.corp.credits, credits + 1);
    assert!(g.run.is_none());
    assert!(g.queue.is_empty());
}

/// tests/ai/historicalCorp.test.ts:323 · An earlier pool keeps its mandatory Wormhole targets for existing action histories.
#[test]
fn closed_wormhole_loops_terminate_even_when_the_original_pool_is_pinned() {
    for pool in [6, 7] {
        let mut g = table();
        g.pool_version = pool;
        install(&mut g, "wormhole");
        install(&mut g, "wormhole");
        let first = g.server_mut("hq").unwrap().ice.pop().unwrap();
        g.server_mut("rd").unwrap().ice.push(first);
        g.apply(Action::Run("rd".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let mut g = restore(&g);
        pass(&mut g, Window::Movement);
        assert_eq!(g.pool_version, pool);
    }
}

#[test]
fn a_closed_group_of_copy_arrows_terminates() {
    let mut g = table();
    install(&mut g, "ravana_1_0");
    install(&mut g, "ravana_1_0");
    install(&mut g, "hunter");
    let outer = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(outer);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(active(&g).unwrap().run_effects().encounters, 2);
}

#[test]
fn mixed_copy_scopes_close_only_when_every_path_cycles() {
    let mut g = table();
    let ravana = install(&mut g, "ravana_1_0");
    let wormhole = install(&mut g, "wormhole");
    let pelangi = install(&mut g, "pelangi");
    g.piece_mut(pelangi).unwrap().virus = 2;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(active(&g).unwrap().ice, Some(wormhole));

    // With no other bioroid, either copied arrow simply finishes.
    let mut empty = restore(&g);
    pass(&mut empty, Window::CopyIce(CopyScope::Other));
    assert_eq!(empty.actions(), [Action::Select(ravana)]);
    empty.apply(Action::Select(ravana)).unwrap();
    empty.apply(Encounter(Choice::Sub(0))).unwrap();
    pass(&mut empty, Window::Movement);

    // Pelangi makes Wormhole the only eligible bioroid for Ravana.
    // The two distinct searches now lead exclusively to one another.
    g.apply(Action::Ability {
        uid: pelangi,
        index: 0,
    })
    .unwrap();
    g.apply(crate::runner::subtype_choice("bioroid")).unwrap();
    let mut closed = restore(&g);
    assert!(closed.ice_has_type(closed.piece(wormhole).unwrap(), "bioroid"));
    pass(&mut closed, Window::Movement);
    assert_eq!(active(&closed).unwrap().run_effects().encounters, 1);

    // A real exit two searches away must preserve both menus, even
    // though the immediate target still has only copying instructions.
    grants::grant(&mut g, wormhole, id("marker").unwrap()).unwrap();
    pass(&mut g, Window::CopyIce(CopyScope::Other));
    assert_eq!(g.actions(), [Action::Select(ravana)]);
    g.apply(Action::Select(ravana)).unwrap();
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    let mut g = restore(&g);
    assert_eq!(
        active(&g).unwrap().phase,
        Window::CopyIce(CopyScope::Bioroid)
    );
    assert_eq!(g.actions(), [Action::Select(wormhole)]);
    g.apply(Action::Select(wormhole)).unwrap();
    assert_eq!(
        g.actions(),
        [Encounter(Choice::Sub(0)), Encounter(Choice::Sub(1))]
    );
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    assert!(g.run.is_none());
    assert!(g.queue.is_empty());
}

#[test]
fn a_success_effect_survives_derez_but_never_fires_after_jacking_out() {
    let mut g = table();
    let source = install(&mut g, "bandwidth");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::JackOut);
    assert_eq!(g.runner.tags, 1);
    let mut left = restore(&g);
    left.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(left.runner.tags, 1);
    g.piece_mut(source).unwrap().rezzed = false;
    pass(&mut g, Window::Access);
    assert_eq!(g.runner.tags, 0);
}

#[test]
fn next_encounter_skips_unrezzed_ice_and_checks_for_a_full_break() {
    for (name, bonus) in [("chum", 2), ("reboot_chum", 4)] {
        let mut g = table();
        let wall = install(&mut g, "ice_wall");
        let skipped = install(&mut g, "hunter");
        g.piece_mut(skipped).unwrap().rezzed = false;
        install(&mut g, name);
        let base = strength(&g, wall).unwrap();
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Movement);
        let mut g = restore(&g);
        pass(&mut g, Window::EncounterIce);
        assert_eq!(active(&g).unwrap().ice, Some(wall));
        assert_eq!(strength(&g, wall), Some(base + bonus));
        let hand = g.runner.hand.len();
        let mut broken = restore(&g);
        current(&mut broken).unwrap().subs[0].broken = true;
        pass(&mut broken, Window::Movement);
        assert_eq!(broken.runner.hand.len(), hand);
        assert_eq!(strength(&broken, wall), Some(base));
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        assert_eq!(g.runner.hand.len(), hand - 3);
    }
}

/// tests/engine/auditIceTriggers.test.ts:509 · Seraph keeps the quoted tag choice across a reload even when prevention removes the middle option.
#[test]
fn seraph_preserves_the_tag_decision_and_checks_prevention_for_every_pool() {
    use trace7_cards::ice::Alternative;
    for pool in [5, 6] {
        let mut g = table();
        g.pool_version = pool;
        install(&mut g, "seraph");
        install(&mut g, "guru_davinder");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let menu = g.actions();
        let net = Encounter(Choice::Alternative(Alternative::PayNet(2)));
        assert!(!menu.contains(&net));
        let tag = menu
            .into_iter()
            .find(|a| *a == Encounter(Choice::Alternative(Alternative::PayTags(1))))
            .unwrap();
        let signature = serde_json::to_vec(&g.offer_terms(&tag)).unwrap();
        let remaining = (g.runner.credits, g.runner.hand.len());
        let mut g = restore(&g);
        assert_eq!(signature, serde_json::to_vec(&g.offer_terms(&tag)).unwrap());
        g.apply(tag).unwrap();
        assert_eq!(g.runner.tags, 1);
        assert_eq!((g.runner.credits, g.runner.hand.len()), remaining);
    }
}

#[test]
fn a_grip_cost_must_be_payable_but_the_credit_loss_is_not_a_payment() {
    use trace7_cards::ice::Alternative;
    let mut g = table();
    g.runner.hand.truncate(1);
    g.runner.credits = 1;
    install(&mut g, "seraph");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut g = restore(&g);
    let lose = Encounter(Choice::Alternative(Alternative::LoseCredits(3)));
    assert_eq!(
        g.actions(),
        [
            lose.clone(),
            Encounter(Choice::Alternative(Alternative::PayTags(1)))
        ]
    );
    g.apply(lose).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.runner.tags, 0);
}

#[test]
fn mirror_ice_inherits_current_types_only_from_rezzed_other_designs() {
    let mut g = table();
    let mirror = install(&mut g, "mother_goddess");
    let other = install(&mut g, "mother_goddess");
    let gate = install(&mut g, "enigma");
    assert!(g.ice_has_type(g.piece(mirror).unwrap(), "code gate"));
    g.piece_mut(gate).unwrap().rezzed = false;
    assert!(!g.ice_has_type(g.piece(other).unwrap(), "code gate"));
}

#[test]
fn placing_counters_on_other_ice_matches_the_encounter_after_its_own_placement() {
    let mut g = table();
    let target = install(&mut g, "enigma");
    let source = install(&mut g, "oduduwa");
    g.piece_mut(source).unwrap().advancement = 2;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut g = restore(&g);
    assert_eq!(g.piece(source).unwrap().advancement, 3);
    assert!(!g.actions().contains(&Action::Select(source)));
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(g.piece(target).unwrap().advancement, 3);
}

#[test]
fn discard_mid_encounter_is_staged_and_resumes_the_next_subroutine() {
    let mut g = table();
    install(&mut g, "harvester");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let batch: Vec<_> = g.runner.hand.iter().take(3).map(|p| p.uid).collect();
    g.apply(Action::Select(batch[0])).unwrap();
    let mut g = restore(&g);
    assert!(g.runner.discard.is_empty());
    for &uid in &batch[1..] {
        g.apply(Action::Select(uid)).unwrap();
    }
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        batch
    );
    assert_eq!(g.runner.hand.len(), g.hand_limit(Runner) + 3);
    assert!(g.selected.is_empty());
    assert_eq!(g.picks_remaining(), Some(3));
}

#[test]
fn a_redirect_approaches_the_new_outermost_ice_without_passing_the_original() {
    let mut g = table();
    let target = install(&mut g, "enigma");
    let outer = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("archives").unwrap().ice.push(outer);
    let source = install(&mut g, "susanoo_no_mikoto");
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let redirect = g
        .activity()
        .events
        .iter()
        .find(|e| {
            matches!(&e.fact, crate::Occurrence::Redirected {
        from, server, from_ice_ahead: 1, ice_ahead: 1, outside: true,
    } if from == "hq" && server == "archives")
        })
        .unwrap();
    assert!(matches!(redirect.origin.cause, crate::Cause::Subroutine(card) if card.uid == source));
    let mut g = restore(&g);
    let r = active(&g).unwrap();
    assert_eq!(r.server, "archives");
    assert_eq!(r.ice, Some(target));
    assert_eq!(r.phase, Window::ApproachIce);
    assert!(r.jack_locked());
    assert_eq!(r.passed, 0);
    pass(&mut g, Window::EncounterIce);
    assert!(!active(&g).unwrap().jack_locked());
}

#[test]
fn each_other_server_redirect_lands_and_records_once_before_and_after_reopening() {
    use crate::corp_extra::orders::Choice::MoveTo;

    for encounter in [false, true] {
        let mut g = table();
        install(&mut g, "ice_wall");
        let outer = install(&mut g, "enigma");
        let layers = std::mem::take(&mut g.server_mut("hq").unwrap().ice);
        g.server_mut("archives").unwrap().ice = layers;
        if encounter {
            g.corp.identity.id = id("aginfusion_new_miracles_for_a_new_world").unwrap();
            let ice = install(&mut g, "ice_wall");
            g.piece_mut(ice).unwrap().rezzed = false;
            g.apply(Action::Run("hq".into())).unwrap();
            pass(&mut g, Window::ApproachIce);
            g.apply(Continue).unwrap();
            g.apply(Action::Ability {
                uid: g.corp.identity.uid,
                index: 0,
            })
            .unwrap();
            assert!(g.corp.discard.iter().any(|p| p.uid == ice));
        } else {
            install(&mut g, "mind_game");
            install(&mut g, "corroder");
            g.apply(Action::Run("hq".into())).unwrap();
            pass(&mut g, Window::EncounterIce);
            g.apply(Continue).unwrap();
            g.apply(Continue).unwrap();
            g.apply(Action::Bid(0)).unwrap();
            g.apply(Action::Bid(1)).unwrap();
        }
        let choose = |server: &str| {
            if encounter {
                Action::Runner(crate::runner::Choice::Assign(Some(server.into())))
            } else {
                Action::CorpChoice(MoveTo(server.into()))
            }
        };
        assert_eq!(g.side, Corp);
        assert_eq!(g.actions(), [choose("rd"), choose("archives")]);
        // Check the resolver itself independently of apply's menu check.
        for invalid in ["hq", "remote1"] {
            assert!(g.clone().respond(choose(invalid)).is_err());
        }
        for (to, depth) in [("rd", 0), ("archives", 2)] {
            for mut branch in [g.clone(), restore(&g)] {
                branch.begin_recording();
                branch.apply(choose(to)).unwrap();
                if !encounter {
                    assert_eq!(branch.side, Runner);
                    branch.apply(Action::Answer(false)).unwrap();
                }
                let r = active(&branch).unwrap();
                assert_eq!((r.server.as_str(), r.position, r.passed), (to, depth, 0));
                assert_eq!(r.ice, (depth > 0).then_some(outer));
                let phase = match (depth, encounter) {
                    (0, _) => Window::Movement,
                    (_, true) => Window::EncounterIce,
                    (_, false) => Window::ApproachIce,
                };
                assert_eq!(r.phase, phase);
                let moves = branch
                    .activity()
                    .events
                    .iter()
                    .map(|e| &e.fact)
                    .filter(|fact| matches!(fact, crate::Occurrence::Redirected { .. }))
                    .collect::<Vec<_>>();
                assert_eq!(
                    moves,
                    [&crate::Occurrence::Redirected {
                        from: "hq".into(),
                        from_ice_ahead: usize::from(!encounter),
                        server: to.into(),
                        ice_ahead: depth,
                        outside: true,
                    }]
                );
            }
        }
    }
}

#[test]
fn a_redirect_during_access_preserves_the_breach_and_the_paid_exit() {
    use crate::corp_extra::orders::Choice::MoveTo;

    let mut g = table();
    let mind = install(&mut g, "mind_game");
    let ice = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(ice);
    let payment = install(&mut g, "corroder");
    g.corp.deck[0].id = id("ganked").unwrap();
    let next = g.corp.deck[1].uid;
    g.turn_effects.central_extra_access = 1;
    g.begin_recording();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    pass(&mut g, Window::Access);
    g.apply(Action::Select(mind)).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(1)).unwrap();
    let credits = g.runner.credits;
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::CorpChoice(MoveTo("archives".into())))
        .unwrap();
    let r = active(&g).unwrap();
    assert_eq!((r.server.as_str(), r.position), ("rd", 0));
    assert!(r.successful && r.redirecting.is_none());
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Redirected { .. }))
    );

    let mut stay = restore(&g);
    stay.apply(Action::Answer(false)).unwrap();
    pass(&mut stay, Window::Access);
    assert_eq!(stay.accessed_card(), Some(next));
    assert_eq!(active(&stay).unwrap().breach.index, 2);
    assert_eq!(stay.runner.credits, credits);
    assert!(stay.rig.iter().any(|p| p.uid == payment));

    // Preventing the independent exit resumes the same suspended access
    // even though there is no new approach waiting for it.
    let mut prevented = restore(&g);
    let mut agenda = prevented.corp.hand.pop().unwrap();
    agenda.id = id("labyrinthine_servers").unwrap();
    agenda.power = 1;
    agenda.faceup = true;
    prevented.corp.scored.push(agenda);
    prevented.apply(Action::Answer(true)).unwrap();
    prevented.apply(Action::Answer(true)).unwrap();
    pass(&mut prevented, Window::Access);
    assert_eq!(prevented.accessed_card(), Some(next));
    assert_eq!(prevented.corp.scored[0].power, 0);
    assert!(prevented.rig.iter().any(|p| p.uid == payment));

    let mut leave = restore(&g);
    leave.apply(Action::Answer(true)).unwrap();
    let mut leave = restore(&leave);
    leave.apply(Action::Select(payment)).unwrap();
    assert!(leave.run.is_none());
    assert_eq!(leave.runner.deck.last().unwrap().uid, payment);
    assert_eq!(leave.runner.credits, credits);
}

#[test]
fn a_positionless_firing_still_derezzes_ice_without_restarting_traversal() {
    for standalone in [false, true] {
        let mut g = table();
        let portal = install(&mut g, "cell_portal");
        g.begin_recording();
        if !standalone {
            g.apply(Action::Run("rd".into())).unwrap();
            current(&mut g).unwrap().run_effects_mut().prevent_success = true;
            pass(&mut g, Window::Access);
            assert!(!active(&g).unwrap().successful);
        }
        let card = g.accessed_card();
        fire_external(&mut g, portal, 0).unwrap();
        g.settle().unwrap();
        if g.actions().contains(&Action::Answer(false)) {
            g.apply(Action::Answer(false)).unwrap();
        }
        assert!(!g.piece(portal).unwrap().rezzed);
        assert_eq!(g.accessed_card(), card);
        assert_eq!(g.run.is_none(), standalone);
        assert!(
            !g.activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, crate::Occurrence::Redirected { .. }))
        );
    }
}

#[test]
fn a_saved_redirect_keeps_the_jack_out_offer_and_then_derezzes_the_source() {
    let mut g = table();
    let portal = install(&mut g, "cell_portal");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert_eq!(g.prompt.unwrap().source, portal);
    let mut left = restore(&g);
    left.apply(Action::Answer(true)).unwrap();
    assert!(left.run.is_none());
    assert!(!left.piece(portal).unwrap().rezzed);
    let mut stayed = restore(&g);
    stayed.apply(Action::Answer(false)).unwrap();
    assert!(!stayed.piece(portal).unwrap().rezzed);
    let r = active(&stayed).unwrap();
    assert_eq!(r.ice, Some(portal));
    assert_eq!(r.phase, Window::ApproachIce);
    assert_eq!(r.passed, 0);
}

#[test]
fn breaking_a_printed_row_can_redirect_at_encounter_end_exactly_once() {
    let mut g = table();
    let source = install(&mut g, "miraju");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    current(&mut g).unwrap().subs[0].broken = true;
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().server, "archives");
    assert_eq!(g.prompt.unwrap().source, source);
    g.apply(Action::Answer(false)).unwrap();
    assert!(!g.piece(source).unwrap().rezzed);
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert_eq!(active(&g).unwrap().passed, 0);
    assert!(g.prompt.is_none());
}

#[test]
fn grants_keep_revealed_order_without_spending_the_copies_in_hq() {
    let mut g = table();
    install(&mut g, "galahad");
    let merlin = crate::id("merlin").unwrap();
    let lancelot = crate::id("lancelot").unwrap();
    g.corp.hand[0].id = merlin;
    g.corp.hand[1].id = lancelot;
    let hand = g.corp.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert!(!g.actions().contains(&Action::Select(hand[2])));
    g.apply(Action::Select(hand[1])).unwrap();
    assert!(g.revealed.is_empty());
    let mut g = restore(&g);
    g.apply(Action::Select(hand[0])).unwrap();
    assert_eq!(g.revealed, [lancelot, merlin]);
    assert_eq!(g.corp.hand.iter().map(|p| p.uid).collect::<Vec<_>>(), hand);
    let mut g = restore(&g);
    let rows = &active(&g).unwrap().subs;
    assert_eq!(rows.len(), 3);
    assert!(!rows[0].granted && rows[1].granted && rows[2].granted);
    current(&mut g).unwrap().subs[0].broken = true;
    let cards = g.runner.hand.len();
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.hand.len(), cards - 2);
}

#[test]
fn a_successful_trace_prevents_even_replacements_but_does_not_cancel_success() {
    let mut g = table();
    install(&mut g, "holmegaard");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    let mut g = restore(&g);
    assert!(active(&g).unwrap().run_effects().prevent_breach);
    pass(&mut g, Window::ApproachServer);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(g.run.is_none());
    assert!(!g.this_turn.successful.is_empty());
    assert!(g.this_turn.breached.is_empty());
}

#[test]
fn stack_inspection_signs_distinct_copies_and_resumes_after_the_trash() {
    let mut g = table();
    install(&mut g, "data_hound");
    let ids: Vec<_> = g.runner.deck.iter().take(4).map(|p| p.uid).collect();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Action::Bid(2)).unwrap();
    g.begin_recording();
    g.apply(Action::Bid(0)).unwrap();
    // The chooser learns the stack order for this decision only. There
    // is no separate historical look containing those private prints.
    assert_eq!(g.looks[Corp as usize].len(), 4);
    assert!(g.looks[Runner as usize].is_empty());
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Look { .. }))
    );
    let mut g = restore(&g);
    let menu = g.actions();
    assert_eq!(
        menu,
        ids.iter().copied().map(Action::Select).collect::<Vec<_>>()
    );
    let corp = crate::view::view(&g, Corp, &menu);
    assert_eq!(corp["actions"][2]["deckPosition"], 3);
    assert!(corp["actions"][2].get("card").is_none());
    assert!(
        crate::view::view(&g, Runner, &menu)["actions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    g.apply(Action::Select(ids[2])).unwrap();
    assert_eq!(g.runner.discard.last().unwrap().uid, ids[2]);
    g.apply(Action::Select(ids[3])).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(ids[1])).unwrap();
    let stack: Vec<_> = g.runner.deck.iter().take(3).map(|p| p.uid).collect();
    assert_eq!(stack, [ids[3], ids[1], ids[0]]);
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
}

#[test]
fn a_declined_paid_ability_does_not_repeat_before_the_same_rezzed_ice() {
    let mut g = table();
    let ice = install(&mut g, "border_control");
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Continue).unwrap();
    let offered = Action::Ability { uid: ice, index: 0 };
    assert!(g.actions().contains(&offered));
    assert!(crate::priority::smart_stop(
        &g,
        Corp,
        crate::priority::PaidWindow::Initiation,
        &g.actions()
    ));
    g.apply(Continue).unwrap();
    let mut g = restore(&g);
    g.apply(Continue).unwrap();
    assert_eq!(g.side, Corp);
    assert!(g.actions().contains(&offered));
    assert!(!crate::priority::smart_stop(
        &g,
        Corp,
        crate::priority::PaidWindow::ApproachIce,
        &g.actions()
    ));
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(crate::priority::smart_stop(
        &g,
        Corp,
        crate::priority::PaidWindow::EncounterIce,
        &g.actions()
    ));
}

#[test]
fn an_access_encounter_never_mints_a_public_link_to_the_card_in_rd() {
    let mut g = table();
    g.corp.deck[0].id = id("chrysalis").unwrap();
    let physical = g.corp.deck[0].uid;
    let original = g.uid(physical);
    let grip = g.runner.hand.len();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut g = restore(&g);
    let copy = active(&g).unwrap().ice.unwrap();
    assert_ne!(copy, physical);
    assert!(!g.corp.deck[0].rezzed);
    for side in [Corp, Runner] {
        let board = crate::view::view(&g, side, &[]);
        assert_eq!(board["run"]["temporaryIce"]["id"], "chrysalis");
        assert_eq!(board["run"]["ice"], "encounter-2-0");
        assert_eq!(board["run"]["temporaryIce"]["uid"], board["run"]["ice"]);
        assert_ne!(board["run"]["ice"], original);
    }
    g.begin_recording();
    pass(&mut g, Window::Access);
    assert_eq!(g.runner.hand.len(), grip - 2);
    assert_eq!(active(&g).unwrap().breach.access, Some(physical));
    assert_eq!(active(&g).unwrap().passed, 0);
    assert_eq!(g.uid(physical), original);
    assert!(g.piece(copy).is_none());
    for side in [Corp, Runner] {
        let board = crate::view::view(&g, side, &[]);
        let cascade = &board["cascades"][0];
        assert_eq!(cascade["ice"]["uid"], "encounter-2-0");
        assert_eq!(cascade["rows"][0]["effects"][0]["amount"], 2);
        assert!(!cascade.to_string().contains(&original));
    }
}

#[test]
fn trashing_accessed_ice_moves_its_exact_card_once_and_keeps_the_paid_window() {
    use crate::{Location, Occurrence};

    for (site, from) in [("hq", Location::Hand), ("rd", Location::Deck)] {
        let mut g = table();
        let crew = install(&mut g, "arruaceiras_crew");
        let grip = g.runner.hand.len();
        let money = g.runner.credits;
        let pile = if site == "hq" {
            &mut g.corp.hand
        } else {
            &mut g.corp.deck
        };
        for p in pile.iter_mut() {
            p.id = id("chrysalis").unwrap();
        }
        let before: Vec<_> = pile.iter().map(crate::Source::from).collect();
        g.apply(Action::Run(site.into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let physical = g.accessed_card().unwrap();
        let echo = active(&g).unwrap().temporary_ice().unwrap().uid;
        assert_ne!(physical, echo);
        g.apply(Action::Ability {
            uid: crew,
            index: 0,
        })
        .unwrap();
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Ability {
            uid: crew,
            index: 1,
        })
        .unwrap();
        let run = active(&g).unwrap();
        assert_eq!(run.phase, Window::Displaced);
        assert!(run.temporary_ice().is_none() && g.accessed_card().is_none());
        assert_eq!(g.runner.credits, money - 2);
        assert_eq!(g.runner.discard.last().unwrap().uid, crew);
        let [trashed] = g.corp.discard.as_slice() else {
            panic!("expected one trash")
        };
        assert_eq!(trashed.uid, physical);
        assert!(trashed.faceup);
        let pile = if site == "hq" {
            &g.corp.hand
        } else {
            &g.corp.deck
        };
        assert!(
            before
                .iter()
                .filter(|p| p.uid != physical)
                .copied()
                .eq(pile.iter().map(crate::Source::from))
        );
        let events = &g.activity().events;
        assert!(events.iter().any(|e| matches!(&e.fact,
            Occurrence::Trash { card, from: zone, by: Some(Runner), .. }
            if card.uid == physical && zone == &from && card.handle != trashed.handle)));
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e.fact, Occurrence::AccessEnded))
                .count(),
            1
        );
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Continue).unwrap();
        assert_eq!(active(&g).unwrap().phase, Window::Displaced);
        g.apply(Continue).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.runner.hand.len(), grip);
        assert!(!g.activity().events.iter().any(|e| matches!(
            e.fact,
            Occurrence::AccessEnded | Occurrence::Trash { .. } | Occurrence::Damage { .. }
        )));
    }
}

#[test]
fn a_cost_interrupt_does_not_retarget_a_forced_encounter_or_consume_the_next_access() {
    let mut g = table();
    g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
    let crew = install(&mut g, "arruaceiras_crew");
    g.corp.deck[0].id = id("chrysalis").unwrap();
    let first = g.corp.deck[0].uid;
    let next = g.corp.deck[1].uid;
    g.turn_effects.central_extra_access = 1;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Action::Ability {
        uid: crew,
        index: 0,
    })
    .unwrap();
    let credits = g.runner.credits;
    g.apply(Action::Ability {
        uid: crew,
        index: 1,
    })
    .unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.accessed_card(), Some(first));
    assert!(g.corp.discard.is_empty());
    assert_eq!(g.runner.credits, credits - 2);
    for answer in [Action::Answer(false), Action::Select(crew)] {
        let mut g = restore(&g);
        g.apply(answer).unwrap();
        assert_eq!(g.corp.discard[0].uid, first);
        assert_eq!(g.runner.credits, credits - 2);
        assert!(g.this_turn.trashed_corp);
        let mut g = restore(&g);
        pass(&mut g, Window::Access);
        assert_eq!(g.accessed_card(), Some(next));
        assert_eq!(active(&g).unwrap().breach.index, 2);
    }
}

#[test]
fn an_interrupted_break_cannot_fire_against_rows_of_a_retired_face() {
    use crate::Occurrence;
    for (tool, ice) in [("grappling_hook", "herald"), ("deus_x", "chrysalis")] {
        let mut g = table();
        g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
        let source = install(&mut g, tool);
        g.corp.deck[0].id = id(ice).unwrap();
        let first = g.corp.deck[0].uid;
        let next = g.corp.deck[1].uid;
        g.turn_effects.central_extra_access = 1;
        g.apply(Action::Run("rd".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let face = active(&g).unwrap().ice.unwrap();
        let activation = g
            .actions()
            .into_iter()
            .find(|action| match action {
                Encounter(Choice::KeepSub { uid, except: 1 } | Choice::Break { uid, .. }) => {
                    *uid == source
                }
                _ => false,
            })
            .unwrap();
        g.apply(activation).unwrap();
        assert_eq!(g.side, Corp);
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
        assert!(!active(&g).unwrap().subs[0].broken);

        let mut live = restore(&g);
        live.apply(Action::Answer(false)).unwrap();
        assert!(active(&live).unwrap().subs[0].broken);

        // Model a draw during the self-trash response. The original has left
        // R&D, but its old rows are still on the stack until priority resumes.
        g.draw(Corp, 1).unwrap();
        g.settle().unwrap();
        let mut g = restore(&g);
        assert_eq!(g.corp.hand.last().unwrap().uid, first);
        assert!(g.piece(face).is_none());
        g.begin_recording();
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(active(&g).unwrap().phase, Window::Displaced);
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
        assert!(
            !g.activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, Occurrence::Broken { .. }))
        );
        pass(&mut g, Window::Access);
        assert_eq!(g.accessed_card(), Some(next));
    }
}

#[test]
fn temporary_ice_loses_run_effects_on_completion_or_loss_of_its_original() {
    let mut g = table();
    g.corp.deck[0].id = id("chrysalis").unwrap();
    let physical = g.corp.deck[0].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let copy = active(&g).unwrap().ice.unwrap();
    g.strengthen_ice_for_run(copy, 3, false);
    assert_eq!(active(&g).unwrap().run_effects().ice_strength, [(copy, 3)]);
    for lost in [false, true] {
        let mut branch = restore(&g);
        if lost {
            branch.draw(Corp, 1).unwrap();
            branch.settle().unwrap();
            assert!(branch.accessed_card().is_none());
        } else {
            pass(&mut branch, Window::Access);
            assert_eq!(branch.accessed_card(), Some(physical));
        }
        assert!(branch.piece(copy).is_none());
        assert!(
            active(&branch)
                .unwrap()
                .run_effects()
                .ice_strength
                .is_empty()
        );
    }
}

#[test]
fn drawing_or_protecting_the_original_never_trashes_another_copy() {
    let mut g = table();
    for p in &mut g.corp.deck[..2] {
        p.id = id("chrysalis").unwrap();
    }
    let original = g.corp.deck[0].uid;
    let next = g.corp.deck[1].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    current(&mut g).unwrap().run_effects_mut().locked = true;
    g.trash_encountered_ice().unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
    assert_eq!(g.accessed_card(), Some(original));
    current(&mut g).unwrap().run_effects_mut().locked = false;
    g.draw(Corp, 1).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert!(active(&g).unwrap().temporary_ice().is_none());
    assert!(g.accessed_card().is_none());
    g.trash_encountered_ice().unwrap();
    assert_eq!(g.corp.hand.last().unwrap().uid, original);
    assert_eq!(g.corp.deck[0].uid, next);
    assert!(!g.this_turn.trashed_corp && g.corp.discard.is_empty());
}

#[test]
fn shuffling_during_a_forced_encounter_only_reopens_the_ice_for_a_new_access() {
    let mut g = table();
    let doctor = install(&mut g, "spin_doctor");
    let crew = install(&mut g, "arruaceiras_crew");
    // Force the same print and physical copy to remain on top after the
    // shuffle. Its old encounter and its new access must still be distinct.
    g.corp.deck.truncate(1);
    g.corp.deck[0].id = id("chrysalis").unwrap();
    let original = crate::Source::from(&g.corp.deck[0]);
    g.turn_effects.central_extra_access = 1;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let old_face = active(&g).unwrap().ice.unwrap();
    g.apply(Action::Ability {
        uid: crew,
        index: 0,
    })
    .unwrap();
    let trash = Action::Ability {
        uid: crew,
        index: 1,
    };
    assert!(g.actions().contains(&trash));
    g.apply(Continue).unwrap();
    g.apply(Action::Ability {
        uid: doctor,
        index: 0,
    })
    .unwrap();
    if g.corp.deck[0].handle == original.handle {
        g.apply(Continue).unwrap();
    }
    let mut g = restore(&g);
    assert_ne!(g.corp.deck[0].handle, original.handle);
    assert!(g.piece(old_face).is_none() && g.accessed_card().is_none());
    assert_eq!(active(&g).unwrap().phase, Window::Displaced);
    assert!(!g.actions().contains(&trash));
    let grip = g.runner.hand.len();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(g.runner.hand.len(), grip);
    assert_eq!(active(&g).unwrap().breach.index, 2);
    assert_ne!(active(&g).unwrap().ice, Some(old_face));
    assert_eq!(g.accessed_card(), Some(original.uid));
    assert!(!g.actions().contains(&trash));
}

#[test]
fn architect_reinstalling_konjin_during_its_forced_encounter_cannot_pass_the_new_copy() {
    let mut g = table();
    let architect = install(&mut g, "architect");
    let konjin = install(&mut g, "konjin");
    g.corp.deck[0].id = id("ice_wall").unwrap();
    let wall = g.corp.deck[0].uid;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(1)).unwrap();
    g.apply(Action::Select(architect)).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    // Architect's first row installs outside HQ and trashes Konjin.
    g.apply(Action::Select(wall)).unwrap();
    g.apply(Action::Install {
        uid: wall,
        server: Some("hq".into()),
        cost: 0,
    })
    .unwrap();
    g.apply(Action::Select(konjin)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == konjin));
    assert_eq!(active(&g).unwrap().phase, Window::Install);
    // Its second row installs that same copy at a different server.
    for mut branch in [restore(&g), g] {
        branch.apply(Action::Select(konjin)).unwrap();
        branch
            .apply(Action::Install {
                uid: konjin,
                server: Some("rd".into()),
                cost: 0,
            })
            .unwrap();
        assert_eq!(branch.server("rd").unwrap().ice[0].uid, konjin);
        let mut branch = restore(&branch);
        let run = active(&branch).unwrap();
        assert_eq!((run.phase, run.ice), (Window::Displaced, None));
        pass(&mut branch, Window::Movement);
        let run = active(&branch).unwrap();
        assert_eq!((run.passed, run.ice_ahead(&branch)), (0, 1));
        assert!(!run.has_passed_ice(konjin));
        pass(&mut branch, Window::ApproachIce);
        assert_eq!(active(&branch).unwrap().ice, Some(architect));
    }
}

#[test]
fn a_nested_encounter_resumes_the_outer_rows_without_recording_a_pass() {
    let mut g = table();
    let target = install(&mut g, "bandwidth");
    let outer = install(&mut g, "konjin");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(1)).unwrap();
    g.apply(Action::Select(target)).unwrap();
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().ice, Some(target));
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let r = active(&g).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert_eq!(r.ice, Some(outer));
    assert_eq!(r.run_effects().encounters, 2);
    assert_eq!(r.passed, 0);
    assert!(r.subs.is_empty());
    pass(&mut g, Window::Movement);
    assert_eq!(
        active(&g).unwrap().run_effects().passed_ice,
        [InstallationRef::bind(outer)]
    );
}

#[test]
fn deferring_a_private_order_preserves_the_original_positions_across_restore() {
    let mut g = table();
    let source = install(&mut g, "knowledge_seeker");
    let deck = |g: &Game| g.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    for (mut g, ice) in [(g, source), encounter_with_copied_rows("knowledge_seeker")] {
        let original = deck(&g);
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        let handles = g.next_handle();
        g.apply(Action::Select(original[2])).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.prompt.unwrap().source, ice);
        assert_eq!(
            crate::corp_extra::orders::deferred_order_print(&g, ice),
            Some(id("knowledge_seeker").unwrap())
        );
        assert_eq!(deck(&g), original);
        assert_eq!(g.next_handle(), handles);
        assert!(!g.actions().contains(&Action::Select(original[2])));
        g.apply(Action::Select(original[1])).unwrap();
        g.apply(Action::Select(original[3])).unwrap();
        let mut expected = original.clone();
        expected[..4].copy_from_slice(&[original[2], original[1], original[3], original[0]]);
        assert_eq!(deck(&g), expected);
        assert_eq!(g.next_handle(), handles + 4);
    }
}

#[test]
fn taking_ice_as_a_negative_agenda_does_not_pay_the_corp_or_count_as_a_steal() {
    let mut g = table();
    let ice = install(&mut g, "meridian");
    let program = install(&mut g, "physarum_entangler");
    g.piece_mut(program).unwrap().host = Some(ice);
    let memory = crate::runner::memory(&g);
    assert!(memory > 0);
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let before = g.corp.credits;
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.corp.credits, before + 4);
    assert_eq!(decline.runner.points, 0);
    assert_eq!(decline.piece(program).unwrap().host, Some(ice));
    assert_eq!(crate::runner::memory(&decline), memory);
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.points, -1);
    assert_eq!(g.corp.credits, before);
    assert_eq!(g.runner.scored[0].id, id("meridian").unwrap());
    assert!(g.server("hq").unwrap().ice.is_empty());
    assert_eq!(crate::runner::memory(&g), 0);
    let trashed = g.runner.discard.iter().find(|p| p.uid == program).unwrap();
    assert_eq!(trashed.host, None);
    assert!(g.activity().events.iter().any(|e| matches!(
        e.fact, crate::activity::Occurrence::Trash { card, by: None, .. } if card.uid == program
    )));
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
}

#[test]
fn a_double_sided_bioroid_flips_only_after_all_rows_break_and_leaves_as_its_front() {
    let mut g = table();
    let source = install(&mut g, "reboot_vulcan_1_0");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    for row in &mut current(&mut g).unwrap().subs {
        row.broken = true;
    }
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    assert_eq!(g.piece(source).unwrap().id, id("reboot_mind_maze").unwrap());
    g.trash(source).unwrap();
    assert_eq!(
        g.corp.discard.last().unwrap().id,
        id("reboot_vulcan_1_0").unwrap()
    );
}

#[test]
fn first_hq_access_is_chosen_then_the_source_is_trashed_before_movement() {
    let mut g = table();
    let uid = install(&mut g, "kitsune");
    let chosen = g.corp.hand.last().unwrap().uid;
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    // A run-long adjustment survives the nested HQ breach, even when
    // the original encounter's cursor is suspended across a save.
    current(&mut g).unwrap().strengthen(uid, -2);
    assert_eq!(strength(&g, uid), Some(1));
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(g.actions().contains(&Action::Select(chosen)));
    let fired = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Fired { .. }))
        .unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(chosen)).unwrap();
    let access = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Accessed { .. }))
        .unwrap();
    assert_eq!(access.origin, fired.origin);
    assert_eq!(access.parent, Some(fired.id));
    assert_eq!(active(&g).unwrap().breach.access, Some(chosen));
    assert!(g.installed().any(|p| p.uid == uid));
    let mut g = restore(&g);
    let menu = g.actions();
    let observation = g.observe(Runner, &menu).unwrap();
    let run = observation.run.unwrap();
    assert_eq!(run.phase, "breach");
    let ice = run.ice.unwrap();
    assert_eq!(ice.uid, g.handle(g.piece(uid).unwrap()));
    assert_eq!(ice.strength, Some(1));
    assert_eq!(strength(&g, uid), Some(1));
    for side in [Corp, Runner] {
        let view = crate::view::view(&g, side, &menu);
        assert_eq!(view["run"]["phase"], "breach");
        assert_eq!(view["run"]["ice"], g.uid(uid));
    }
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == uid));
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
}

#[test]
fn a_copied_kitsune_row_suspends_for_archangels_own_trace() {
    use crate::Occurrence;

    let mut g = table();
    let kitsune = install(&mut g, "kitsune");
    install(&mut g, "tl_dr");
    g.corp.hand[0].id = id("archangel").unwrap();
    let original = g.corp.hand[0].uid;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::EncounterIce);
    assert_eq!(active(&g).unwrap().ice, Some(kitsune));
    assert_eq!(active(&g).unwrap().subs.len(), 2);
    let (corp, runner) = (g.corp.credits, g.runner.credits);
    for (pay, reopen) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut g = g.clone();
        let mut events = Vec::new();
        let mut step = |g: &mut Game, choice| {
            g.begin_recording();
            g.apply(choice).unwrap();
            events.extend_from_slice(&g.activity().events);
            if reopen {
                *g = restore(g);
            }
        };
        step(&mut g, Continue);
        step(&mut g, Continue);
        // Decline the printed row. Only the copy owns the breach and
        // the trash instruction waiting beneath Archangel's encounter.
        step(&mut g, Action::Answer(false));
        step(&mut g, Action::Select(original));
        step(&mut g, Action::Answer(pay));
        if pay {
            let encounter = g.observe(Runner, &g.actions()).unwrap().run.unwrap();
            step(&mut g, Continue);
            step(&mut g, Continue);
            step(&mut g, Action::Bid(0));
            let bid = g.observe(Runner, &g.actions()).unwrap().run.unwrap();
            step(&mut g, Action::Bid(6));
            for (run, fired) in [(encounter, false), (bid, true)] {
                assert!(run.temporary);
                let ice = run.ice.unwrap();
                assert_eq!(ice.id, Some(id("archangel").unwrap()));
                assert_eq!(ice.subs.len(), 1);
                assert_eq!(ice.subs[0].fired, fired);
            }
        }
        assert_eq!(active(&g).unwrap().breach.access, Some(original));
        let outer = g.observe(Runner, &g.actions()).unwrap().run.unwrap();
        assert!(!outer.temporary);
        let ice = outer.ice.unwrap();
        assert_eq!(ice.uid, g.uid(kitsune));
        assert_eq!(ice.subs.len(), 2);
        assert!(ice.subs.iter().all(|row| row.fired));
        step(&mut g, Encounter(Choice::Leave));
        assert!(g.corp.hand.iter().any(|p| p.uid == original));
        assert!(g.corp.discard.iter().any(|p| p.uid == kitsune));
        assert_eq!(active(&g).unwrap().phase, Window::Movement);
        assert_eq!(g.corp.credits, corp - if pay { 3 } else { 0 });
        assert_eq!(g.runner.credits, runner - if pay { 6 } else { 0 });

        let rows = events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Fired { .. }))
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), if pay { 3 } else { 2 });
        assert!(matches!(rows[1].fact, Occurrence::Fired { index: 1, .. }));
        let mut effects = events.iter().filter(|e| {
            matches!(
                e.fact,
                Occurrence::Accessed { .. } | Occurrence::Trace(_) | Occurrence::Trash { .. }
            )
        });
        let access = effects.next().unwrap();
        assert!(matches!(access.fact, Occurrence::Accessed { card, .. } if card.uid == original));
        assert_eq!(access.parent, Some(rows[1].id));
        if pay {
            let trace = effects.next().unwrap();
            assert!(
                matches!(trace.fact, Occurrence::Trace(t) if t.source.print == id("archangel").unwrap())
            );
            assert_eq!(trace.parent, Some(rows[2].id));
        }
        let trash = effects.next().unwrap();
        assert!(matches!(trash.fact, Occurrence::Trash { card, .. } if card.uid == kitsune));
        assert_eq!(trash.parent, Some(rows[1].id));
        assert_eq!(trash.origin, rows[1].origin);
        assert!(effects.next().is_none());
    }
}

#[test]
fn a_passive_allowance_does_not_take_over_a_resumed_breach() {
    // A passive extra access changes the quota, but must not take
    // ownership of the chosen card or the interrupted subroutine.
    let mut bonus = table();
    install(&mut bonus, "kitsune");
    let pass_uid = install(&mut bonus, "docklands_pass");
    let first = bonus.corp.hand.last().unwrap().uid;
    bonus.begin_recording();
    bonus.apply(Action::Run("hq".into())).unwrap();
    pass(&mut bonus, Window::EncounterIce);
    bonus.apply(Continue).unwrap();
    bonus.apply(Continue).unwrap();
    assert!(
        !bonus
            .activity()
            .events
            .iter()
            .any(|entry| { matches!(entry.fact, crate::Occurrence::ExtraAccess(_)) })
    );
    let mut bonus = restore(&bonus);
    bonus.begin_recording();
    bonus.apply(Action::Select(first)).unwrap();
    let allowance = bonus
        .activity()
        .events
        .iter()
        .find(|entry| matches!(entry.fact, crate::Occurrence::ExtraAccess(1)))
        .unwrap();
    assert!(matches!(allowance.origin.cause, crate::Cause::CardOnly(card) if card.uid == pass_uid));
    let revealed = bonus
        .activity()
        .events
        .iter()
        .find(|entry| {
            matches!(
                entry.fact,
                crate::Occurrence::Accessed { total: Some(2), .. }
            )
        })
        .unwrap();
    assert!(matches!(revealed.origin.cause, crate::Cause::Subroutine(_)));
    assert_eq!(active(&bonus).unwrap().breach.access, Some(first));
}

#[test]
fn declared_ice_subtypes_survive_restoration_and_expire_on_derez() {
    use crate::corp_extra::orders::Choice::GainTypes;
    let mut g = table();
    let uid = install(&mut g, "lycian_multi_munition");
    g.trigger(uid, trace7_cards::Event::Rezzed).unwrap();
    g.settle().unwrap();
    g.apply(Action::CorpChoice(GainTypes(5))).unwrap();
    let mut g = restore(&g);
    let ice = g.piece(uid).unwrap();
    assert!(g.ice_has_type(ice, "barrier"));
    assert!(g.ice_has_type(ice, "code gate"));
    assert!(!g.ice_has_type(ice, "sentry"));
    g.derez(uid).unwrap();
    assert!(!g.ice_has_type(g.piece(uid).unwrap(), "barrier"));
    assert!(g.ice_types.is_empty());
}

#[test]
fn confirming_a_firing_after_its_grant_leaves_keeps_the_chosen_instruction() {
    use crate::corp_extra::orders::Choice::Subroutine;

    let mut g = table();
    let ice = install(&mut g, "eli_1_0");
    let warden = install(&mut g, "warden_fatuma");
    install(&mut g, "zato_city_grid");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut menu = g.actions();
    menu.reverse();
    let actor = g.observe(Corp, &menu).unwrap();
    let first = menu
        .iter()
        .position(|a| *a == Action::CorpChoice(Subroutine(0)))
        .unwrap();
    let offered = &actor.offers[first];
    assert_eq!(offered.sub_operation, Some(crate::terms::RowAction::Fire));
    assert_eq!(offered.sub_index, Some(0));
    assert!(g.observe(Runner, &menu).is_err());
    g.apply(menu[first].clone()).unwrap();
    let clicks = g.runner.clicks;

    // Removing the prefix makes the first live row "End the run".
    // The confirmation still refers to the selected loss of a click.
    g.derez(warden).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == ice));
    assert_eq!(g.runner.clicks, clicks - 1);
    assert!(g.run.is_some());
}

#[test]
fn captured_firing_waits_for_trash_reactions_and_their_rez_prompt_across_restore() {
    use crate::corp_extra::orders::Choice::Subroutine;

    let mut g = table();
    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let ice = install(&mut g, "maskirovka");
    install(&mut g, "zato_city_grid");
    install(&mut g, "corroder");
    g.corp.deck[0].id = id("hafrun").unwrap();
    let replacement = g.corp.deck[0].uid;
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Action::CorpChoice(Subroutine(1))).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == ice));
    assert!(g.active_run().is_some());
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Fired { .. }))
    );

    // The identity can finish its search and rez on the attacked server
    // while the captured end-run instruction is still pending.
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    g.apply(Action::Select(replacement)).unwrap();
    g.apply(Action::Install {
        uid: replacement,
        server: Some("hq".into()),
        cost: 0,
    })
    .unwrap();
    assert!(g.piece(replacement).unwrap().rezzed);
    assert_eq!(g.prompt.as_ref().unwrap().source, replacement);
    assert!(g.active_run().is_some());
    assert!(g.actions().contains(&Action::Select(g.corp.hand[0].uid)));

    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.active_run().is_none());
    let mut fired = g.activity().events.iter().filter(|e| {
        matches!(
            e.fact,
            crate::Occurrence::Fired {
                index: 1,
                copied: true,
                ..
            }
        )
    });
    assert_eq!(
        fired.next().unwrap().origin.cause.source().unwrap().uid,
        ice
    );
    assert!(fired.next().is_none());
}

#[test]
fn a_paid_external_trace_returns_through_the_inner_encounter_to_the_outer_run() {
    let mut start = table();
    let hunter = install(&mut start, "hunter");
    let inner = install(&mut start, "bandwidth");
    let outer = install(&mut start, "konjin");
    start.apply(Action::Run("hq".into())).unwrap();
    pass(&mut start, Window::EncounterIce);
    start.apply(Action::Bid(0)).unwrap();
    start.apply(Action::Bid(1)).unwrap();
    start.apply(Action::Select(inner)).unwrap();
    assert_eq!(active(&start).unwrap().ice, Some(inner));
    current(&mut start).unwrap().credits = 1;
    start.manual_funding[Runner as usize] = true;
    let pool = start.runner.credits;
    let side = start.side;
    fire_external(&mut start, hunter, 0).unwrap();
    start.settle().unwrap();
    start.apply(Action::Bid(0)).unwrap();
    start.apply(Action::Bid(3)).unwrap();
    assert_eq!(start.funding.as_ref().unwrap().cost, 3);
    for mut g in [restore(&start), start] {
        g.apply(Action::Funding(1)).unwrap();
        let run = active(&g).unwrap();
        assert_eq!(
            (g.side, run.phase, run.ice),
            (side, Window::EncounterIce, Some(inner))
        );
        assert!(!run.subs[0].fired);
        assert_eq!(
            (g.runner.tags, g.runner.credits, run.credits),
            (0, pool - 2, 0)
        );
        g = restore(&g);
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        let run = active(&g).unwrap();
        assert_eq!(
            (run.ice, run.run_effects().encounters, run.passed),
            (Some(outer), 2, 0)
        );
        assert_eq!((g.runner.tags, g.runner.credits), (1, pool - 2));
        pass(&mut g, Window::Movement);
        assert_eq!(
            active(&g).unwrap().run_effects().passed_ice,
            [InstallationRef::bind(outer)]
        );
    }
}

#[test]
fn a_separate_firing_resumes_the_same_encounter_after_the_bid() {
    let mut g = table();
    let hunter = install(&mut g, "hunter");
    let wall = install(&mut g, "ice_wall");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let side = g.side;
    fire_external(&mut g, hunter, 0).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, hunter);
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    let run = active(&g).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.side, side);
    assert_eq!(run.phase, Window::EncounterIce);
    assert_eq!(run.ice, Some(wall));
    assert_eq!(run.run_effects().encounters, 1);
    assert!(!run.subs[0].fired);
}

#[test]
fn confirming_an_already_outermost_ice_is_not_a_move() {
    let mut g = table();
    let ice = install(&mut g, "tributary");
    g.apply(Action::Run("hq".into())).unwrap();
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|entry| matches!(entry.fact, crate::Occurrence::IceMoved { .. }))
    );
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(ice));
}

#[test]
fn first_run_can_bring_ice_from_another_server_before_the_first_approach() {
    let mut g = table();
    let ice = install(&mut g, "tributary");
    g.apply(Action::Run("rd".into())).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(ice));
    assert!(g.server("hq").unwrap().ice.is_empty());
    assert_eq!(g.server("rd").unwrap().ice[0].uid, ice);
}

fn encounter_with_copied_rows(print: &str) -> (Game, Uid) {
    copy_rows(table(), print)
}

fn copy_rows(mut g: Game, print: &str) -> (Game, Uid) {
    let donor = install(&mut g, print);
    let source = install(&mut g, "loki");
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..16 {
        if g.phase == crate::Phase::Choice {
            break;
        }
        g.apply(Continue).unwrap();
    }
    g.apply(Action::Select(donor)).unwrap();
    g.derez(donor).unwrap();
    (restore(&g), source)
}

#[test]
fn borrowed_sandman_chooses_again_on_the_remaining_rig_then_returns_to_loki() {
    let mut g = table();
    let one = install(&mut g, "corroder");
    let two = install(&mut g, "gordian_blade");
    let (mut g, source) = copy_rows(g, "sandman");
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    for (first, last) in [(one, two), (two, one)] {
        let mut branch = restore(&g);
        for card in [first, last] {
            assert_eq!(branch.prompt.unwrap().source, source);
            assert_eq!(branch.side, Corp);
            assert!(branch.actions().contains(&Action::Select(card)));
            branch.apply(Action::Select(card)).unwrap();
            branch = restore(&branch);
            assert!(branch.runner.hand.iter().any(|p| p.uid == card));
            assert!(!branch.actions().contains(&Action::Select(card)));
        }
        assert_eq!(branch.side, Runner);
        branch.apply(Action::Answer(false)).unwrap();
        assert!(branch.run.is_none());
    }
}

#[test]
fn a_borrowed_install_uses_the_printed_waiver_even_after_choosing_the_card() {
    let mut g = table();
    g.corp.credits = 0;
    g.corp.deck[0].id = id("ice_wall").unwrap();
    let target = g.corp.deck[0].uid;
    let (mut g, source) = copy_rows(g, "architect");
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, source);
    g.apply(Action::Select(target)).unwrap();
    let mut g = restore(&g);
    let install = Action::Install {
        uid: target,
        server: Some("hq".into()),
        cost: 0,
    };
    assert!(g.actions().contains(&install), "{:?}", g.actions());
    g.apply(install).unwrap();
    assert_eq!(g.phase, crate::Phase::Replace);
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.server("hq").unwrap().ice.last().unwrap().uid, target);
    assert_eq!(g.corp.credits, 0);
}

#[test]
fn borrowed_grants_keep_their_supplier_and_only_exclude_the_actual_firing_ice() {
    for (donor, every_other) in [("sensei", true), ("marker", false)] {
        let mut g = table();
        let later = install(&mut g, "ice_wall");
        let target = install(&mut g, "red_tape");
        let (mut g, source) = copy_rows(g, donor);
        current(&mut g).unwrap().subs[1].broken = true;
        pass(&mut g, Window::Movement);
        let mut g = restore(&g);
        pass(&mut g, Window::EncounterIce);
        let mut g = restore(&g);
        assert_eq!(active(&g).unwrap().ice, Some(target));
        assert_eq!(active(&g).unwrap().subs.len(), 2, "{donor}");
        let grant = grants::rows(&g, target, true).next().unwrap().1;
        assert_eq!(
            grant.text_print(id("red_tape").unwrap()),
            id(donor).unwrap()
        );
        assert_eq!(grants::rows(&g, source, true).count(), 0);
        assert_eq!(
            grants::rows(&g, later, true).count(),
            usize::from(every_other)
        );
        assert_eq!(grants::rows(&g, later, false).count(), 0);
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        assert!(g.run.is_none(), "{donor}");
    }
}

#[test]
fn delayed_removals_belong_to_firings_even_when_batty_uses_the_same_copy() {
    for same_copy in [true, false] {
        let mut g = table();
        g.runner.tags = 4;
        let inner = install(&mut g, "bandwidth");
        let first = if same_copy {
            inner
        } else {
            install(&mut g, "bandwidth")
        };
        let batty = same_copy.then(|| install(&mut g, "marcus_batty"));
        g.apply(Action::Run("hq".into())).unwrap();
        if let Some(batty) = batty {
            g.apply(Continue).unwrap();
            g.apply(Action::Ability {
                uid: batty,
                index: 0,
            })
            .unwrap();
            g.apply(Action::Bid(1)).unwrap();
            g.apply(Action::Bid(0)).unwrap();
            g.apply(Action::Select(inner)).unwrap();
            g.apply(Action::CorpChoice(
                crate::corp_extra::orders::Choice::Subroutine(0),
            ))
            .unwrap();
        }
        pass(&mut g, Window::Movement);
        let mut old = serde_json::to_value(&g).unwrap();
        let run = old["run"].as_object_mut().unwrap();
        assert!(run.remove("success_effects").is_some());
        assert_eq!(
            run["on_success"],
            serde_json::json!(if same_copy {
                vec![inner, inner]
            } else {
                vec![first]
            })
        );
        let legacy: Game = serde_json::from_value(old).unwrap();
        for mut branch in [restore(&legacy), restore(&g), g] {
            for _ in 0..32 {
                if !branch.trigger_order().is_empty() {
                    break;
                }
                branch.apply(Continue).unwrap();
            }
            assert_eq!(branch.runner.tags, 6);
            assert_eq!(branch.trigger_order(), [first, inner]);
            let choices = branch.actions();
            assert_eq!(choices.len(), 2);
            assert_ne!(choices[0], choices[1]);
            for choice in choices {
                let mut resumed = restore(&branch);
                resumed.apply(choice).unwrap();
                pass(&mut resumed, Window::Access);
                assert_eq!(resumed.runner.tags, 4);
            }
        }
    }
}

#[test]
fn delayed_success_uses_the_borrowed_row_after_the_encounter_and_trace() {
    for print in ["bandwidth", "checkpoint", "reboot_checkpoint"] {
        let (mut g, _) = encounter_with_copied_rows(print);
        g.runner.tags = 1;
        // Leave the borrowed row unbroken and preserve a grip for damage.
        current(&mut g).unwrap().subs[1].broken = true;
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        if print != "bandwidth" {
            g.apply(Action::Bid(0)).unwrap();
            g = restore(&g);
            g.apply(Action::Bid(0)).unwrap();
        }
        assert_eq!(g.runner.tags, if print == "bandwidth" { 2 } else { 1 });
        pass(&mut g, Window::Movement);
        for mut branch in [restore(&g), g] {
            let grip = branch.runner.hand.len();
            pass(&mut branch, Window::Access);
            assert_eq!(branch.runner.tags, 1, "{print}");
            let damage = if print == "bandwidth" { 0 } else { 3 };
            assert_eq!(branch.runner.hand.len(), grip - damage, "{print}");
        }
    }
}

#[test]
fn delayed_chum_checks_the_next_encounter_after_the_borrowed_row_expires() {
    let mut g = table();
    let target = install(&mut g, "bandwidth");
    let base = strength(&g, target).unwrap();
    let (mut g, _) = copy_rows(g, "chum");
    current(&mut g).unwrap().subs[1].broken = true;
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::EncounterIce);
    assert_eq!(active(&g).unwrap().ice, Some(target));
    assert_eq!(strength(&g, target), Some(base + 2));
    let grip = g.runner.hand.len();
    let mut broken = restore(&g);
    current(&mut broken).unwrap().subs[0].broken = true;
    pass(&mut broken, Window::Movement);
    assert_eq!(broken.runner.hand.len(), grip);
    for mut branch in [restore(&g), g] {
        pass(&mut branch, Window::Movement);
        assert_eq!(branch.runner.hand.len(), grip - 3);
    }
}

#[test]
fn copied_amounts_keep_the_donors_terms_and_the_firing_source_across_restore() {
    use crate::corp_extra::orders::Choice::Amount;
    let choose = |n| Action::CorpChoice(Amount(n));
    for (donor, limit) in [("gatekeeper", 3), ("vampyronassa", 2)] {
        let (mut g, source) = encounter_with_copied_rows(donor);
        g.apply(Continue).unwrap();
        g.apply(Continue).unwrap();
        let prompt = g.prompt.unwrap();
        assert_eq!((g.side, prompt.owner, prompt.source), (Corp, Corp, source));
        let menu = g.actions();
        assert_eq!(menu, (0..=limit).map(choose).collect::<Vec<_>>());
        let seen = g.observe(Corp, &menu).unwrap();
        assert_eq!(seen.offers[limit as usize].amount, Some(i64::from(limit)));
        let n = choose(limit);
        let offer = crate::view::action(&g, &n);
        if donor == "gatekeeper" {
            assert_eq!(offer["amountOffer"]["value"], limit);
        } else {
            assert_eq!(offer["pickPurpose"], "draw");
        }
        let mut resumed = restore(&g);
        assert_eq!(crate::view::action(&resumed, &n), offer);
        assert!(resumed.apply(choose(limit + 1)).is_err());
        let hand = g.corp.hand.len();
        let top = g.corp.deck[0].uid;
        g.apply(choose(0)).unwrap();
        assert_eq!(g.corp.hand.len(), hand);
        resumed.apply(n).unwrap();
        assert_eq!(resumed.corp.hand.len(), hand + limit as usize);
        assert!(resumed.corp.hand.iter().any(|p| p.uid == top));
    }
}

#[test]
fn copied_defense_retains_its_trace_template_after_the_donor_is_derezzed() {
    let (mut g, source) = encounter_with_copied_rows("hunter");
    let print = id("hunter").unwrap();
    assert!(g.ice_has_type(g.piece(source).unwrap(), "sentry"));
    let run = active(&g).unwrap();
    assert_eq!(run.subs.len(), 2);
    assert!(run.subs[0].granted && !run.subs[1].granted);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, source);
    g.apply(Action::Bid(0)).unwrap();
    let mut g = restore(&g);
    let Some(crate::Effect::Trace(bid)) = g.prompt.map(|p| p.effect) else {
        panic!("missing Runner bid")
    };
    assert_eq!(
        bid.row,
        Some(trace7_cards::ice::Template::Printed(print, 0))
    );
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(g.runner.tags, 1);
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.run.is_none());
}
