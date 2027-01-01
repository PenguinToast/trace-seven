//! Recheck turn-boundary payouts, simultaneous choices and forced
//! targets in Smart and Manual, including interrupted and restored orders.
use super::*;

#[test]
fn a_known_payout_precedes_an_independent_assignment_or_prediction_only_in_smart() {
    for (seat, choice, payout, amount) in [
        (Runner, "tsakhia_bankhar_gantulga", "daily_casts", 2),
        (Corp, "balanced_coverage", "refuge_campaign", 2),
        (Corp, "the_holo_man", "public_access_plaza", 1),
        (Corp, "cayambe_grid", "ubiquitous_vig", 3),
    ] {
        let mut manual = table();
        install(&mut manual, choice);
        let source = install(&mut manual, payout);
        if payout == "daily_casts" {
            manual.piece_mut(source).unwrap().credits = 8;
        }
        if payout == "ubiquitous_vig" {
            manual.piece_mut(source).unwrap().advancement = amount;
            install(&mut manual, "palisade");
            install(&mut manual, "ice_wall");
        }
        manual.begin_turn(seat).unwrap();
        let mut smart = manual.clone();
        preferences(&mut smart, [false; 2], [false; 2]);
        let before = manual.player(seat).credits;
        for _ in 0..2 {
            manual.apply(Action::Continue).unwrap();
            smart.apply(Action::Continue).unwrap();
        }
        assert_eq!(manual.player(seat).credits, before, "{choice}");
        let order = manual
            .legal_actions()
            .into_iter()
            .find(|a| match a {
                Action::Runner(c) => manual
                    .ordered_runner_trigger(c)
                    .is_some_and(|t| t.source == source),
                _ => manual.ordered_source(a) == Some(source),
            })
            .unwrap();
        manual.apply(order).unwrap();
        assert_eq!(smart.player(seat).credits, before + amount, "{choice}");
        assert!(smart.legal_actions().len() > 1, "{choice}");
        assert_eq!(manual.legal_actions(), smart.legal_actions(), "{choice}");
        assert_eq!(
            restore(&smart).legal_actions(),
            manual.legal_actions(),
            "{choice}"
        );
    }
}

#[test]
fn a_held_copy_only_needs_ordering_if_its_turn_start_effect_can_change_a_face() {
    let mut g = table();
    preferences(&mut g, [false; 2], [false; 2]);
    let payout = install(&mut g, "daily_casts");
    g.piece_mut(payout).unwrap().credits = 8;
    let host = install(&mut g, "matryoshka");
    let mut held = g.runner.deck.pop().unwrap();
    held.id = id("matryoshka").unwrap();
    held.host = Some(host);
    held.faceup = true;
    let uid = held.uid;
    g.hosted.push(held);
    g.begin_turn(Runner).unwrap();
    let before = g.runner.credits;
    let mut facedown = restore(&g);
    facedown.piece_mut(uid).unwrap().faceup = false;
    for branch in [&mut g, &mut facedown] {
        branch.apply(Action::Continue).unwrap();
        branch.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.runner.credits, before + 2);
    // Resolving the payout opens the ordinary paid response, which
    // remains a separate legal boundary even with Smart timing enabled.
    assert_eq!(g.phase, Phase::Response);
    for _ in 0..2 {
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.phase, Phase::Action);
    assert_eq!(facedown.runner.credits, before);
    let options = facedown.legal_actions();
    assert_eq!(options.len(), 2);
    assert!(options.iter().all(|a| matches!(
        a, Action::Runner(c) if facedown.ordered_runner_trigger(c).is_some()
    )));
}

#[test]
fn end_of_turn_identity_and_optional_agenda_share_the_same_order() {
    let mut manual = table();
    manual.active = Corp;
    manual.side = Corp;
    manual.phase = Phase::End;
    manual.corp.identity.id = id("jinteki_restoring_humanity").unwrap();
    let identity = manual.corp.identity.uid;
    let mut facedown = manual.corp.deck.pop().unwrap();
    facedown.faceup = false;
    manual.corp.discard.push(facedown);
    let mut agenda = manual.corp.deck.pop().unwrap();
    agenda.id = id("off_the_books").unwrap();
    agenda.faceup = true;
    agenda.agenda = 1;
    let dividend = agenda.uid;
    manual.corp.scored.push(agenda);
    let before = manual.corp.credits;
    let mut smart = manual.clone();
    preferences(&mut smart, [false; 2], [false; 2]);
    for g in [&mut manual, &mut smart] {
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.corp.credits, before);
        let menu = g.legal_actions();
        assert_eq!(menu.len(), 2);
        let choose = |uid| {
            menu.iter()
                .find(|a| g.ordered_source(a) == Some(uid))
                .unwrap()
                .clone()
        };
        let mut first = restore(g);
        first.apply(choose(identity)).unwrap();
        assert_eq!(first.corp.credits, before + 1);
        assert!(first.legal_actions().contains(&Action::Answer(false)));
        let mut last = restore(g);
        last.apply(choose(dividend)).unwrap();
        assert_eq!(last.corp.credits, before);
        last.apply(Action::Answer(false)).unwrap();
        assert_eq!(last.corp.credits, before + 1);
        assert_eq!(last.piece(dividend).unwrap().agenda, 1);
    }
}

