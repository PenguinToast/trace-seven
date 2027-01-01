use super::*;
use crate::view::view;

mod allowance;

/// A child can finish on a different replica. All information about the
/// amount and site must survive without the original installed source.
#[test]
fn paid_orders_reopen_without_the_source_or_a_second_payment() {
    use crate::corp_extra::orders::Choice::Amount;
    use trace7_cards::{CorpEffect::Orders, Orders::*};
    let mut g = table();
    g.active = Corp;
    g.corp.clicks = 3;
    let ice = install(&mut g, "ice_wall");
    let other = install(&mut g, "enigma");
    let source = install(&mut g, "corporate_troubleshooter");
    let credits = g.corp.credits;
    g.after_action().unwrap();
    g.effects(Corp, source, &[Effect::Corp(Orders(SpendToBoost))])
        .unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let pay = Action::CorpChoice(Amount(2));
    assert_eq!(g.selected_price(&pay), (Some(2), None));
    g.apply(pay).unwrap();
    assert_eq!(g.corp.credits, credits - 2);
    assert!(g.corp.discard.iter().any(|p| p.uid == source));
    assert_eq!(strength(&g, ice), Some(1));
    assert_eq!(g.actions(), [Action::Select(ice), Action::Select(other)]);
    let mut g = restore(&g);
    g.apply(Action::Select(ice)).unwrap();
    assert_eq!(strength(&g, ice), Some(3));
    assert_eq!(g.corp.credits, credits - 2);
    assert_eq!(g.phase, Phase::Response);
}

fn run_hq(g: &mut Game) {
    g.apply(Action::Run("hq".into())).unwrap();
}

fn trash_borrowed_upgrade(g: &mut Game, uid: Uid) {
    let parent = RunOwner::current(g);
    access_root(g, uid).unwrap();
    g.settle().unwrap();
    let price = g.piece(uid).unwrap().id.card().trash.unwrap();
    let before = g.runner.credits;
    let mut reopened = restore(g);
    if g.activity.is_some() {
        reopened.begin_recording();
    }
    reopened.apply(Encounter(Choice::Trash(price))).unwrap();
    assert_eq!(RunOwner::current(&reopened), parent);
    assert_eq!(reopened.runner.credits, before - price);
    *g = reopened;
}

#[test]
fn flagship_limits_actual_accesses_on_the_attack_including_borrowed_windows() {
    for trash in [false, true] {
        let mut g = table();
        g.corp.identity.id = id("gagarin_deep_space_expanding_the_horizon").unwrap();
        let flagship = install(&mut g, "flagship");
        let remote = roots::remote(&mut g, "remote1", &[("project_atlas", false)])[0];
        install(&mut g, "r_d_interface");
        run_hq(&mut g);
        let parent = RunOwner::current(&g);
        access_root(&mut g, remote).unwrap();
        g.settle().unwrap();
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(active(&g).unwrap().run_effects().actual_accesses, 0);
        assert!(!g.piece(remote).unwrap().runner_seen);
        if trash {
            trash_borrowed_upgrade(&mut g, flagship);
        }
        let mut g = restore(&g);
        additional_breach(&mut g, "rd").unwrap();
        g.settle().unwrap();
        pass(&mut g, Window::Access);
        let accessed = g.accessed_card().unwrap();
        assert_eq!(accessed, g.corp.deck[0].uid);
        assert_eq!(g.access_position(accessed), ("rd", 1, None));
        let mut g = restore(&g);
        g.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(RunOwner::current(&g), parent);
        // Neither another direct access nor the normal breach can grant
        // a second non-exempt card. The upgrade remains a legal target.
        access_random_hq(&mut g).unwrap();
        assert_eq!(RunOwner::current(&g), parent);
        assert_eq!(
            g.active_run().unwrap().run_effects().actual_accesses,
            if trash { 2 } else { 1 }
        );
        if !trash {
            pass(&mut g, Window::Access);
            assert_eq!(g.accessed_card(), Some(flagship));
            g.apply(Encounter(Choice::Leave)).unwrap();
        } else {
            for _ in 0..16 {
                if g.run.is_none() {
                    break;
                }
                g.apply(Continue).unwrap();
            }
        }
        assert!(g.run.is_none());
    }
}

#[test]
fn flagship_allows_both_extra_accesses_to_a_server_that_was_not_attacked() {
    for borrowed in [false, true] {
        let mut g = table();
        install(&mut g, "flagship");
        install(&mut g, "hq_interface");
        g.apply(Action::Run("rd".into())).unwrap();
        let parent = RunOwner::current(&g);
        if borrowed {
            additional_breach(&mut g, "hq").unwrap();
        } else {
            breach_server(&mut g, trace7_cards::Central::Hq, true).unwrap();
        }
        g.settle().unwrap();
        let mut seen = Vec::new();
        for index in 1..=2 {
            pass(&mut g, Window::Access);
            let uid = g.accessed_card().unwrap();
            assert!(!seen.contains(&uid));
            seen.push(uid);
            assert_eq!(g.access_position(uid), ("hq", index, Some(2)));
            g = restore(&g);
            g.apply(Encounter(Choice::Leave)).unwrap();
        }
        assert_eq!(RunOwner::current(&g), parent);
        assert_eq!(
            active(&g).unwrap().run_effects().actual_accesses,
            if borrowed { 2 } else { 0 }
        );
    }
}

