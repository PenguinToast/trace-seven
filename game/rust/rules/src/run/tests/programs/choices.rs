use super::*;

#[test]
fn simultaneous_full_break_rewards_keep_their_window_and_physical_sources() {
    let mut g = table();
    let a = install(&mut g, "cyberdelia");
    let b = install(&mut g, "cyberdelia");
    let breaker = install(&mut g, "cleaver");
    install(&mut g, "ice_wall");
    encounter(&mut g, "hq");
    g.apply(full(&g, breaker).unwrap()).unwrap();
    let mut g = restore(&g);
    let order = |id| Action::Runner(runner::Choice::Order(id));
    assert_eq!(g.actions(), [order(a), order(b)]);
    for id in [a, b] {
        let offered = action(&g, &order(id));
        assert_eq!(offered["trigger"], "fullBreak");
        assert_eq!(offered["card"], g.uid(id));
    }
    let before = g.runner.credits;
    g.apply(order(b)).unwrap();
    assert_eq!(g.runner.credits, before + 2);
}

#[test]
fn a_pre_bid_reaction_changes_the_contest_base_before_either_bid() {
    let mut g = table();
    let program = install(&mut g, "disrupter");
    let ice = install(&mut g, "hunter");
    crate::trace::begin(
        &mut g,
        ice,
        trace7_cards::trace::Bid {
            row: Some(trace7_cards::ice::Template::Printed(
                id("hunter").unwrap(),
                0,
            )),
            ..trace7_cards::trace::Bid::ABILITY
        },
    )
    .unwrap();
    g.settle().unwrap();
    assert_eq!(crate::trace::pending(&g), Some(3));
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    let Some(crate::Effect::Trace(bid)) = decline.prompt.map(|p| p.effect) else {
        panic!("missing Corp bid")
    };
    assert_eq!(bid.base, 3);
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    let Some(crate::Effect::Trace(bid)) = g.prompt.map(|p| p.effect) else {
        panic!("missing Corp bid")
    };
    assert_eq!(bid.base, 0);
    assert!(g.runner.discard.iter().any(|p| p.uid == program));
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(g.runner.tags, 0);
}

#[test]
fn an_observer_only_sees_the_draw_it_pays_for_and_rechecks_its_budget() {
    for (print, price) in [("bug", 2), ("reboot_bug", 1)] {
        let mut g = table();
        install(&mut g, print);
        g.runner.credits = price;
        g.corp.deck[0].id = id("offworld_office").unwrap();
        g.corp.deck[1].id = id("enigma").unwrap();
        g.draw(Corp, 2).unwrap();
        g.settle().unwrap();
        assert!(g.revealed.is_empty());
        // A single two-card draw produces distinct simultaneous instructions.
        // Their order can be chosen, but neither option may name a hidden card.
        let choices = g.actions();
        assert_eq!(choices.len(), 2);
        assert_ne!(choices[0], choices[1]);
        assert!(choices.iter().all(|a| g.ordered_draw_subject(a).is_none()));
        let mut second = restore(&g);
        second.apply(choices[1].clone()).unwrap();
        second.apply(Action::Answer(true)).unwrap();
        assert_eq!(second.revealed, [id("enigma").unwrap()]);
        assert_eq!(second.runner.credits, 0);
        assert!(second.prompt.is_none());
        g.apply(choices[0].clone()).unwrap();
        assert!(
            g.actions().contains(&Action::Answer(false)),
            "{print} {:?} {:?}",
            g.actions(),
            g.prompt
        );
        let mut later = restore(&g);
        later.apply(Action::Answer(false)).unwrap();
        later.apply(Action::Answer(true)).unwrap();
        assert_eq!(later.revealed, [id("enigma").unwrap()]);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.revealed, [id("offworld_office").unwrap()]);
        assert_eq!(g.runner.credits, 0);
        assert!(g.prompt.is_none());
    }
}