#[test]
fn an_independent_power_gain_can_precede_a_private_optional_advancement() {
    for (print, eligible) in [("palisade", false), ("ice_wall", true)] {
        let mut g = table();
        g.phase = Phase::End;
        g.active = Corp;
        g.side = Corp;
        g.corp.identity.id = id("pt_untaian_lifes_building_blocks").unwrap();
        g.corp.hand.truncate(3);
        let source = install(&mut g, "phat_gioan_baotixita");
        let target = install(&mut g, print);
        g.piece_mut(target).unwrap().rezzed = false;
        let mut smart = g.clone();
        preferences(&mut smart, [false; 2], [false; 2]);
        let balance = g.corp.credits;
        for branch in [&mut g, &mut smart] {
            branch.apply(Action::Continue).unwrap();
            branch.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.trigger_order().len(), 2);
        assert_eq!(smart.piece(source).unwrap().power, 1);
        assert_eq!(smart.corp.credits, balance);
        assert_eq!(smart.piece(target).unwrap().advancement, 0);
        if eligible {
            let mut smart = restore(&smart);
            assert!(smart.legal_actions().contains(&Action::Select(target)));
            assert!(smart.legal_actions().contains(&Action::Answer(false)));
            smart.apply(Action::Select(target)).unwrap();
            assert_eq!(smart.corp.credits, balance - 1);
            assert_eq!(smart.piece(target).unwrap().advancement, 1);
        } else {
            assert_eq!(smart.active, Runner);
        }
    }
}

#[test]
fn smart_derez_waits_for_consent_and_only_resolves_a_single_free_target() {
    let mut manual = table();
    let source = install(&mut manual, "maglectric_rapid_748_mod");
    let ice = install(&mut manual, "ice_wall");
    let mut smart = manual.clone();
    preferences(&mut smart, [false; 2], [false; 2]);
    let mut two = smart.clone();
    install(&mut two, "palisade");
    for g in [&mut manual, &mut smart, &mut two] {
        g.trigger(source, crate::Event::SuccessfulHq).unwrap();
        let actions = g.resolve_forced().unwrap();
        assert!(actions.contains(&Action::Answer(false)));
        assert!(g.piece(ice).unwrap().rezzed);
        g.apply(Action::Answer(true)).unwrap();
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
    }
    let pick = Action::Runner(runner::Choice::Pick(ice));
    assert_eq!(two.legal_actions().len(), 2);
    assert_eq!(manual.legal_actions(), [pick.clone()]);
    assert!(!smart.piece(ice).unwrap().rezzed);
    let mut manual = restore(&manual);
    manual.apply(pick).unwrap();
    assert!(!manual.piece(ice).unwrap().rezzed);
    assert_eq!(manual.legal_actions(), smart.legal_actions());

    let mut paid = table();
    preferences(&mut paid, [false; 2], [false; 2]);
    let source = install(&mut paid, "rubicon_switch");
    let ice = install(&mut paid, "ice_wall");
    paid.runner_state.this_turn.rezzed_ice.record(ice);
    let credits = paid.runner.credits;
    paid.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    assert_eq!(
        paid.legal_actions(),
        [Action::Runner(runner::Choice::Pick(ice))]
    );
    assert!(paid.piece(ice).unwrap().rezzed);
    assert_eq!(paid.runner.credits, credits);
}

#[test]
fn first_run_preview_rechecks_stack_at_resolution_under_both_policies() {
    for manual in [false, true] {
        let mut g = table();
        preferences(&mut g, [manual; 2], [manual; 2]);
        let source = install(&mut g, "prognostic_q_loop");
        g.trigger(source, crate::Event::FirstRunStarted).unwrap();
        let mut empty = g.clone();
        empty.runner.deck.clear();
        assert!(g.resolve_forced().unwrap().contains(&Action::Answer(true)));
        empty.resolve_forced().unwrap();
        assert!(empty.prompt.is_none());
        assert_eq!(empty.phase, Phase::Action);
    }
}