#[test]
fn run_wide_and_local_asset_fees_follow_their_respective_scopes() {
    for blanked in [false, true] {
        let mut g = table();
        let local = roots::remote(
            &mut g,
            "remote1",
            &[("mahkota_langit_grid", true), ("pad_campaign", true)],
        );
        let other = roots::remote(&mut g, "remote2", &[("pad_campaign", true)])[0];
        let curator = install(&mut g, "reboot_curator");
        g.apply(Action::Run("remote1".into())).unwrap();
        current(&mut g).unwrap().spec.suppress_root = blanked;
        trash_borrowed_upgrade(&mut g, local[0]);
        access_root(&mut g, local[1]).unwrap();
        g.settle().unwrap();
        // Isolate Curator's encounter text resolving in a borrowed window.
        effect(&mut g, curator, Effect::RunAssetTrashTax(2)).unwrap();
        let base = id("pad_campaign").unwrap().card().trash.unwrap();
        let price = base + if blanked { 2 } else { 4 };
        let mut g = restore(&g);
        assert!(g.actions().contains(&Encounter(Choice::Trash(price))));
        assert_eq!(g.trash_cost(g.piece(other).unwrap()), Some(base + 2));
        g.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(g.trash_cost(g.piece(local[1]).unwrap()), Some(price));
        let mut outside = restore(&g);
        interrupt(&mut outside, "hq", true, Relation::Standalone).unwrap();
        assert_eq!(
            outside.trash_cost(outside.piece(local[1]).unwrap()),
            Some(base)
        );
        finish(&mut outside).unwrap();
        assert_eq!(
            outside.trash_cost(outside.piece(local[1]).unwrap()),
            Some(price)
        );
    }
}

#[test]
fn borrowed_access_keeps_the_original_servers_price_and_public_source_for_one_attack() {
    for record in [false, true] {
        let mut g = table();
        if record {
            g.begin_recording();
        }
        let grid = install(&mut g, "red_herrings");
        for p in g.corp.hand.iter_mut().chain(&mut g.corp.deck) {
            p.id = id("project_atlas").unwrap();
        }
        run_hq(&mut g);
        let parent = RunOwner::current(&g);
        trash_borrowed_upgrade(&mut g, grid);
        assert_eq!(g.steal_quote(&g.corp.deck[0]).due.taxes.credits, 0);
        assert_eq!(g.steal_quote(&g.corp.hand[0]).due.taxes.credits, 5);

        // An unrelated breach can suspend the same server. Neither its
        // legal steal nor either player's projection inherits the old fee.
        let mut outside = restore(&g);
        breach_server(&mut outside, trace7_cards::Central::Hq, true).unwrap();
        outside.settle().unwrap();
        pass(&mut outside, Window::Access);
        assert_eq!(outside.actions(), [Encounter(Choice::Steal)]);
        assert_eq!(
            outside.steal_quote(&outside.corp.hand[0]).due.taxes.credits,
            0
        );
        for seat in [Runner, Corp] {
            assert!(
                view(&outside, seat, &outside.actions())["servers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|s| s["persistentUpgrades"].is_null())
            );
        }
        let credits = outside.runner.credits;
        outside.apply(Encounter(Choice::Steal)).unwrap();
        assert_eq!(outside.runner.credits, credits);
        assert_eq!(RunOwner::current(&outside), parent);
        assert!(!active(&outside).unwrap().run_effects().stolen);

        access_random_hq(&mut g).unwrap();
        g.settle().unwrap();
        let mut g = restore(&g);
        for seat in [Runner, Corp] {
            let board = view(&g, seat, &g.actions());
            for site in board["servers"].as_array().unwrap() {
                if site["id"] == "hq" {
                    assert_eq!(
                        site["persistentUpgrades"],
                        serde_json::json!(["red_herrings"])
                    );
                } else {
                    assert!(site["persistentUpgrades"].is_null());
                }
            }
        }
        let observed = g.observe(Runner, &g.actions()).unwrap();
        let hq = observed.servers.iter().find(|s| s.id == "hq").unwrap();
        assert_eq!(hq.lingering, [id("red_herrings").unwrap()]);
        g.runner.credits = 4;
        assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
        g.runner.credits = 5;
        assert!(g.actions().contains(&Encounter(Choice::Steal)));
        let mut declined = restore(&g);
        declined.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(RunOwner::current(&declined), parent);
        assert_eq!(declined.runner.credits, 5);
        assert!(declined.runner.scored.is_empty());
        g.apply(Encounter(Choice::Steal)).unwrap();
        assert_eq!(RunOwner::current(&g), parent);
        assert_eq!(g.runner.credits, 0);
        assert_eq!(g.runner.scored.len(), 1);
        assert!(active(&g).unwrap().run_effects().stolen);
        pass(&mut g, Window::Access);
        assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
        g.apply(Encounter(Choice::Leave)).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.steal_quote(&g.corp.hand[0]).due.taxes.credits, 0);
    }
}

#[test]
fn a_parked_persistent_observer_follows_its_own_queue_boundary() {
    use crate::triggers::CorpInstruction;
    let mut g = table();
    let roots = roots::remote(
        &mut g,
        "remote1",
        &[("tucana", true), ("project_atlas", false)],
    );
    let source = roots[0];
    g.corp.hand[0].id = id("ice_wall").unwrap();
    g.apply(Action::Run("remote1".into())).unwrap();
    let parent = RunOwner::current(&g);
    trash_borrowed_upgrade(&mut g, source);
    // Isolate the loss edge during a separate window. The same physical
    // upgrade leaves Archives while the original reaction is pending.
    let event = Event::StolenFromServer;
    let mut current = restore(&g);
    let saved = active(&current).unwrap().persistent_upgrades()[0].1;
    current.queue_instructions(
        event,
        Some(roots[1]),
        vec![CorpInstruction::observing(saved, event)],
    );
    g.queue_instructions(
        event,
        Some(roots[1]),
        vec![CorpInstruction::new(source, event)],
    );
    let signed = |game: &Game| {
        let actions = game.actions();
        serde_json::to_vec(&(
            game.decision_scope(),
            actions
                .iter()
                .map(|a| game.offer_terms(a))
                .collect::<Vec<_>>(),
            actions
                .iter()
                .map(|a| game.execution_terms(a))
                .collect::<Vec<_>>(),
        ))
        .unwrap()
    };
    let mut old = restore(&g);
    old.settle().unwrap();
    current.settle().unwrap();
    assert!(current.actions().contains(&Action::Answer(false)));
    assert_eq!(signed(&old), signed(&current));
    assert_eq!(signed(&old), signed(&restore(&current)));
    interrupt(&mut g, "hq", true, Relation::Standalone).unwrap();
    let mut g = restore(&g);
    let upgrade = g.take(source).unwrap();
    g.corp.hand.push(upgrade);
    finish(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(RunOwner::current(&g), parent);
    assert_eq!(g.side, Corp);
    assert_eq!(g.prompt.as_ref().unwrap().source, source);
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.prompt.is_none());
    assert_eq!(RunOwner::current(&g), parent);
    assert_eq!(g.corp.hand.iter().filter(|p| p.uid == source).count(), 1);
}