#[test]
fn a_declined_draw_reveal_does_not_consume_the_next_draw() {
    let mut g = table();
    g.this_turn.successful.push("hq".into());
    g.runner.hand[0].id = id("bug").unwrap();
    let source = g.runner.hand[0].uid;
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install { uid, .. } if *uid == source))
        .expect("the successful HQ run permits installation");
    g.apply(play).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == source));
    g.runner.credits = 30;
    for (accept, print) in [(false, "offworld_office"), (true, "enigma")] {
        let card = id(print).unwrap();
        g.corp.deck[0].id = card;
        let uid = g.corp.deck[0].uid;
        g.draw(Corp, 1).unwrap();
        g.settle().unwrap();
        assert_eq!(g.prompt.unwrap().source, source);
        g = restore(&g);
        g.begin_recording();
        g.apply(Action::Answer(accept)).unwrap();
        assert!(g.prompt.is_none());
        assert!(g.corp.hand.iter().any(|p| p.uid == uid));
        assert_eq!(g.runner.credits, if accept { 28 } else { 30 });
        let revealed = g.activity().events.iter().any(
            |e| matches!(&e.fact, crate::Occurrence::Reveal { ids, .. } if ids.contains(&card)),
        );
        assert_eq!(revealed, accept);
    }
}

#[test]
fn naming_an_ice_class_requires_a_successful_matching_expose_to_return_it() {
    let mut g = table();
    let program = install(&mut g, "wari");
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    g.trigger(program, crate::Event::FirstHqSuccess).unwrap();
    g.settle().unwrap();
    g.apply(Action::Answer(true)).unwrap();
    let mut miss = restore(&g);
    miss.apply(runner::subtype_choice("sentry")).unwrap();
    miss.apply(Action::Select(ice)).unwrap();
    assert!(miss.server("hq").unwrap().ice[0].runner_seen);
    g.apply(runner::subtype_choice("barrier")).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(ice)).unwrap();
    assert!(g.corp.hand.iter().any(|p| p.uid == ice));
    assert!(g.runner.discard.iter().any(|p| p.uid == program));
}

#[test]
fn prediction_compares_printed_advancement_on_the_first_access_only() {
    let mut g = table();
    install(&mut g, "rng_key");
    install(&mut g, "exer");
    for card in &mut g.corp.deck {
        card.id = id("offworld_office").unwrap();
    }
    g.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..16 {
        if g.prompt.is_some() {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.actions().len(), 27);
    let mut g = restore(&g);
    let before = g.runner.credits;
    g.apply(Action::Runner(runner::Choice::Amount(4))).unwrap();
    assert!(active(&g).unwrap().run_effects().predictions.is_empty());
    assert_eq!(g.revealed, [id("offworld_office").unwrap()]);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.credits, before + 3);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.actions(), [Encounter(Choice::Steal)]);
}

#[test]
fn removal_keeps_the_counter_limit_for_a_restored_heap_selection() {
    let mut g = table();
    let uid = install(&mut g, "trope");
    for _ in 0..3 {
        let card = g.runner.hand.pop().unwrap();
        g.runner.discard.push(card);
    }
    g.piece_mut(uid).unwrap().power = 2;
    let first = g.runner.discard[0].uid;
    let second = g.runner.discard[1].uid;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert!(g.runner.removed.iter().any(|p| p.uid == uid));
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(first)));
    g.apply(Action::Select(second)).unwrap();
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.clicks, 3);
}

#[test]
fn adjacent_swaps_follow_the_ice_and_recalculate_options_during_one_encounter() {
    let mut g = table();
    let program = install(&mut g, "surfer");
    let inner = install(&mut g, "enigma");
    let middle = install(&mut g, "enigma");
    let outer = install(&mut g, "ice_wall");
    encounter(&mut g, "hq");
    let activate = Action::Ability {
        uid: program,
        index: 0,
    };
    g.apply(activate.clone()).unwrap();
    let pick = |uid| Action::Runner(runner::Choice::Pick(uid));
    assert_eq!(g.actions(), [pick(middle)]);
    let mut g = restore(&g);
    g.apply(pick(middle)).unwrap();
    assert_eq!(active(&g).unwrap().ice, Some(outer));
    assert_eq!(active(&g).unwrap().position, 2);
    assert_eq!(g.runner.credits, 10);
    g.apply(activate).unwrap();
    assert_eq!(g.actions(), [pick(inner), pick(middle)]);
}

