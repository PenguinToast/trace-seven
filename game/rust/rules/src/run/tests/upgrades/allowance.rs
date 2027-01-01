use super::*;

fn assert_access_closed(g: &Game, closed: bool) {
    // Each seat's decision projection is available only to that actor.
    for seat in [Runner, Corp] {
        let mut actor = g.clone();
        actor.side = seat;
        let run = actor.observe(seat, &[]).unwrap().run.unwrap();
        assert_eq!(run.no_access, closed);
    }
}

#[test]
fn hudson_counts_the_kitsune_access_that_triggered_ganked() {
    for (print, cap) in [("hudson_1_0", 1), ("reboot_hudson_1_0", 0)] {
        for reopen in [false, true] {
            let mut g = table();
            let ice = install(&mut g, print);
            let site = roots::remote(
                &mut g,
                "remote1",
                &[("offworld_office", false), ("kitsune", true)],
            );
            g.corp.hand[0].id = id("ganked").unwrap();
            let trap = g.corp.hand[0].uid;
            g.apply(Action::Run("remote1".into())).unwrap();
            let owner = RunOwner::current(&g);
            let mut selected = Vec::new();
            let mut returned = false;
            for _ in 0..64 {
                if g.run.is_none() {
                    break;
                }
                let menu = g.actions();
                if RunOwner::current(&g) == owner && selected.len() == 2 {
                    let attack = active(&g).unwrap();
                    assert_eq!(attack.run_effects().actual_accesses, 1);
                    assert_eq!(attack.run_effects().access_limit, Some(cap));
                    assert!(attack.access_blocked());
                    returned = true;
                }
                let action = if let Some(uid) = [trap, ice]
                    .into_iter()
                    .find(|&uid| menu.contains(&Action::Select(uid)))
                {
                    selected.push(uid);
                    Action::Select(uid)
                } else {
                    Continue
                };
                assert!(menu.contains(&action), "{print}: {menu:?}");
                g.apply(action).unwrap();
                if reopen {
                    g = restore(&g);
                }
            }
            assert_eq!(selected, [trap, ice]);
            assert!(returned && g.run.is_none());
            assert_eq!(g.this_turn.successful.servers(), ["remote1"]);
            assert!(g.corp.discard.iter().any(|p| p.uid == trap));
            assert!(!g.piece(site[0]).unwrap().runner_seen);
            assert_eq!(g.runner.points, 0);
        }
    }
}

#[test]
fn hudson_counts_only_paid_accesses_and_keeps_the_current_card_actionable() {
    let mut g = table();
    g.corp.identity.id = id("gagarin_deep_space_expanding_the_horizon").unwrap();
    let ice = install(&mut g, "hudson_1_0");
    let cards = roots::remote(
        &mut g,
        "remote1",
        &[("prisec", false), ("project_atlas", false)],
    );
    g.apply(Action::Run("remote1".into())).unwrap();
    effect(&mut g, ice, Effect::LimitRunAccess(1)).unwrap();
    pass(&mut g, Window::SelectAccess);
    let before = g.runner.credits;
    g.apply(Encounter(Choice::Root(cards[0]))).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().run_effects().actual_accesses, 0);
    assert!(!g.piece(cards[0]).unwrap().runner_seen);
    assert_eq!(g.runner.credits, before);
    assert!(g.actions().contains(&Action::Answer(true)));
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.credits, before - 1);
    assert_eq!(g.accessed_card(), Some(cards[1]));
    assert_eq!(active(&g).unwrap().run_effects().actual_accesses, 1);
    assert!(active(&g).unwrap().access_blocked());
    assert_access_closed(&g, false);
    let mut g = restore(&g);
    assert!(g.actions().contains(&Encounter(Choice::Steal)));
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.points, 2);
    assert!(g.run.is_none());
}