#[test]
fn a_persistent_matrix_can_be_funded_by_another_reaction_to_the_same_trash() {
    let mut g = table();
    g.pool_version = 5;
    let matrix = install(&mut g, "overseer_matrix");
    run_hq(&mut g);
    g.corp.credits = 0;
    trash_borrowed_upgrade(&mut g, matrix);
    let income = install(&mut g, "yakov_erikovich_avdakov");
    let trash = install(&mut g, "red_herrings");
    g.piece_mut(trash).unwrap().rezzed = false;
    g.trash_by(Runner, trash).unwrap();
    g.settle().unwrap();
    let offered = g.trigger_order();
    assert_eq!(offered.len(), 2);
    assert!(offered.contains(&matrix) && offered.contains(&income));
    let mut g = restore(&g);
    g.apply(Action::Select(income)).unwrap();
    assert_eq!((g.runner.tags, g.corp.credits), (0, 2));
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!((decline.runner.tags, decline.corp.credits), (0, 2));
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!((g.runner.tags, g.corp.credits), (1, 1));
}

#[test]
fn blanking_a_new_installation_retires_only_its_own_pending_tucana() {
    use crate::triggers::CorpInstruction;
    let mut g = table();
    let root = roots::remote(
        &mut g,
        "remote1",
        &[("tucana", true), ("project_atlas", false)],
    );
    let uid = root[0];
    let original = crate::Source::from(g.piece(uid).unwrap());
    let event = Event::StolenFromServer;
    g.apply(Action::Run("remote1".into())).unwrap();
    trash_borrowed_upgrade(&mut g, uid);
    let mut card = g.take(uid).unwrap();
    g.rotate(&mut card);
    card.rezzed = true;
    let new = crate::Source::from(&card);
    assert_ne!(original.handle, new.handle);
    g.server_mut("remote1").unwrap().root.push(card);
    // Isolate two occurrences with one physical UID. The old ability is
    // continuous. The reinstalled card loses its opportunity when blanked.
    g.queue_instructions(
        event,
        Some(root[1]),
        vec![
            CorpInstruction::observing(original, event),
            CorpInstruction::observing(new, event),
        ],
    );
    g.runner_state.muted.push((uid, g.serial));
    g.retire_blanked_observers();
    let mut g = restore(&g);
    g.begin_recording();
    g.settle().unwrap();
    assert_eq!(g.prompt.as_ref().unwrap().source, uid);
    assert!(g.actions().contains(&Action::Answer(false)));
    let mut g = restore(&g);
    g.runner_state.muted.clear();
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.prompt.is_none());
    assert_eq!(g.side, Runner);
}

#[test]
fn trash_reactions_precede_the_reapproach_and_runner_exit_offer() {
    let mut g = table();
    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let ice = install(&mut g, "ice_wall");
    let grid = install(&mut g, "code_replicator");
    g.begin_recording();
    run_hq(&mut g);
    g.run.as_mut().unwrap().ice = Some(ice);
    g.trigger_on(grid, Event::PassedHere, Some(ice)).unwrap();
    g.settle().unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == grid));
    assert_eq!(g.side, Corp);
    assert_eq!(g.prompt.as_ref().unwrap().source, g.corp.identity.uid);
    assert!(active(&g).unwrap().redirecting.is_none());

    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.side, Runner);
    assert_eq!(g.prompt.as_ref().unwrap().source, grid);
    assert!(active(&g).unwrap().redirecting.is_some());
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.active_run().is_none());
}

#[test]
fn trash_reactions_precede_announcement_and_allow_a_new_installation() {
    use crate::corp_extra::orders::Choice::Amount;
    let mut g = table();
    g.active = Corp;
    g.corp.clicks = 3;
    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let ice = install(&mut g, "ice_wall");
    let source = install(&mut g, "corporate_troubleshooter");
    let credits = g.corp.credits;
    g.after_action().unwrap();
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    assert!(!g.actions().contains(&Action::Select(ice)));
    g.apply(Action::CorpChoice(Amount(2))).unwrap();
    assert_eq!(g.corp.credits, credits - 2);
    assert!(g.corp.discard.iter().any(|p| p.uid == source));
    assert_eq!(g.prompt.as_ref().unwrap().source, g.corp.identity.uid);
    assert_eq!(strength(&g, ice), Some(1));

    for replaced in [false, true] {
        let mut g = restore(&g);
        if replaced {
            let mut copy = g.server_mut("hq").unwrap().ice.pop().unwrap();
            g.rotate(&mut copy);
            g.server_mut("hq").unwrap().ice.push(copy);
        }
        g.apply(Action::Answer(false)).unwrap();
        if g.actions().contains(&Action::Select(ice)) {
            let mut child = restore(&g);
            child.apply(Action::Select(ice)).unwrap();
            g = child;
        }
        assert_eq!(strength(&g, ice), Some(3));
        assert_eq!(g.corp.credits, credits - 2);
    }
}

#[test]
fn the_trace_winner_controls_access_to_hq_and_every_other_root_card() {
    let mut g = table();
    let ash = install(&mut g, "ash_2x3zb9cy");
    install(&mut g, "red_herrings");
    run_hq(&mut g);
    for _ in 0..10 {
        if g.actions().contains(&Action::Bid(0)) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.side, Corp);
    g.apply(Action::Bid(0)).unwrap();
    let mut tie = restore(&g);
    tie.apply(Action::Bid(4)).unwrap();
    assert!(tie.actions().contains(&Encounter(Choice::Central)));

    g.apply(Action::Bid(0)).unwrap();
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().breach.access, Some(ash));
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
}