fn after_passing(g: &mut Game, server: &str) {
    g.apply(Action::Run(server.to_owned())).unwrap();
    for _ in 0..24 {
        if g.prompt.is_some() {
            return;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("No pass reaction")
}

#[test]
fn a_trash_cost_precedes_the_private_corp_rez_decision_and_a_poor_corp_cannot_choose() {
    let mut g = table();
    let program = install(&mut g, "false_echo");
    let ice = install(&mut g, "enigma");
    g.piece_mut(ice).unwrap().rezzed = false;
    g.corp.credits = 8;
    after_passing(&mut g, "hq");
    assert_eq!(g.side, Runner);
    let mut poor = restore(&g);
    poor.corp.credits = 0;
    poor.apply(Action::Answer(true)).unwrap();
    assert!(poor.corp.hand.iter().any(|p| p.uid == ice));
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.side, Corp);
    assert!(g.runner.discard.iter().any(|p| p.uid == program));
    let mut g = restore(&g);
    let fee = g.ice_rez_cost(g.piece(ice).unwrap()).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.piece(ice).unwrap().rezzed);
    assert_eq!(g.corp.credits, 8 - fee);
}

#[test]
fn following_a_rezzed_copy_moves_the_run_inside_the_copy_without_passing_twice() {
    let mut g = table();
    install(&mut g, "copycat");
    let a = install(&mut g, "red_tape");
    let b = install(&mut g, "red_tape");
    let copy = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(copy);
    after_passing(&mut g, "hq");
    assert_eq!(active(&g).unwrap().ice, Some(a));
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(b)).unwrap();
    let r = active(&g).unwrap();
    assert_eq!(
        (r.server.as_str(), r.ice, r.position, r.passed),
        ("rd", Some(b), 1, 1)
    );
}