#[test]
fn hudson_exhaustion_follows_the_attack_across_piles_and_direct_accesses() {
    let mut g = table();
    let ice = install(&mut g, "hudson_1_0");
    let upgrade = install(&mut g, "flagship");
    install(&mut g, "r_d_interface");
    run_hq(&mut g);
    let owner = RunOwner::current(&g);
    effect(&mut g, ice, Effect::LimitRunAccess(1)).unwrap();
    g.begin_recording();
    additional_breach(&mut g, "rd").unwrap();
    g.settle().unwrap();
    pass(&mut g, Window::Access);
    let card = g.accessed_card().unwrap();
    assert_eq!(g.access_position(card), ("rd", 1, None));
    assert!(g.activity().events.iter().any(|e| matches!(
        e.fact,
        crate::Occurrence::Accessed {
            index: 1,
            total: None,
            ..
        }
    )));
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!(RunOwner::current(&g), owner);
    assert_eq!(active(&g).unwrap().run_effects().actual_accesses, 1);
    assert_access_closed(&g, true);
    // Flagship exempts itself only from its own rule.
    assert_eq!(g.required_access_source().unwrap().uid, upgrade);
    access_root(&mut g, upgrade).unwrap();
    assert_eq!(RunOwner::current(&g), owner);
    // Once that separate restriction ends Hudson still blocks both routes.
    g.piece_mut(upgrade).unwrap().rezzed = false;
    assert!(g.required_access_source().is_none());
    access_random_hq(&mut g).unwrap();
    let in_hand = g.corp.hand[0].uid;
    instructions::access_in_hand(&mut g, in_hand).unwrap();
    assert_eq!(RunOwner::current(&g), owner);
    assert_eq!(active(&g).unwrap().run_effects().actual_accesses, 1);
    assert_eq!(active(&g).unwrap().useful_accesses(&g, 2), (0, 0));
    // An unrelated breach has its own budget. It cannot restore the attack's.
    breach_server(&mut g, trace7_cards::Central::Rd, true).unwrap();
    g.settle().unwrap();
    for i in 1..=2 {
        pass(&mut g, Window::Access);
        assert_eq!(
            g.access_position(g.accessed_card().unwrap()),
            ("rd", i, Some(2))
        );
        g.apply(Encounter(Choice::Leave)).unwrap();
    }
    assert_eq!(RunOwner::current(&g), owner);
    assert!(active(&g).unwrap().access_blocked());
}

#[test]
fn sync_bre_reduces_each_future_breach_without_retroactively_cutting_a_suspended_one() {
    for reopen in [false, true] {
        let mut g = table();
        let ice = install(&mut g, "sync_bre");
        install(&mut g, "hq_interface");
        g.apply(Action::Run("rd".into())).unwrap();
        let attack = RunOwner::current(&g);
        assert!(!g.has_window_terms());
        additional_breach(&mut g, "hq").unwrap();
        g.settle().unwrap();
        pass(&mut g, Window::Access);
        // Even a captured zero differs from the subsequent live amount.
        assert!(g.has_window_terms());
        effect(&mut g, ice, Effect::ReduceBreach(1)).unwrap();
        if reopen {
            g = restore(&g);
        }
        assert!(g.has_window_terms());
        for i in 1..=2 {
            assert_eq!(
                g.access_position(g.accessed_card().unwrap()),
                ("hq", i, Some(2))
            );
            g.apply(Encounter(Choice::Leave)).unwrap();
        }
        assert_eq!(RunOwner::current(&g), attack);
        // The local quota expired. The fact that HQ was breached
        // remains a run fact even if the attack later changes target.
        let owner = active(&g).unwrap();
        assert!(owner.breach.active.is_none());
        assert_eq!(owner.run_effects().extra_breaches, ["hq"]);
        assert!(g.has_window_terms());
        for _ in 0..2 {
            additional_breach(&mut g, "hq").unwrap();
            g.settle().unwrap();
            pass(&mut g, Window::Access);
            assert!(g.has_window_terms());
            assert_eq!(
                g.access_position(g.accessed_card().unwrap()),
                ("hq", 1, Some(1))
            );
            if reopen {
                g = restore(&g);
            }
            g.apply(Encounter(Choice::Leave)).unwrap();
            assert_eq!(RunOwner::current(&g), attack);
            let owner = active(&g).unwrap();
            assert!(owner.breach.active.is_none());
            assert_eq!(owner.run_effects().extra_breaches, ["hq"]);
            assert!(g.has_window_terms());
        }
        // A direct access never began a breach.
        let target = g.corp.hand[0].uid;
        instructions::access_in_hand(&mut g, target).unwrap();
        g.settle().unwrap();
        assert_eq!(g.accessed_card(), Some(target));
        g.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(RunOwner::current(&g), attack);
        assert_eq!(active(&g).unwrap().run_effects().actual_accesses, 5);
        assert_eq!(active(&g).unwrap().useful_accesses(&g, 1), (0, 1));
    }
}