#[test]
fn trashing_upgrades_does_not_remove_combined_costs_or_charge_for_the_next_run() {
    let mut g = table();
    for p in &mut g.corp.hand {
        p.id = id("offworld_office").unwrap();
    }
    let taxes = ["red_herrings", "strongbox", "ben_musashi"];
    let upgrades = taxes.map(|name| install(&mut g, name));
    g.runner.credits = 40;
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    for uid in upgrades {
        g.apply(Encounter(Choice::Root(uid))).unwrap();
        let trash = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Trash(_))))
            .unwrap();
        g.apply(trash).unwrap();
    }

    let mut g = restore(&g);
    let server = view(&g, Runner, &g.actions());
    let hq = server["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hq")
        .unwrap();
    assert_eq!(hq["persistentUpgrades"], serde_json::json!(taxes));
    let mut poor = restore(&g);
    poor.runner.credits = 4;
    assert_eq!(poor.actions(), [Encounter(Choice::Leave)]);
    let before = (g.runner.credits, g.runner.hand.len(), g.runner.clicks);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.credits, before.0 - 5);
    assert_eq!(g.runner.hand.len(), before.1 - 2);
    assert_eq!(g.runner.clicks, before.2 - 1);
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
    run_hq(&mut g);
    pass(&mut g, Window::Access);
    assert_eq!(g.actions(), [Encounter(Choice::Steal)]);
}

#[test]
fn an_access_purge_is_optional_and_leaves_the_runner_trash_decision_intact() {
    let mut g = table();
    let virus = install(&mut g, "fermenter");
    g.piece_mut(virus).unwrap().virus = 3;
    g.corp.deck[0].id = id("cyberdex_virus_suite").unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.side, Corp);
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.piece(virus).unwrap().virus, 3);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(virus).unwrap().virus, 0);
    assert!(
        g.actions()
            .iter()
            .any(|a| matches!(a, Encounter(Choice::Trash(_))))
    );
}

#[test]
fn only_installed_copies_in_the_same_server_receive_price_and_score_modifiers() {
    let mut g = table();
    let [discount, agenda] = roots::remote(
        &mut g,
        "remote1",
        &[("sansan_city_grid", true), ("offworld_office", false)],
    )[..] else {
        unreachable!()
    };
    let price = install(&mut g, "oaktown_grid");
    let target = install(&mut g, "cyberdex_virus_suite");
    let mut other = g.corp.hand[0].clone();
    other.id = g.piece(agenda).unwrap().id;
    assert_eq!(
        g.requirement(g.piece(agenda).unwrap()),
        g.requirement(&other) - 1
    );
    g.trash(discount).unwrap();
    assert_eq!(
        g.requirement(g.piece(agenda).unwrap()),
        g.requirement(&other)
    );
    other.id = g.piece(target).unwrap().id;
    assert_eq!(
        g.trash_cost(g.piece(target).unwrap()).unwrap(),
        g.trash_cost(&other).unwrap() + 3
    );
    g.trash(price).unwrap();
    assert_eq!(g.trash_cost(g.piece(target).unwrap()), g.trash_cost(&other));
}

#[test]
fn an_ice_ability_used_before_approach_returns_to_the_correct_paid_window() {
    let mut g = table();
    let uid = install(&mut g, "m_i_c");
    let activate = Action::Ability { uid, index: 0 };
    let mut other = restore(&g);
    other.apply(Action::Run("rd".into())).unwrap();
    other.apply(Continue).unwrap();
    assert!(!other.actions().contains(&activate));

    run_hq(&mut g);
    g.apply(Continue).unwrap();
    assert_eq!(g.side, Corp);
    let before = g.runner.clicks;
    let origin = active(&g).unwrap().phase;
    g.apply(activate.clone()).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Runner);
    assert_eq!(active(&g).unwrap().displayed_phase(), origin);
    assert!(!g.server("hq").unwrap().ice.iter().any(|p| p.uid == uid));
    g.apply(Encounter(Choice::Spend(1))).unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.runner.clicks, before - 1);
    assert!(!g.actions().contains(&activate));
    pass(&mut g, Window::ApproachServer);
}

#[test]
fn the_advanced_ice_toll_counts_distinct_cards_protecting_only_the_attacked_server() {
    let mut g = table();
    let grid = install(&mut g, "cayambe_grid");
    let a = install(&mut g, "palisade");
    let b = install(&mut g, "palisade");
    let other = roots::remote(&mut g, "remote1", &[("palisade", false)])[0];
    for (uid, n) in [(a, 3), (b, 0), (other, 1)] {
        let p = g.piece_mut(uid).unwrap();
        p.rezzed = false;
        p.advancement = n;
    }
    g.trigger(grid, crate::Event::TurnStarted).unwrap();
    g.settle().unwrap();
    assert!(!g.actions().contains(&Action::Select(other)));
    g.apply(Action::Select(b)).unwrap();
    assert_eq!(g.piece(b).unwrap().advancement, 1);
    run_hq(&mut g);
    pass(&mut g, Window::ApproachCost);
    let mut g = restore(&g);
    let price = g.runner.credits;
    g.apply(Encounter(Choice::Pay(4))).unwrap();
    assert_eq!(g.runner.credits, price - 4);
}

#[test]
fn operation_costs_consume_tags_and_count_only_occupied_defended_remotes() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 10;
    let mut tagged = g.clone();
    tagged.corp.hand[0].id = id("backroom_machinations").unwrap();
    let uid = tagged.corp.hand[0].uid;
    let play = Action::Play { uid, cost: 2 };
    assert!(!tagged.actions().contains(&play));
    tagged.runner.tags = 1;
    tagged.apply(play).unwrap();
    assert_eq!(tagged.runner.tags, 0);
    assert_eq!(tagged.corp.points, 1);
    assert_eq!(tagged.corp.scored[0].uid, uid);

    g.corp.hand[0].id = id("flood_the_market").unwrap();
    let target = roots::remote(
        &mut g,
        "remote1",
        &[("offworld_office", false), ("palisade", false)],
    )[0];
    roots::remote(&mut g, "remote2", &[("palisade", true)]);
    roots::remote(&mut g, "remote3", &[("offworld_office", false)]);
    install(&mut g, "palisade");
    g.apply(Action::Play {
        uid: g.corp.hand[0].uid,
        cost: 3,
    })
    .unwrap();
    assert_eq!(g.corp.clicks, 1);
    g.apply(Action::Select(target)).unwrap();
    assert_eq!(g.piece(target).unwrap().advancement, 1);
}