fn instead(g: &mut Game, name: &str) {
    let uid = install(g, name);
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    for _ in 0..16 {
        if g.prompt.is_some() {
            return;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("Did not reach the replacement question");
}

#[test]
fn grim_cannot_erase_the_optional_hq_replacement_the_run_already_owns() {
    let mut g = table();
    install(&mut g, "grim");
    let uid = install(&mut g, "expert_schedule_analyzer");
    let other = install(&mut g, "corroder");
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    for _ in 0..20 {
        if g.actions().contains(&Action::Select(uid)) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    for lost in [uid, other] {
        let mut run = restore(&g);
        run.apply(Action::Select(lost)).unwrap();
        assert!(run.runner.discard.iter().any(|p| p.uid == lost));
        for _ in 0..16 {
            if run.prompt.is_some() {
                break;
            }
            run.apply(Continue).unwrap();
        }
        let mut yes = restore(&run);
        let expected = yes.corp.hand.iter().map(|p| p.id).collect::<Vec<_>>();
        assert!(!expected.is_empty());
        yes.apply(Action::Answer(true)).unwrap();
        assert_eq!(yes.revealed, expected);
        assert!(yes.this_turn.breached.is_empty());
        run.apply(Action::Answer(false)).unwrap();
        assert_eq!(run.this_turn.breached, ["hq"]);
        assert!(run.revealed.is_empty());
    }
}

#[test]
fn a_new_installation_of_red_team_cannot_fund_the_prior_run() {
    let mut g = table();
    let uid = install(&mut g, "red_team");
    g.piece_mut(uid).unwrap().credits = 12;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    for reinstalled in [false, true] {
        let mut run = g.clone();
        if reinstalled {
            let card = run.rig.pop().unwrap();
            run.forget_installation(&card);
            run.rig.push(card);
        }
        let mut run = restore(&run);
        let before = run.runner.credits;
        for _ in 0..16 {
            if !run.this_turn.breached.is_empty() {
                break;
            }
            run.apply(Continue).unwrap();
        }
        assert_eq!(run.this_turn.breached, ["hq"]);
        let taken = if reinstalled { 0 } else { 3 };
        assert_eq!(run.runner.credits, before + taken);
        assert_eq!(run.piece(uid).unwrap().credits, 12 - taken);
    }
}

#[test]
fn an_optional_replacement_does_not_change_the_original_breach_on_decline() {
    let mut g = table();
    instead(&mut g, "expert_schedule_analyzer");
    let mut saved = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.this_turn.breached, ["hq"]);
    assert!(g.revealed.is_empty());
    let hand = saved.corp.hand.iter().map(|p| p.id).collect::<Vec<_>>();
    saved.apply(Action::Answer(true)).unwrap();
    assert_eq!(saved.revealed, hand);
    assert!(saved.this_turn.breached.is_empty());
}

#[test]
fn looking_at_rd_keeps_duplicate_choices_but_never_emits_positions_or_reusable_handles() {
    let mut g = table();
    g.corp.deck[0].id = id("offworld_office").unwrap();
    let top = g.corp.deck[0].uid;
    instead(&mut g, "keyhole");
    let offers = g.actions();
    assert_eq!(offers.len(), 3);
    assert_eq!(offers.last(), Some(&Action::Select(top)));
    for a in offers {
        let row = action(&g, &a);
        assert!(row["card"].is_null() && row["deckPosition"].is_null());
        assert_eq!(row["cardPick"], true);
    }
    let mut g = restore(&g);
    let before = g.random_index;
    g.apply(Action::Select(top)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == top && p.faceup));
    assert!(g.random_index > before);
    assert!(g.this_turn.breached.is_empty());
}

#[test]
fn a_remote_card_with_advancement_is_never_a_shuffle_target() {
    let mut g = table();
    let mut remote = |site: &str| {
        let mut card = g.corp.deck.pop().unwrap();
        card.id = id("offworld_office").unwrap();
        let uid = card.uid;
        g.servers.push(crate::Server {
            id: site.into(),
            root: vec![card],
            ice: Vec::new(),
        });
        uid
    };
    let a = remote("remote1");
    let b = remote("remote2");
    g.piece_mut(a).unwrap().rezzed = false;
    g.piece_mut(b).unwrap().rezzed = false;
    g.piece_mut(b).unwrap().advancement = 1;
    instead(&mut g, "analog_dreamers");
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(a), Action::Answer(false)]);
    g.apply(Action::Select(a)).unwrap();
    assert!(g.corp.deck.iter().any(|p| p.uid == a));
    assert!(g.server("remote2").unwrap().root.iter().any(|p| p.uid == b));
    assert!(g.this_turn.breached.is_empty());
}

#[test]
fn on_success_reveal_and_forcing_a_draw_remain_separate_decisions() {
    let mut g = table();
    let source = install(&mut g, "equivocation");
    g.corp.deck[0].id = id("offworld_office").unwrap();
    let top = g.corp.deck[0].uid;
    g.trigger(source, crate::Event::SuccessfulRd).unwrap();
    g.settle().unwrap();
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert!(decline.revealed.is_empty());
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.revealed.as_slice(), [id("offworld_office").unwrap()]);
    let mut g = restore(&g);
    assert_eq!(g.corp.deck[0].uid, top);
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.corp.hand.iter().any(|q| q.uid == top));
}

#[test]
fn the_first_ice_is_local_and_the_swap_can_spend_a_shared_counter() {
    let mut g = table();
    let local = install(&mut g, "ice_wall");
    let distant = install(&mut g, "enigma");
    let other = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(other);
    let program = install(&mut g, "cordyceps");
    let shared = install(&mut g, "hivemind");
    g.piece_mut(program).unwrap().virus = 2;
    g.piece_mut(shared).unwrap().virus = 1;
    g.apply(Action::Run("hq".into())).unwrap();
    g.trigger(program, crate::Event::SuccessfulCentral).unwrap();
    g.settle().unwrap();
    let pick = |uid| Action::Runner(runner::Choice::Pick(uid));
    assert_eq!(
        g.actions(),
        [pick(local), Action::Runner(runner::Choice::Pass)]
    );
    g.apply(pick(local)).unwrap();
    g.apply(pick(distant)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.server("hq").unwrap().ice[0].uid, local);
    g.apply(pick(shared)).unwrap();
    assert_eq!(g.server("hq").unwrap().ice[0].uid, distant);
    assert_eq!(g.server("rd").unwrap().ice[0].uid, local);
    assert_eq!(g.piece(shared).unwrap().virus, 0);
    assert_eq!(g.piece(program).unwrap().virus, 2);
    assert_eq!(g.piece(program).unwrap().used, Some(g.serial));
}