#[test]
fn legacy_window_modifiers_bind_once_and_do_not_change_the_older_breach() {
    let mut g = table();
    install(&mut g, "r_d_interface");
    install(&mut g, "hq_interface");
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let parent = RunOwner::current(&g);
    additional_breach(&mut g, "hq").unwrap();
    g.settle().unwrap();
    pass(&mut g, Window::Access);
    let child = RunOwner::current(&g);
    let mut old = serde_json::to_value(&g).unwrap();
    let run = &mut old["run"];
    run["suspended"]
        .as_object_mut()
        .unwrap()
        .remove("extra_breaches");
    run["access_penalty"] = 1.into();
    run["access_limit"] = 1.into();
    run["active_breach"]
        .as_object_mut()
        .unwrap()
        .remove("penalty");
    run["suspended"]["active_breach"]
        .as_object_mut()
        .unwrap()
        .remove("penalty");
    let mut imported: Game = serde_json::from_value(old).unwrap();
    assert!(!imported.has_window_terms());
    imported.bind("production-rules", ["starter"; 2]).unwrap();
    for mut next in [imported.clone(), restore(&imported)] {
        assert!(next.has_window_terms());
        assert_eq!(RunOwner::current(&next), child);
        let active_window = active(&next).unwrap();
        assert_eq!(active_window.breach_penalty(), 1);
        let attack = active_window.run_effects();
        assert_eq!(attack.access_penalty, 1);
        assert_eq!(active_window.effect_owner().breach_penalty(), 0);
        assert_eq!(attack.actual_accesses, 2);
        assert!(active_window.access_blocked());
        next.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(RunOwner::current(&next), parent);
        assert!(next.has_window_terms());
        assert_eq!(next.accessed_card(), Some(next.corp.deck[0].uid));
        next.apply(Encounter(Choice::Leave)).unwrap();
        assert!(next.run.is_none());
        assert!(!next.has_window_terms());
    }
}

#[test]
fn grouped_archives_requires_an_unlimited_breach_even_in_a_borrowed_window() {
    for restriction in [
        None,
        Some(Effect::LimitRunAccess(1)),
        Some(Effect::ReduceBreach(1)),
    ] {
        let mut g = table();
        let source = install(&mut g, "hudson_1_0");
        let cards = [g.corp.hand.pop().unwrap(), g.corp.hand.pop().unwrap()];
        let [a, b] = cards.each_ref().map(|p| p.uid);
        g.corp.discard.extend(cards);
        g.apply(Action::Run("rd".into())).unwrap();
        let parent = RunOwner::current(&g);
        if let Some(effect_to_apply) = restriction {
            effect(&mut g, source, effect_to_apply).unwrap();
        }
        additional_breach(&mut g, "archives").unwrap();
        g.settle().unwrap();
        pass(&mut g, Window::SelectAccess);
        let mut g = restore(&g);
        assert_eq!(g.can_group_archives(), restriction.is_none());
        let menu = g.actions();
        for uid in [a, b] {
            assert!(menu.contains(&Encounter(Choice::Archives(uid))));
        }
        g.apply(Encounter(Choice::Archives(b))).unwrap();
        assert_eq!(g.accessed_card(), Some(b));
        g.apply(Encounter(Choice::Leave)).unwrap();
        if restriction.is_none() {
            assert_eq!(g.accessed_card(), Some(a));
            g.apply(Encounter(Choice::Leave)).unwrap();
        }
        assert_eq!(RunOwner::current(&g), parent);
        assert_eq!(
            active(&g).unwrap().run_effects().actual_accesses,
            if restriction.is_none() { 2 } else { 1 }
        );
    }
}

#[test]
fn smart_credit_checks_reserve_only_reachable_accesses_and_keep_the_most_expensive_choice() {
    for instruction in [Effect::LimitRunAccess(1), Effect::ReduceBreach(1)] {
        let mut g = table();
        let source = install(&mut g, "hudson_1_0");
        install(&mut g, "pad_campaign");
        run_hq(&mut g);
        g.runner.credits = 6;
        assert!(needs_access_credits(&g));
        effect(&mut g, source, instruction).unwrap();
        assert!(!needs_access_credits(&g));
        g.runner.credits = 5;
        assert!(needs_access_credits(&g));
        effect(&mut g, source, Effect::LimitRunAccess(0)).unwrap();
        assert!(!needs_access_credits(&g));
    }
}