#[test]
fn a_public_agenda_earns_only_the_first_advance_bonus_and_spends_for_another_server() {
    let mut g = table();
    let target = roots::remote(&mut g, "remote1", &[("sacrifice_zone_expansion", false)])[0];
    g.piece_mut(target).unwrap().faceup = true;
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    let initial = g.corp.credits;
    for _ in 0..2 {
        g.apply(Action::Advance(target)).unwrap();
        while g.phase == Phase::Response {
            g.apply(Continue).unwrap();
        }
    }
    assert_eq!(g.corp.credits, initial + 3 - 2);
    g.begin_turn(Runner).unwrap();
    while matches!(g.phase, Phase::Start | Phase::Response) {
        g.apply(Continue).unwrap();
    }
    run_hq(&mut g);
    for _ in 0..12 {
        if g.actions().contains(&Action::Answer(true)) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.side, Corp);
    let mut g = restore(&g);
    let hand = g.runner.hand.len();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), hand - 1);
    assert_eq!(g.piece(target).unwrap().advancement, 1);
}

#[test]
fn run_initiation_charges_precede_bad_publicity_and_repeat_after_paying_for_the_event() {
    use crate::runner::Choice as Pick;
    let mut g = table();
    g.bad_pub = 3;
    let cold = install(&mut g, "cold_site_server");
    g.piece_mut(cold).unwrap().power = 2;
    g.runner.clicks = 2;
    let run = Action::Run("hq".into());
    assert!(!g.actions().contains(&run));
    g.runner.clicks = 3;
    g.runner.credits = 1;
    assert!(!g.actions().contains(&run));
    assert!(g.actions().contains(&Action::Run("rd".into())));
    let event = g.runner.hand[0].uid;
    let mut denied = restore(&g);
    start(&mut denied, "hq", Some(event), trace7_cards::Run::ANY).unwrap();
    assert_eq!(denied.actions(), [Action::Runner(Pick::Pass)]);
    denied.apply(Action::Runner(Pick::Pass)).unwrap();
    assert!(denied.run.is_none());
    assert_eq!(denied.runner.credits, 1);

    g.runner.credits = 2;
    let terms = crate::view::action(&g, &run);
    assert_eq!(terms["clickCost"], 3);
    assert_eq!(terms["creditCost"], 2);
    let mut chosen = restore(&g);
    start(&mut chosen, "hq", Some(event), trace7_cards::Run::ANY).unwrap();
    let mut accepted = restore(&chosen);
    chosen.apply(Action::Runner(Pick::Confirm(false))).unwrap();
    assert!(chosen.run.is_none());
    assert_eq!(chosen.runner.clicks, 3);
    accepted.apply(Action::Runner(Pick::Confirm(true))).unwrap();
    assert_eq!(accepted.runner.credits, 0);
    assert_eq!(accepted.runner.clicks, 1);
    assert_eq!(active(&accepted).unwrap().credits, 3);
    g.apply(run).unwrap();
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.runner.credits, 0);
    assert_eq!(active(&g).unwrap().credits, 3);
}

#[test]
fn successful_centrals_remove_one_counter_from_each_active_toll_in_any_root() {
    let mut g = table();
    let service = roots::remote(&mut g, "remote1", &[("reduced_service", true)])[0];
    let credits = g.corp.credits;
    g.trigger(service, crate::Event::Rezzed).unwrap();
    g.settle().unwrap();
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(2),
    ))
    .unwrap();
    assert_eq!(g.corp.credits, credits - 2);
    let fee = |g: &Game| fees::quote(g, g.server("remote1").unwrap()).credits;
    assert_eq!(fee(&g), 4);
    let mut g = restore(&g);
    run_hq(&mut g);
    pass(&mut g, Window::Access);
    assert_eq!(fee(&g), 2);
}

#[test]
fn moving_a_grid_offers_only_the_first_advancement_and_transfers_the_strength_bonus() {
    use crate::corp_extra::orders::Choice as Move;
    let mut g = table();
    let grid = install(&mut g, "isaac_liberdade");
    let old = install(&mut g, "palisade");
    g.piece_mut(old).unwrap().advancement = 1;
    let [fresh, advanced] =
        roots::remote(&mut g, "remote1", &[("palisade", true), ("palisade", true)])[..]
    else {
        unreachable!()
    };
    g.piece_mut(advanced).unwrap().advancement = 1;
    let old_strength = strength(&g, old).unwrap();
    let new_strength = strength(&g, fresh).unwrap();
    g.trigger(grid, crate::Event::TurnEnded).unwrap();
    g.settle().unwrap();
    g.apply(Action::CorpChoice(Move::MoveTo("remote1".into())))
        .unwrap();
    assert_eq!(strength(&g, old), Some(old_strength - 2));
    assert_eq!(strength(&g, advanced), Some(new_strength + 2));
    assert_eq!(g.actions(), [Action::Select(fresh), Action::Answer(false)]);
    let mut g = restore(&g);
    g.apply(Action::Select(fresh)).unwrap();
    assert_eq!(strength(&g, fresh), Some(new_strength + 2));
}

#[test]
fn access_payments_return_to_the_proper_seat_and_prevention_consumes_all_remaining_clicks() {
    let mut g = table();
    let uid = roots::remote(&mut g, "remote1", &[("mr_hendrik", false)])[0];
    let pool = g.corp.credits;
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.side, Corp);
    assert_eq!(active(&g).unwrap().breach.access, Some(uid));
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.side, Runner);
    assert_eq!(g.corp.credits, pool - 2);
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.runner.core, 1);
    assert!(decline.runner.clicks > 0);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.core, 0);
    assert_eq!(g.runner.clicks, 0);
}

#[test]
fn a_rezzed_purge_upgrade_damages_even_when_the_optional_purge_is_declined() {
    let mut g = table();
    let virus = install(&mut g, "fermenter");
    g.piece_mut(virus).unwrap().virus = 2;
    roots::remote(&mut g, "remote1", &[("mavirus", true)]);
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    let hand = g.runner.hand.len();
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.piece(virus).unwrap().virus, 2);
    assert_eq!(decline.runner.hand.len(), hand - 1);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(virus).unwrap().virus, 0);
    assert_eq!(g.runner.hand.len(), hand - 1);
}