#[test]
fn chosen_server_expires_and_only_the_first_unbroken_row_is_ignored() {
    let mut g = table();
    let program = install(&mut g, "tracker");
    let inner = install(&mut g, "enigma");
    let outer = install(&mut g, "ice_wall");
    let activate = Action::Ability {
        uid: program,
        index: 0,
    };
    assert!(!g.actions().contains(&activate));
    g.trigger(program, crate::Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert!(
        g.actions()
            .contains(&Action::Runner(runner::Choice::Assign(None)))
    );
    g.apply(Action::Runner(runner::Choice::Assign(Some("hq".into()))))
        .unwrap();
    let mut next_turn = g.clone();
    runner::turn_end(&mut next_turn).unwrap();
    // Collecting end triggers still belongs to the closing Runner turn.
    assert_eq!(next_turn.selected_site(program), Some("hq"));
    next_turn.begin_turn(crate::Side::Corp).unwrap();
    let next_turn = restore(&next_turn);
    assert_eq!(next_turn.selected_site(program), None);
    assert!(!next_turn.actions().contains(&activate));
    g.apply(activate).unwrap();
    assert_eq!((g.runner.clicks, g.runner.credits), (3, 10));
    pass(&mut g, Window::EncounterIce);
    assert_eq!(active(&g).unwrap().ice, Some(outer));
    g.begin_recording();
    pass(&mut g, Window::Movement);
    assert!(active(&g).unwrap().subs[0].fired);
    assert!(!active(&g).unwrap().spec.stop_first_subroutine);
    let skipped = g.cascades().next().unwrap();
    assert!(skipped.complete && skipped.firing.is_none());
    assert_eq!(skipped.rows[0].status, crate::run::cascade::Status::Skipped);
    let mut g = restore(&g);
    pass(&mut g, Window::EncounterIce);
    assert_eq!(active(&g).unwrap().ice, Some(inner));
}

#[test]
fn paying_to_remove_tags_is_capped_by_existing_tags_and_available_credits() {
    let mut g = table();
    let program = install(&mut g, "misdirection");
    g.runner.tags = 5;
    g.runner.credits = 4;
    let activate = Action::Ability {
        uid: program,
        index: 0,
    };
    g.apply(activate).unwrap();
    let mut g = restore(&g);
    let option = |n| Action::Runner(runner::Choice::Amount(n));
    assert_eq!(g.actions(), (0..=4).map(option).collect::<Vec<_>>());
    assert_eq!(g.runner.clicks, 2);
    let mut pass = g.clone();
    pass.apply(option(0)).unwrap();
    assert_eq!((pass.runner.tags, pass.runner.credits), (5, 4));
    g.apply(option(3)).unwrap();
    assert_eq!((g.runner.tags, g.runner.credits), (2, 1));
}

#[test]
fn a_hosted_bypass_checks_the_current_ice_classes_and_charges_per_subroutine() {
    let mut g = table();
    let uid = install(&mut g, "enigma");
    let parasite = install(&mut g, "physarum_entangler");
    g.piece_mut(parasite).unwrap().host = Some(uid);
    let mut changed = g.clone();
    let convert = install(&mut changed, "chromatophores");
    changed.piece_mut(convert).unwrap().host = Some(uid);
    encounter(&mut changed, "hq");
    assert!(changed.ice_has_type(changed.piece(uid).unwrap(), "barrier"));
    assert!(changed.ice_has_type(changed.piece(uid).unwrap(), "sentry"));
    let before = g.runner.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.credits, before - 2);
    assert_eq!(active(&g).unwrap().bypassed, Some(uid));
    g.purge().unwrap();
    g.settle().unwrap();
    assert!(!g.rig.iter().any(|p| p.uid == parasite));
}