#[test]
fn scheduled_derez_only_skips_a_single_mandatory_target_in_smart() {
    use crate::corp::temporary::{DelayedDerez, DerezTarget};
    let mut manual = table();
    manual.phase = Phase::End;
    let mut source = manual.corp.deck.pop().unwrap();
    source.id = id("lightning_laboratory").unwrap();
    source.faceup = true;
    manual.deferred_derezzes.push(DelayedDerez {
        source: crate::Source::from(&source),
        target: DerezTarget::Ice {
            site: "hq".into(),
            count: 2,
        },
        scope: None,
    });
    manual.corp.scored.push(source);
    let only = install(&mut manual, "palisade");
    let mut smart = manual.clone();
    preferences(&mut smart, [false; 2], [false; 2]);
    let mut two = smart.clone();
    install(&mut two, "ice_wall");
    for g in [&mut two, &mut manual, &mut smart] {
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(two.legal_actions().len(), 2);
    assert_eq!(manual.legal_actions(), [Action::Select(only)]);
    let mut manual = restore(&manual);
    manual.apply(Action::Select(only)).unwrap();
    assert!(!smart.piece(only).unwrap().rezzed);
    assert_eq!(manual.legal_actions(), smart.legal_actions());
    assert_eq!(manual.turn, smart.turn);
    assert_eq!(manual.serial, smart.serial);
    assert_eq!(manual.random_index, smart.random_index);
}

#[test]
fn mandatory_storage_skips_only_a_sole_target_for_its_owner_in_smart() {
    let mut manual = table();
    manual.active = Corp;
    manual.side = Corp;
    manual.corp.clicks = 3;
    let mut agenda = manual.corp.deck.pop().unwrap();
    agenda.id = id("glenn_station").unwrap();
    let uid = agenda.uid;
    manual.enter_score_area(agenda, Corp, false).unwrap();
    let store = Action::Ability { uid, index: 0 };
    manual.corp.hand.truncate(2);
    let mut two = manual.clone();
    preferences(&mut two, [false, true], [false; 2]);
    two.apply(store.clone()).unwrap();
    assert_eq!(two.legal_actions().len(), 2);
    assert!(two.stored_cards(uid).next().is_none());

    manual.corp.hand.truncate(1);
    let target = manual.corp.hand[0].uid;
    let print = manual.corp.hand[0].id;
    let mut smart = manual.clone();
    preferences(&mut manual, [true, false], [false; 2]);
    preferences(&mut smart, [false, true], [false; 2]);
    same_decision(&manual, &smart);
    manual.apply(store.clone()).unwrap();
    assert_eq!(manual.legal_actions(), [Action::Select(target)]);
    let mut manual = restore(&manual);
    manual.apply(Action::Select(target)).unwrap();
    smart.begin_recording();
    smart.apply(store).unwrap();
    assert!(smart.activity().events.iter().any(|e| e.fact
        == crate::Occurrence::ForcedChoice {
            side: Corp,
            id: print,
            prompt: crate::ForcedPrompt::StoreFromHq,
        }));
    for g in [&manual, &smart] {
        assert_eq!(g.corp.clicks, 2);
        assert_eq!(g.stored_cards(uid).next().unwrap().uid, target);
        assert!(g.corp.hand.is_empty());
    }
    assert_eq!(manual.legal_actions(), smart.legal_actions());
    assert_eq!(manual.random_index, smart.random_index);
}

#[test]
fn mandatory_ice_advancement_skips_only_the_smart_single_target() {
    use crate::corp_extra::orders::Choice::Mode;
    use trace7_cards::orders::modes::ModeId::{Advance, Draw, Gain};

    for n in [1, 3] {
        let mut manual = table();
        let target = install(&mut manual, "palisade");
        let activate = if n == 1 {
            install(&mut manual, "wall_to_wall");
            manual.begin_turn(Corp).unwrap();
            for a in [
                Action::Continue,
                Action::Continue,
                Action::CorpChoice(Mode(Gain)),
                Action::CorpChoice(Mode(Draw)),
            ] {
                manual.apply(a).unwrap();
            }
            Action::CorpChoice(Mode(Advance))
        } else {
            manual.active = Corp;
            manual.side = Corp;
            manual.corp.clicks = 3;
            let source = &mut manual.corp.hand[0];
            source.id = id("tree_line").unwrap();
            Action::Ability {
                uid: source.uid,
                index: 0,
            }
        };
        let mut smart = manual.clone();
        preferences(&mut smart, [false; 2], [false; 2]);
        same_decision(&manual, &smart);
        let mut two = smart.clone();
        let other = install(&mut two, "ice_wall");
        two.apply(activate.clone()).unwrap();
        let choices = two.legal_actions();
        assert_eq!(choices.len(), 2);
        for uid in [target, other] {
            assert!(choices.contains(&Action::Select(uid)));
            assert_eq!(two.piece(uid).unwrap().advancement, 0);
        }

        manual.apply(activate.clone()).unwrap();
        smart.apply(activate).unwrap();
        // The expended card is revealed on activation. Manual's extra
        // target command starts a new disclosure frame.
        assert_eq!(manual.revealed, smart.revealed);
        assert_eq!(manual.legal_actions(), [Action::Select(target)]);
        let mut manual = restore(&manual);
        manual.apply(Action::Select(target)).unwrap();
        assert_eq!(manual.piece(target).unwrap().advancement, n);
        assert_eq!(smart.piece(target).unwrap().advancement, n);
        assert_eq!(manual.corp.credits, smart.corp.credits);
        assert_eq!(manual.corp.clicks, smart.corp.clicks);
        assert_eq!(manual.legal_actions(), smart.legal_actions());
        assert_eq!(manual.random_index, smart.random_index);
    }
}