#[test]
fn random_grip_cost_is_paid_once_per_access_before_tools_and_kept_for_the_later_steal() {
    let mut g = table();
    for p in &mut g.corp.hand {
        p.id = id("offworld_office").unwrap();
    }
    let daniela = install(&mut g, "daniela_jorge_inacio");
    let tool = install(&mut g, "carnivore");
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(daniela))).unwrap();
    let ability = Encounter(Choice::TrashWithGrip {
        uid: tool,
        count: 2,
    });
    let mut short = g.clone();
    short.runner.hand.truncate(1);
    assert_eq!(short.actions(), [Encounter(Choice::Leave)]);
    assert!(crate::view::trash_shortfall(&short, id("daniela_jorge_inacio").unwrap()).is_some());
    assert!(view(&short, Corp, &[])["pickHintMessage"].is_null());
    let mut choose = restore(&g);
    let before = choose.runner.deck.len();
    choose.apply(ability).unwrap();
    assert_eq!(choose.runner.hand.len(), 3);
    assert_eq!(choose.runner.deck.len(), before + 2);
    for _ in 0..2 {
        let uid = choose
            .runner
            .hand
            .iter()
            .map(|p| p.uid)
            .find(|uid| choose.actions().contains(&Action::Select(*uid)))
            .unwrap();
        choose.apply(Action::Select(uid)).unwrap();
    }
    assert_eq!(choose.runner.hand.len(), 1);
    assert!(!choose.actions().contains(&Encounter(Choice::Steal)));
    assert!(
        choose
            .steal_shortfall(id("offworld_office").unwrap())
            .is_some()
    );

    let trash = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    assert_eq!(g.runner.hand.len(), 3);
    let mut resumed = restore(&g);
    for game in [&mut g, &mut resumed] {
        game.apply(Encounter(Choice::Steal)).unwrap();
        assert_eq!(game.runner.hand.len(), 1);
        assert_eq!(game.runner.deck.len(), before + 4);
    }
    assert_eq!(
        g.runner.deck.iter().map(|p| p.uid).collect::<Vec<_>>(),
        resumed
            .runner
            .deck
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    );
}

#[test]
fn suppressed_success_still_breaches_and_only_the_limiting_upgrade_is_exempt() {
    let mut g = table();
    let flagship = install(&mut g, "flagship");
    let other = install(&mut g, "hokusai_grid");
    let before = g.runner.hand.len();
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    assert!(g.this_turn.successful.is_empty());
    assert_eq!(g.runner.hand.len(), before);
    assert!(g.actions().contains(&Encounter(Choice::Central)));
    let mut first = restore(&g);
    first.apply(Encounter(Choice::Root(other))).unwrap();
    first.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!(active(&first).unwrap().breach.access, Some(flagship));
    first.apply(Encounter(Choice::Leave)).unwrap();
    assert!(first.run.is_none());

    g.apply(Encounter(Choice::Root(flagship))).unwrap();
    // The prior reader kept only the consumed root slot and active
    // limiter. A new snapshot must never rebind it to a new installation.
    let mut legacy = serde_json::to_value(&g).unwrap();
    legacy["run"]
        .as_object_mut()
        .unwrap()
        .remove("only_accessed_upgrade");
    let mut legacy: Game = serde_json::from_value(legacy).unwrap();
    legacy.bind("production-rules", ["starter"; 2]).unwrap();
    assert_eq!(legacy.actions(), g.actions());
    assert!(legacy.required_access_source().is_none());
    let mut moved = restore(&g);
    let mut card = moved.take(flagship).unwrap();
    moved.rotate(&mut card);
    moved.server_mut("hq").unwrap().root.push(card);
    let moved = restore(&moved);
    assert_eq!(moved.required_access_source().unwrap().uid, flagship);
    let trash = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&Encounter(Choice::Central)));
    g.apply(Encounter(Choice::Root(other))).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
}

#[test]
fn self_trash_opens_ob_before_local_placement_on_the_new_upgrade() {
    for record in [false, true] {
        let mut g = table();
        g.side = Corp;
        g.active = Corp;
        g.phase = Phase::Response;
        g.corp.clicks = 3;
        g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let local = roots::remote(
            &mut g,
            "remote1",
            &[
                ("calibration_testing", true),
                ("corporate_troubleshooter", true),
                ("offworld_office", false),
            ],
        );
        let _ = roots::remote(&mut g, "remote2", &[("offworld_office", false)]);
        let source = local[0];
        g.corp.deck[0].id = id("manegarm_skunkworks").unwrap();
        let new = g.corp.deck[0].uid;
        let credits = g.corp.credits;
        if record {
            g.begin_recording();
        }
        g.apply(Action::Ability {
            uid: source,
            index: 0,
        })
        .unwrap();
        assert!(g.corp.discard.iter().any(|p| p.uid == source));
        assert_eq!(g.prompt.unwrap().source, g.corp.identity.uid);
        assert_eq!(g.piece(local[2]).unwrap().advancement, 0);
        for accept in [true, false] {
            let mut game = restore(&g);
            game.apply(Action::Answer(accept)).unwrap();
            if accept {
                game.apply(Action::Select(new)).unwrap();
                let action = game
                    .actions()
                    .into_iter()
                    .find(|a| {
                        matches!(a, Action::Install { uid, server: Some(s), .. }
                        if *uid == new && s == "remote1")
                    })
                    .unwrap();
                game.apply(action).unwrap();
                if game.phase == Phase::Replace {
                    game.apply(Action::Answer(false)).unwrap();
                }
                assert!(game.piece(new).unwrap().rezzed);
            }
            let mut expected = vec![Action::Select(local[1]), Action::Select(local[2])];
            if accept {
                expected.push(Action::Select(new));
            }
            let target = if accept { new } else { local[2] };
            for mut child in [restore(&game), game] {
                let choices = child.actions();
                assert_eq!(choices.len(), expected.len(), "{choices:?}");
                assert!(expected.iter().all(|a| choices.contains(a)), "{choices:?}");
                child.apply(Action::Select(target)).unwrap();
                let mut done = restore(&child);
                done.settle().unwrap();
                assert_eq!(done.phase, Phase::Response);
                assert_eq!(done.piece(target).unwrap().advancement, 1);
                assert_eq!(done.corp.credits, credits);
                assert_eq!(
                    done.corp.discard.iter().filter(|p| p.uid == source).count(),
                    1
                );
            }
        }
    }
}