#[test]
fn free_trash_on_the_first_hand_access_expires_before_the_next_agenda() {
    let mut g = table();
    install(&mut g, "hq_interface");
    for p in &mut g.corp.hand {
        p.id = id("offworld_office").unwrap();
    }
    let source = g.runner.hand[0].uid;
    let event = id("reboot_for_the_laughs").unwrap();
    g.runner.hand[0].id = event;
    g.apply(Action::Play {
        uid: source,
        cost: event.card().cost.unwrap(),
    })
    .unwrap();
    pass(&mut g, Window::Access);
    let first = g.accessed_card().unwrap();
    assert!(g.actions().contains(&Encounter(Choice::Steal)));
    let mut g = restore(&g);
    g.apply(Encounter(Choice::FreeTrash(source))).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == first && p.faceup));
    assert_eq!(active(&g).unwrap().breach.hq_accessed, 2);
    assert_eq!(g.actions(), [Encounter(Choice::Steal)]);
}

#[test]
fn first_deck_access_must_trash_an_agenda_but_the_next_may_be_stolen() {
    let mut g = table();
    let tool = install(&mut g, "reboot_termite");
    install(&mut g, "exer");
    for p in &mut g.corp.deck {
        p.id = id("offworld_office").unwrap();
    }
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let agenda = g.accessed_card().unwrap();
    let force = Encounter(Choice::FreeTrash(tool));
    assert_eq!(g.actions(), std::slice::from_ref(&force));
    let mut g = restore(&g);
    g.apply(force).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == agenda && p.faceup));
    assert_ne!(g.accessed_card(), Some(agenda));
    assert_eq!(g.actions(), [Encounter(Choice::Steal)]);
    assert_eq!(active(&g).unwrap().run_effects().rd_accessed, 2);
}

#[test]
fn infecting_the_matching_ice_unlocks_breaks_until_the_next_purge() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let program = install(&mut g, "reboot_dvesha");
    let wrong = install(&mut g, "reboot_moha");
    encounter(&mut g, "hq");
    let infect = |uid| Action::Ability { uid, index: 0 };
    assert!(full(&g, program).is_none());
    assert!(!g.actions().contains(&infect(wrong)));
    let before = g.runner.credits;
    g.apply(infect(program)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.runner.credits, before - 3);
    assert_eq!(g.piece(ice).unwrap().virus, 1);
    assert!(full(&g, program).is_some());
    g.purge().unwrap();
    assert!(full(&g, program).is_none());
}

#[test]
fn a_paid_pump_commits_a_server_but_the_same_run_can_keep_pumping() {
    let mut g = table();
    let _defense = install(&mut g, "rototurret");
    let uid = install(&mut g, "reboot_trailblazer");
    encounter(&mut g, "hq");
    let pump = Encounter(Choice::Pump {
        uid,
        cost: 1,
        amount: 1,
    });
    g.apply(pump.clone()).unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&pump));
    assert!(g.blocked_servers(uid).next().is_none());
    g.run = None;
    assert_eq!(g.blocked_servers(uid).collect::<Vec<_>>(), ["hq"]);
    start(&mut g, "hq", None, trace7_cards::Run::ANY).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert!(!g.actions().contains(&pump));
    g.trash(uid).unwrap();
    assert!(g.blocked_servers(uid).next().is_none());
}