#[test]
fn selecting_another_root_for_advancement_pays_the_cost_and_preserves_server_scope() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    let roots = roots::remote(
        &mut g,
        "remote1",
        &[
            ("calibration_testing", true),
            ("vladisibirsk_city_grid", true),
            ("offworld_office", false),
        ],
    );
    let _ = roots::remote(&mut g, "remote2", &[("offworld_office", false)]);
    let agenda = roots[2];
    let grid = roots[1];
    let source = roots[0];
    g.phase = Phase::Response;
    let pay = Action::Ability {
        uid: grid,
        index: 0,
    };
    g.piece_mut(grid).unwrap().advancement = 1;
    assert!(!g.actions().contains(&pay));
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.actions(), [Action::Select(grid), Action::Select(agenda)]);
    assert!(g.corp.discard.iter().any(|p| p.uid == source));
    let mut g = restore(&g);
    g.apply(Action::Select(grid)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == source));
    assert_eq!(g.piece(grid).unwrap().advancement, 2);
    g.apply(pay.clone()).unwrap();
    if g.actions() == [Action::Select(agenda)] {
        g.apply(Action::Select(agenda)).unwrap();
    }
    assert_eq!(g.piece(grid).unwrap().advancement, 0);
    assert_eq!(g.piece(agenda).unwrap().advancement, 2);
    g.piece_mut(grid).unwrap().advancement = 2;
    assert!(!g.actions().contains(&pay));
}

#[test]
fn a_local_placement_pays_its_counters_once_before_the_saved_target_choice() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Response;
    g.corp.clicks = 3;
    g.corp.credits = 5;
    let roots = roots::remote(
        &mut g,
        "remote1",
        &[
            ("vladisibirsk_city_grid", true),
            ("sacrifice_zone_expansion", false),
            ("bio_vault", false),
        ],
    );
    let (grid, agenda, other) = (roots[0], roots[1], roots[2]);
    g.piece_mut(grid).unwrap().advancement = 4;
    let transfer = Action::Ability {
        uid: grid,
        index: 0,
    };
    g.begin_recording();
    g.apply(transfer.clone()).unwrap();
    assert_eq!(g.actions(), [Action::Select(agenda), Action::Select(other)]);
    assert_eq!(g.piece(grid).unwrap().advancement, 2);
    assert_eq!(g.piece(grid).unwrap().used, Some(g.serial));
    assert_eq!(g.piece(agenda).unwrap().advancement, 0);
    assert_eq!(
        g.activity()
            .events
            .iter()
            .filter(
                |e| matches!(e.fact,crate::Occurrence::Counter{card, delta:-2,..} if card.uid==grid)
            )
            .count(),
        1
    );
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Select(agenda)).unwrap();
    assert_eq!(g.piece(agenda).unwrap().advancement, 2);
    assert_eq!(g.piece(grid).unwrap().advancement, 2);
    assert_eq!(g.piece(other).unwrap().advancement, 0);
    assert_eq!(g.corp.credits, 5);
    assert!(!g.actions().contains(&transfer));
    let placements: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            crate::Occurrence::AdvancementMoved { .. } => panic!("the source already paid"),
            crate::Occurrence::Counter {
                kind: crate::CounterKind::Advancement,
                card,
                delta,
                ..
            } => Some((card.uid, delta)),
            _ => None,
        })
        .collect();
    assert_eq!(placements, [(agenda, 2)]);
}

#[test]
fn a_grid_charges_for_initiation_before_click_loss_observers_become_active() {
    let mut g = table();
    install(&mut g, "ruhr_valley");
    install(&mut g, "heinlein_grid");
    g.runner.clicks = 1;
    assert!(!g.actions().contains(&Action::Run("hq".into())));
    g.runner.clicks = 4;
    let credits = g.runner.credits;
    run_hq(&mut g);
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(g.runner.credits, credits);
    let mut g = restore(&g);
    g.spend(Runner, 1).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(active(&g).unwrap().run_effects().click_lost, 1);
}

#[test]
fn mandatory_trash_depends_on_the_installed_copy_and_available_payments() {
    let mut g = table();
    let tour = install(&mut g, "mumbad_virtual_tour");
    g.piece_mut(tour).unwrap().rezzed = false;
    g.runner.credits = 10;
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(tour))).unwrap();
    let mut poor = restore(&g);
    poor.runner.credits = 0;
    assert_eq!(poor.actions(), [Encounter(Choice::Leave)]);
    assert!(matches!(&g.actions()[..], [Encounter(Choice::Trash(_))]));
    let mut g = table();
    g.corp.deck[0].id = id("mumbad_virtual_tour").unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert!(g.actions().contains(&Encounter(Choice::Leave)));
}

#[test]
fn copied_agenda_requirement_remains_after_the_grid_was_trashed() {
    let mut g = table();
    let target = id("offworld_office").unwrap();
    for p in &mut g.corp.hand {
        p.id = target;
    }
    let grid = install(&mut g, "old_hollywood_grid");
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(grid))).unwrap();
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(action).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
    let mut copy = g.corp.deck.pop().unwrap();
    copy.id = target;
    copy.faceup = true;
    g.runner.scored.push(copy);
    assert_eq!(g.actions(), [Encounter(Choice::Steal)]);
}

#[test]
fn psi_on_a_central_agenda_resumes_at_the_original_access() {
    let mut g = table();
    g.corp.deck[0].id = id("the_future_perfect").unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.side, Corp);
    g.apply(Action::Bid(0)).unwrap();
    let mut matched = restore(&g);
    matched.apply(Action::Bid(0)).unwrap();
    assert_eq!(matched.actions(), [Encounter(Choice::Steal)]);
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
}