#[test]
fn an_ice_class_declaration_is_public_and_cleared_when_the_program_returns() {
    let mut g = table();
    let program = install(&mut g, "chameleon");
    install(&mut g, "ice_wall");
    g.trigger(program, crate::Event::Installed).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let choice = runner::subtype_choice;
    let ability = Action::Ability {
        uid: program,
        index: 0,
    };
    let classes = ["barrier", "code gate", "sentry"];
    assert_eq!(g.actions(), classes.map(choice));
    assert!(g.apply(choice("psi")).is_err());
    let Some(runner::Pending::DeclareClass { types, .. }) = &mut g.runner_pending else {
        panic!("expected a class declaration")
    };
    types.reverse();
    let mut g = restore(&g);
    for name in classes {
        let mut trial = g.clone();
        assert_eq!(action(&trial, &choice(name))["mode"], name);
        trial.apply(choice(name)).unwrap();
        start(&mut trial, "hq", None, trace7_cards::Run::ANY).unwrap();
        pass(&mut trial, Window::EncounterIce);
        assert_eq!(trial.actions().contains(&ability), name == "barrier");
    }
    g.apply(choice("sentry")).unwrap();
    assert_eq!(
        g.declared_class(g.piece(program).unwrap()),
        Some(trace7_cards::Class::Sentry)
    );
    runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    assert!(g.runner.hand.iter().any(|p| p.uid == program));
    assert_eq!(g.declared_class(g.piece(program).unwrap()), None);
}

#[test]
fn sipa_can_swap_a_passed_bioroid_with_hosted_ice_or_decline() {
    let mut g = table();
    let center = super::super::roots::remote(&mut g, "remote1", &[("awakening_center", true)])[0];
    let hosted = crate::test_support::hosted_ice(&mut g, center, "viktor_1_0", false);
    let outer = install(&mut g, "eli_1_0");
    let program = install(&mut g, "corroder");
    install(&mut g, "sipa");
    encounter(&mut g, "hq");
    g.apply(full(&g, program).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    let mut accepted = restore(&g);
    let pick = Action::Runner(runner::Choice::Pick(hosted));
    let decline = Action::Runner(runner::Choice::Pass);
    assert!(g.actions().contains(&pick));
    assert!(g.actions().contains(&decline));
    g.apply(decline).unwrap();
    accepted.apply(pick).unwrap();
    for (state, protector, child) in [(&g, outer, hosted), (&accepted, hosted, outer)] {
        let state = restore(state);
        assert_eq!(state.server("hq").unwrap().ice[0].uid, protector);
        assert_eq!(state.piece(child).unwrap().host, Some(center));
        let r = active(&state).unwrap();
        assert_eq!(r.position, 1);
        assert!(r.has_passed_ice(outer) && !r.has_passed_ice(hosted));
    }
}

#[test]
fn first_fully_broken_outer_ice_can_be_swapped_before_movement() {
    let mut g = table();
    let inner = install(&mut g, "enigma");
    let outer = install(&mut g, "ice_wall");
    let program = install(&mut g, "corroder");
    install(&mut g, "sipa");
    encounter(&mut g, "hq");
    let clear = full(&g, program).unwrap();
    g.apply(clear).unwrap();
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    let pick = |p| Action::Runner(runner::Choice::Pick(p));
    assert!(g.actions().contains(&Action::Runner(runner::Choice::Pass)));
    assert!(!g.actions().contains(&pick(outer)));
    g.apply(pick(inner)).unwrap();
    assert_eq!(g.server("hq").unwrap().ice[0].uid, outer);
    assert_eq!(active(&g).unwrap().position, 2);
    assert_eq!(g.runner_state.this_turn.broke_outer, Some(g.serial));
}

#[test]
fn a_secondary_power_break_uses_either_allowed_subtype_and_only_spends_one_power() {
    for (print, expected) in [
        ("neural_katana", true),
        ("rototurret", true),
        ("enigma", false),
    ] {
        let mut g = table();
        install(&mut g, print);
        let uid = install(&mut g, "reboot_walrus");
        g.trigger(uid, crate::Event::Installed).unwrap();
        g.settle().unwrap();
        encounter(&mut g, "hq");
        let pump = || {
            Encounter(Choice::Pump {
                uid,
                cost: 1,
                amount: 1,
            })
        };
        for _ in 0..3 {
            g.apply(pump()).unwrap();
        }
        let ability = Action::Ability { uid, index: 0 };
        assert_eq!(g.actions().contains(&ability), expected);
        if expected {
            g.apply(ability).unwrap();
            assert_eq!(g.piece(uid).unwrap().power, 1);
        }
    }
}