#[test]
fn preventing_a_steal_after_psi_still_allows_imp_to_trash_the_agenda() {
    let mut g = table();
    let imp = install(&mut g, "imp");
    g.piece_mut(imp).unwrap().virus = 2;
    g.corp.deck[0].id = id("the_future_perfect").unwrap();
    let target = g.corp.deck[0].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(1)).unwrap();
    let mut g = restore(&g);
    let actions = g.actions();
    assert!(actions.contains(&Encounter(Choice::Leave)));
    assert!(!actions.contains(&Encounter(Choice::Steal)));
    g.apply(Encounter(Choice::TrashWithVirus(imp))).unwrap();
    assert_eq!(g.piece(imp).unwrap().virus, 1);
    assert!(g.corp.discard.iter().any(|p| p.uid == target));
    assert_eq!(g.runner.points, 0);
    assert!(g.run.is_none());
}

#[test]
fn only_real_advancement_on_a_root_earns_the_first_payment() {
    let mut g = table();
    let grid = install(&mut g, "neotokyo_grid");
    let ice = install(&mut g, "ice_wall");
    install(&mut g, "satellite_grid");
    let before = g.corp.credits;
    g.place_advancement(ice, 1).unwrap();
    let card = g.piece(ice).unwrap();
    assert_eq!(card.advancement, 1);
    assert_eq!(g.advancement(card), 2);
    assert_eq!(before, g.corp.credits);
    g.place_advancement(grid, 2).unwrap();
    let mut g = restore(&g);
    g.place_advancement(grid, 1).unwrap();
    assert_eq!(before + 1, g.corp.credits);
}

#[test]
fn an_unprotected_server_still_opens_the_pass_all_ice_bid_before_movement() {
    let mut g = table();
    install(&mut g, "caprice_nisei");
    run_hq(&mut g);
    pass(&mut g, Window::Movement);
    assert_eq!(g.side, Corp);
    g.apply(Action::Bid(1)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Bid(1)).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    assert!(g.actions().contains(&Continue));
}

#[test]
fn installed_agenda_is_remembered_before_a_runner_access_reaction_interrupts() {
    let mut g = table();
    let critic = install(&mut g, "film_critic");
    let agenda = roots::remote(&mut g, "remote1", &[("offworld_office", false)])[0];
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.archives_tool_prompt(), Some((critic, agenda)));
    assert!(g.piece(agenda).unwrap().runner_seen);

    let mut resumed = restore(&g);
    assert_eq!(resumed.archives_tool_prompt(), Some((critic, agenda)));
    assert!(resumed.piece(agenda).unwrap().runner_seen);
    resumed.apply(Action::Answer(false)).unwrap();
    assert_eq!(resumed.accessed_card(), Some(agenda));
    assert!(resumed.piece(agenda).unwrap().runner_seen);
}

#[test]
fn a_remote_access_fee_is_paid_before_visibility_and_declining_consumes_the_slot() {
    let mut g = table();
    g.corp.identity.id = id("gagarin_deep_space_expanding_the_horizon").unwrap();
    let card = roots::remote(&mut g, "remote1", &[("offworld_office", false)])[0];
    let credits = g.runner.credits;
    let has_receipt = |g: &Game| {
        g.activity().events.iter().any(|e| {
            matches!(&e.fact, crate::Occurrence::Accessed { card: p, from, public: true, .. }
            if p.uid == card && from == "remote1")
        })
    };
    g.begin_recording();
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(
        &mut g,
        Window::RootFee {
            uid: card,
            price: 1,
        },
    );
    assert!(g.accessed_card().is_none());
    assert!(!g.piece(card).unwrap().runner_seen);
    assert!(!has_receipt(&g));
    let mut decline = restore(&g);
    decline.begin_recording();
    decline.apply(Action::Answer(false)).unwrap();
    assert!(!has_receipt(&decline));
    assert!(decline.run.is_none());
    assert_eq!(decline.runner.credits, credits);
    assert!(!decline.piece(card).unwrap().runner_seen);

    for legacy in [false, true] {
        let mut saved = g.clone();
        if legacy {
            // A restored direct fee can have the commitment in RootFee
            // without the slot reservation of an ordinary breach.
            let breach = &mut saved.run.as_mut().unwrap().breach;
            breach.single_access = true;
            breach.visited.clear();
        }
        let mut paid = restore(&saved);
        paid.begin_recording();
        paid.apply(Action::Answer(true)).unwrap();
        assert!(has_receipt(&paid));
        for state in [&paid, &restore(&paid)] {
            assert_eq!(state.accessed_card(), Some(card));
            assert_eq!(state.access_origin(card), Some(AccessOrigin::Installed));
            assert!(state.piece(card).unwrap().runner_seen);
            assert_eq!(state.runner.credits, credits - 1);
            let breach = &state.run.as_ref().unwrap().breach;
            assert_eq!(breach.index, 1);
            assert_eq!(breach.visited.len(), 1);
        }
    }
}

#[test]
fn outermost_encounter_tags_cannot_be_removed_or_spent() {
    let mut g = table();
    g.corp.identity.id = id("acme_consulting_the_truth_you_need").unwrap();
    install(&mut g, "palisade");
    run_hq(&mut g);
    pass(&mut g, Window::EncounterIce);
    let mut g = restore(&g);
    assert_eq!((g.effective_tags(), g.runner.tags), (1, 0));
    g.remove_tags_by(Runner, 1).unwrap();
    assert_eq!(g.effective_tags(), 1);
    // A newly installed outer card immediately turns off the effect.
    install(&mut g, "palisade");
    assert_eq!(g.effective_tags(), 0);
}

#[test]
fn derezzing_ice_elsewhere_weakens_breakers_only_for_this_run() {
    let mut g = table();
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("stegodon_mk_iv").unwrap();
    let uid = agenda.uid;
    g.corp.scored.push(agenda);
    let breaker = install(&mut g, "corroder");
    let base = strength(&g, breaker).unwrap();
    let ice = install(&mut g, "palisade");
    let credits = g.corp.credits;
    g.apply(Action::Run("rd".into())).unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&Action::Select(ice)));
    g.apply(Action::Select(ice)).unwrap();
    assert_eq!(g.corp.credits, credits + 1);
    assert_eq!(g.piece(uid).unwrap().used, Some(g.serial));
    assert!(!g.piece(ice).unwrap().rezzed);
    assert_eq!(strength(&g, breaker).unwrap(), base - 2);
    finish(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(strength(&g, breaker).unwrap(), base);
}
