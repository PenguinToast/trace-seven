use super::*;
use crate::view::view;
use serde_json::json;

fn multi_access(credits: i16, extra: u16) -> Game {
    let mut g = table();
    g.runner.credits = credits;
    for p in &mut g.corp.deck[..2] {
        p.id = id("bellona").unwrap();
    }
    g.turn_effects.central_extra_access = extra;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    g
}

#[test]
fn a_faceup_agenda_and_its_hosted_condition_resolve_in_the_selected_access_order() {
    let mut g = table();
    let agenda = roots::remote(&mut g, "remote1", &[("reboot_tgtbt", false)])[0];
    g.piece_mut(agenda).unwrap().faceup = true;
    let mut operation = g.corp.deck.pop().unwrap();
    operation.id = id("casting_call").unwrap();
    let condition = operation.uid;
    g.attach_condition(operation, agenda).unwrap();
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.side, Corp);
    assert_eq!(g.trigger_order(), [agenda, condition]);
    assert_eq!(g.runner.tags, 0);
    for order in [[agenda, condition], [condition, agenda]] {
        let mut fork = restore(&g);
        fork.begin_recording();
        fork.apply(Action::Select(order[0])).unwrap();
        let sources = fork
            .activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, crate::Occurrence::Tags { delta: 2, .. }))
            .map(|e| e.origin.cause.source().unwrap().uid)
            .collect::<Vec<_>>();
        assert_eq!(sources, order);
        assert_eq!(fork.runner.tags, 4);
        assert_eq!(fork.accessed_card(), Some(agenda));
        fork.apply(Encounter(Choice::Steal)).unwrap();
        assert_eq!(fork.runner.scored[0].uid, agenda);
        assert!(fork.corp.discard.iter().any(|p| p.uid == condition));
    }
}

#[test]
fn the_accessed_agendas_text_survives_a_franchise_city_scoring_first() {
    let mut g = table();
    let city = install(&mut g, "franchise_city");
    g.corp.deck[0].id = id("tgtbt").unwrap();
    let agenda = g.corp.deck[0].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.trigger_order(), [agenda, city]);
    let mut g = restore(&g);
    g.apply(Action::Select(city)).unwrap();
    assert_eq!(g.corp.scored[0].uid, city);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.accessed_card(), Some(agenda));
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.scored[0].uid, agenda);
}

#[test]
fn a_current_operation_can_earn_zwickys_first_draw_on_the_runner_turn() {
    let mut g = table();
    g.corp.identity.id = id("the_zwicky_group_invisible_hands").unwrap();
    let mut operation = g.corp.deck.pop().unwrap();
    operation.id = id("paywall_implementation").unwrap();
    let current = operation.uid;
    g.corp.resolving.push(operation);
    g.announce_current(Corp, current, false).unwrap();
    let before = g.corp.credits;
    let top = g.corp.deck[0].uid;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..16 {
        if g.prompt.is_some() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.corp.credits, before + 1);
    assert_eq!(g.side, Corp);
    assert_eq!(g.prompt.unwrap().source, g.corp.identity.uid);
    assert_eq!(g.accessed_card(), None);
    for draw in [false, true] {
        let mut fork = restore(&g);
        fork.apply(Action::Answer(draw)).unwrap();
        assert_eq!(fork.corp.hand.iter().any(|p| p.uid == top), draw);
        pass(&mut fork, Window::Access);
        fork.apply(Encounter(Choice::Leave)).unwrap();
        for _ in 0..16 {
            if fork.phase == Phase::Action {
                break;
            }
            fork.apply(Continue).unwrap();
        }
        fork.apply(Action::Run("hq".into())).unwrap();
        pass(&mut fork, Window::Access);
        assert_eq!(fork.corp.credits, before + 2);
        assert_eq!(fork.side, Runner);
        assert_eq!(fork.corp.hand.len(), g.corp.hand.len() + usize::from(draw));
    }
}

#[test]
fn a_stolen_agenda_retains_the_original_access_audience_during_its_reaction() {
    for server in ["hq", "rd"] {
        let mut g = table();
        let target = install(&mut g, "diviner");
        g.piece_mut(target).unwrap().rezzed = false;
        let print = id("send_a_message").unwrap();
        let mut duplicate = g.corp.deck.pop().unwrap();
        duplicate.id = print;
        duplicate.faceup = true;
        g.corp.scored.push(duplicate);
        g.corp.points = 3;
        g.corp.deck[0].id = print;
        for card in &mut g.corp.hand {
            card.id = print;
        }
        g.apply(Action::Run(server.into())).unwrap();
        pass(&mut g, Window::Access);
        let before = g.observe(Runner, &g.actions()).unwrap();
        let focus = before.focus.unwrap();
        assert_ne!(focus.uid, before.corp.scored[0].uid);
        if server == "rd" {
            assert_eq!(focus.uid, "access");
        }
        g.apply(Encounter(Choice::Steal)).unwrap();
        let g = restore(&g);
        assert_eq!(g.side, Corp);
        assert!(g.actions().contains(&Action::Select(target)));
        let access = json!({"id":"send_a_message","from":server,"index":1,"total":1});
        assert_eq!(view(&g, Runner, &[])["accessing"], access);
        let corp = view(&g, Corp, &g.actions());
        let observed = g.observe(Corp, &g.actions()).unwrap();
        let focus = observed.focus.unwrap();
        assert_eq!(focus.uid, observed.runner.scored[0].uid);
        assert_ne!(focus.uid, observed.corp.scored[0].uid);
        if server == "hq" {
            assert_eq!(corp["accessing"], access);
            assert_eq!(observed.accessing.unwrap().id, Some(print));
        } else {
            assert!(corp.get("accessing").is_none());
            assert!(observed.accessing.is_none());
        }
    }
}

#[test]
fn a_stolen_free_rez_only_competes_with_sportsmetal_when_ice_is_unrezzed() {
    for rezzed in [false, true] {
        let mut g = table();
        g.corp.identity.id = id("sportsmetal_go_big_or_go_home").unwrap();
        let sports = g.corp.identity.uid;
        let ice = install(&mut g, "tithe");
        g.piece_mut(ice).unwrap().rezzed = rezzed;
        g.corp.deck[0].id = id("send_a_message").unwrap();
        let agenda = g.corp.deck[0].uid;
        g.apply(Action::Run("rd".into())).unwrap();
        pass(&mut g, Window::Access);
        let mut smart = restore(&g);
        smart.manual_windows[Corp as usize] = false;
        for state in [&mut g, &mut smart] {
            state.apply(Encounter(Choice::Steal)).unwrap();
        }
        assert_eq!(g.trigger_order(), [agenda, sports]);
        if rezzed {
            assert!(smart.trigger_order().is_empty());
            g.apply(Action::Select(sports)).unwrap();
        } else {
            assert_eq!(smart.trigger_order(), g.trigger_order());
            for state in [&mut g, &mut smart] {
                state.apply(Action::Select(agenda)).unwrap();
                state.apply(Action::Select(ice)).unwrap();
                assert!(state.piece(ice).unwrap().rezzed);
            }
        }
        assert_eq!(smart.legal_actions(), g.legal_actions());
        for state in [&mut g, &mut smart] {
            let before = state.corp.hand.len();
            state.apply(Action::Answer(false)).unwrap();
            assert_eq!(state.corp.hand.len(), before + 2);
            assert_eq!(state.runner.scored[0].uid, agenda);
        }
    }
}

#[test]
fn removing_an_accessed_source_keeps_the_access_open_through_damage_reactions() {
    let mut g = table();
    let source = super::roots::remote(&mut g, "remote1", &[("nightmare_archive", false)])[0];
    let fund = id("strike_fund").unwrap();
    for card in &mut g.runner.hand {
        card.id = fund;
    }
    g.begin_recording();
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.accessed_card(), Some(source));
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.corp.removed.iter().any(|p| p.uid == source));
    assert_eq!(g.runner.core, 1);
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::AccessEnded))
    );
    for accept in [false, true] {
        let mut branch = restore(&g);
        let menu = branch.actions();
        let v = branch.observe(Runner, &menu).unwrap();
        assert_eq!(v.focus.unwrap().id, Some(fund));
        assert_eq!(
            v.accessing.unwrap().id,
            Some(id("nightmare_archive").unwrap())
        );
        assert_eq!(v.access_server.as_deref(), Some("remote1"));
        assert_eq!((v.access_index, v.access_total), (1, Some(1)));
        assert_eq!(viewed_access(&branch, Corp).unwrap().uid, source);
        let before = branch.runner.credits;
        branch.begin_recording();
        branch
            .apply(Action::Runner(crate::runner::Choice::Confirm(accept)))
            .unwrap();
        assert_eq!(branch.runner.credits, before + if accept { 2 } else { 0 });
        assert!(viewed_access(&branch, Runner).is_none());
        assert_eq!(
            branch
                .activity()
                .events
                .iter()
                .filter(|e| matches!(e.fact, crate::Occurrence::AccessEnded))
                .count(),
            1
        );
    }
}

#[test]
fn a_steal_is_still_in_scope_for_both_ice_selections_on_restore() {
    for (server, direct) in [("hq", false), ("rd", false), ("hq", true)] {
        let mut g = table();
        g.runner.identity.id = id("tao_salonga_telepresence_magician").unwrap();
        let ice = ["palisade", "tithe"].map(|name| install(&mut g, name));
        // Protect the third central so neither run encounters a defender.
        let defenders = std::mem::take(&mut g.server_mut("hq").unwrap().ice);
        g.server_mut("archives").unwrap().ice = defenders;
        let print = id("offworld_office").unwrap();
        g.corp.deck[0].id = print;
        for card in &mut g.corp.hand {
            card.id = print;
        }
        if direct {
            access_random_hq(&mut g).unwrap();
            g.settle().unwrap();
        } else {
            g.apply(Action::Run(server.into())).unwrap();
            pass(&mut g, Window::Access);
        }
        g.apply(Encounter(Choice::Steal)).unwrap();
        for target in ice {
            g = restore(&g);
            let v = g.observe(Runner, &g.actions()).unwrap();
            assert_eq!(v.accessing.unwrap().id, Some(print));
            assert_eq!(v.access_server.as_deref(), Some(server));
            assert_eq!(
                (v.access_index, v.access_total),
                (1, (!direct).then_some(1))
            );
            assert_eq!(viewed_access(&g, Corp).is_some(), server == "hq");
            g.apply(Action::Runner(crate::runner::Choice::Pick(target)))
                .unwrap();
        }
        assert!(viewed_access(&g, Runner).is_none());
        assert!(viewed_access(&g, Corp).is_none());
        assert_eq!(g.runner.scored.len(), 1);
    }
}

#[test]
fn solving_a_trash_objective_clears_both_the_access_and_its_unearned_reactions() {
    for (card, price) in [("overseer_matrix", 2), ("marilyn_campaign", 3)] {
        let mut g = serde_json::from_value::<crate::puzzle::Position>(json!({
        "id":"access","side":"runner","clicks":2,
        "target":{"kind":"trash","card":card},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5},
        "runner":{"identity":"rene_loup_arcemont_party_animal","credits":5,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":card,"rezzed":true}]}]
    }))
    .unwrap()
    .open()
    .unwrap();
        for _ in 0..2 {
            g.apply(Continue).unwrap();
        }
        assert_eq!(g.phase, Phase::Action);
        g.apply(Action::Run("remote1".into())).unwrap();
        pass(&mut g, Window::Access);
        g.apply(Encounter(Choice::Trash(price))).unwrap();
        if card == "marilyn_campaign" {
            assert_eq!(g.winner, None);
            g.apply(Action::Answer(true)).unwrap();
            assert!(!g.this_turn.added_archives);
        }
        assert_eq!(g.winner, Some(Runner));
        assert_eq!(g.reason.as_deref(), Some("puzzleSolved"));
        assert_eq!((g.runner.credits, g.runner.deck.len()), (5 - price, 1));
        assert!(g.queue.is_empty());
        assert!(viewed_access(&g, Runner).is_none());
    }
}

#[test]
fn a_campaign_redirects_the_trash_without_undoing_the_access_or_its_rewards() {
    use crate::{Occurrence, runner::Choice::Order};
    for manual in [true, false] {
        let mut g = table();
        g.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
        let audrey = install(&mut g, "audrey_v2");
        let cards = roots::remote(
            &mut g,
            "remote1",
            &[("marilyn_campaign", true), ("manegarm_skunkworks", false)],
        );
        let target = cards[0];
        let grip = g.runner.hand.len();
        let credits = g.runner.credits;
        g.apply(Action::Run("remote1".into())).unwrap();
        pass(&mut g, Window::SelectAccess);
        g.apply(Encounter(Choice::Root(target))).unwrap();
        g.manual_windows = [manual; 2];
        g.begin_recording();
        g.apply(Encounter(Choice::Trash(3))).unwrap();
        assert_eq!(g.side, Corp);
        assert!(g.has_trash_destination());
        assert!(active(&g).unwrap().breach.prior_access.is_none());
        assert!(g.installed().any(|p| p.uid == target && p.rezzed));
        assert!(!g.this_turn.added_archives);
        assert_eq!((g.runner.credits, g.runner.hand.len()), (credits - 3, grip));
        assert_eq!(g.piece(audrey).unwrap().virus, 0);
        assert!(g.runner_state.access_trash.is_none());
        assert!(
            !g.activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, Occurrence::Trash { .. }))
        );
        for shuffle in [false, true] {
            let mut fork = if manual { restore(&g) } else { g.clone() };
            if manual {
                fork.begin_recording();
            }
            fork.apply(Action::Answer(shuffle)).unwrap();
            assert!(!fork.has_trash_destination());
            assert_eq!(fork.corp.deck.iter().any(|p| p.uid == target), shuffle);
            assert_eq!(fork.corp.discard.iter().any(|p| p.uid == target), !shuffle);
            assert_eq!(fork.this_turn.added_archives, !shuffle);
            assert_eq!(fork.runner_state.access_trash, Some(fork.serial));
            if manual {
                assert_eq!(
                    fork.activity()
                        .events
                        .iter()
                        .filter(|e| matches!(e.fact,
                    Occurrence::Trash { card, by: Some(Runner), .. } if card.uid == target))
                        .count(),
                    1
                );
                fork = restore(&fork);
                fork.apply(Action::Runner(Order(audrey))).unwrap();
            }
            assert_eq!(fork.piece(audrey).unwrap().virus, 1);
            assert_eq!(
                (fork.runner.credits, fork.runner.hand.len()),
                (credits - 2, grip + 1)
            );
            assert!(view(&fork, Corp, &[]).get("priorAccess").is_none());
            let prior = active(&fork).unwrap().breach.prior_access.as_ref().unwrap();
            assert_eq!((prior.id, prior.paid), (id("marilyn_campaign").unwrap(), 3));
            assert!(matches!(prior.result, AccessResult::Trashed(None)));
            // Only the repeatable observer earns the second access.
            if fork.actions().contains(&Encounter(Choice::Root(cards[1]))) {
                fork.apply(Encounter(Choice::Root(cards[1]))).unwrap();
            }
            let cost = fork.piece(cards[1]).unwrap().id.card().trash.unwrap();
            fork.apply(Encounter(Choice::Trash(cost))).unwrap();
            assert_eq!(fork.piece(audrey).unwrap().virus, 2);
            assert_eq!(
                (fork.runner.credits, fork.runner.hand.len()),
                (credits - 2 - cost, grip + 1)
            );
        }
    }
}

#[test]
fn a_redirected_free_trash_still_offers_the_printed_cost_on_mache() {
    let mut g = table();
    let mache = install(&mut g, "mache");
    let gourmand = install(&mut g, "gourmand");
    let grip = g.runner.hand.len();
    let credits = g.runner.credits;
    roots::remote(&mut g, "remote1", &[("marilyn_campaign", true)]);
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::TrashToDraw {
        uid: gourmand,
        count: 1,
    }))
    .unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.side, Runner);
    assert_eq!(g.prompt.unwrap().source, mache);
    assert_eq!((g.runner.credits, g.runner.hand.len()), (credits, grip + 1));
    for accept in [false, true] {
        let mut fork = restore(&g);
        fork.apply(Action::Answer(accept)).unwrap();
        assert_eq!(fork.piece(mache).unwrap().power, if accept { 3 } else { 0 });
        assert_eq!(fork.runner.hand.len(), grip + 1);
    }
}

#[test]
fn an_executive_moving_to_the_score_area_does_not_erase_its_access_trash() {
    let mut g = table();
    let audrey = install(&mut g, "audrey_v2");
    let director = roots::remote(&mut g, "remote1", &[("director_haas", false)])[0];
    let cost = g.piece(director).unwrap().id.card().trash.unwrap();
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Trash(cost))).unwrap();
    assert!(g.runner.scored.iter().any(|p| p.uid == director));
    assert_eq!(g.runner.points, 2);
    assert_eq!(g.piece(audrey).unwrap().virus, 1);
}

#[test]
fn a_prevented_access_trash_earns_neither_a_tool_reward_nor_a_first_trash() {
    let mut g = table();
    let audrey = install(&mut g, "audrey_v2");
    let tool = install(&mut g, "gourmand");
    let target = roots::remote(&mut g, "remote1", &[("reboot_consolidation", false)])[0];
    g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::Access);
    let grip = g.runner.hand.len();
    g.apply(Encounter(Choice::TrashToDraw {
        uid: tool,
        count: 1,
    }))
    .unwrap();
    // Isolate a change of immunity during the tool's payment checkpoint.
    let mut g = restore(&g);
    g.piece_mut(target).unwrap().rezzed = true;
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.installed().any(|p| p.uid == target));
    assert!(g.runner.discard.iter().any(|p| p.uid == tool));
    assert_eq!(g.runner.hand.len(), grip);
    assert!(g.runner_state.access_trash.is_none());
    assert_eq!(g.piece(audrey).unwrap().virus, 0);
}

#[test]
fn an_older_saved_campaign_answer_already_earned_the_trash() {
    let mut g = table();
    let audrey = install(&mut g, "audrey_v2");
    let target = install(&mut g, "marilyn_campaign");
    let mut p = g.detach(target).unwrap();
    p.rezzed = false;
    p.faceup = true;
    g.discard_card(p);
    g.queue.push(crate::effects::Task::AfterAccessTrash {
        uid: target,
        priced: true,
    });
    g.trigger(target, Event::TrashedRezzed).unwrap();
    g.settle().unwrap();
    for shuffle in [false, true] {
        let mut fork = restore(&g);
        assert!(!fork.has_trash_destination());
        fork.apply(Action::Answer(shuffle)).unwrap();
        assert_eq!(fork.corp.deck.iter().any(|p| p.uid == target), shuffle);
        assert_eq!(fork.piece(audrey).unwrap().virus, 1);
    }
}

#[test]
fn a_trashed_archives_root_is_a_new_access_in_discard_but_only_once() {
    let mut g = table();
    let mut root = g.corp.deck.pop().unwrap();
    root.id = id("manegarm_skunkworks").unwrap();
    let price = root.id.card().trash.unwrap();
    let uid = root.uid;
    g.server_mut("archives").unwrap().root.push(root);
    g.corp.discard = g.corp.deck.drain(..2).collect();
    g.apply(Action::Run("archives".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(uid))).unwrap();
    g.apply(Encounter(Choice::Trash(price))).unwrap();
    let mut g = restore(&g);
    let pick = Encounter(Choice::Archives(uid));
    assert!(g.actions().contains(&pick));
    assert!(!g.actions().contains(&Encounter(Choice::Root(uid))));
    let before = g.run.as_ref().unwrap().breach.index;
    g.apply(pick.clone()).unwrap();
    assert_eq!(g.run.as_ref().unwrap().breach.index, before + 1);
    assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(!g.actions().contains(&pick));
    assert_eq!(g.actions().len(), 2);
}

#[test]
fn the_first_central_access_trash_counts_the_root_but_excludes_a_remote() {
    for server in ["hq", "remote1"] {
        let mut g = table();
        install(&mut g, "reboot_human_rights_riot");
        let mut target = g.corp.deck.pop().unwrap();
        target.id = id("manegarm_skunkworks").unwrap();
        let price = target.id.card().trash.unwrap();
        let uid = target.uid;
        if server == "hq" {
            g.server_mut(server).unwrap().root.push(target);
        } else {
            g.servers.push(crate::Server {
                id: server.into(),
                root: vec![target],
                ice: vec![],
            });
        }
        g.apply(Action::Run(server.into())).unwrap();
        if server == "hq" {
            pass(&mut g, Window::SelectAccess);
            g.apply(Encounter(Choice::Root(uid))).unwrap();
        } else {
            pass(&mut g, Window::Access);
        }
        let before = g.runner.credits;
        g.apply(Encounter(Choice::Trash(price))).unwrap();
        assert!(g.corp.discard.iter().any(|p| p.uid == uid));
        assert_eq!(g.runner.credits, before - price + i16::from(server == "hq"));
        if server == "hq" {
            let mut g = restore(&g);
            let hq = g.corp.hand[0].uid;
            g.apply(Action::Select(hq)).unwrap();
            assert!(g.corp.discard.iter().any(|p| p.uid == hq));
        } else {
            assert_eq!(g.runner_state.this_turn.central_access_trash, None);
        }
    }
}

#[test]
fn resolve_the_trash_window_before_access_rewards_even_across_a_hq_choice() {
    use crate::{
        Occurrence,
        runner::{Choice::Order, Pending},
    };
    let mut g = table();
    g.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
    let loup = g.runner.identity.uid;
    let riot = install(&mut g, "reboot_human_rights_riot");
    let digger = install(&mut g, "gravedigger");
    let audrey = install(&mut g, "audrey_v2");
    let root = install(&mut g, "manegarm_skunkworks");
    g.piece_mut(root).unwrap().rezzed = false;
    let price = g.piece(root).unwrap().id.card().trash.unwrap();
    let grip = g.runner.hand.len();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(root))).unwrap();
    let paid = g.runner.credits - price;
    g.begin_recording();
    g.apply(Encounter(Choice::Trash(price))).unwrap();
    let trash = g
        .activity()
        .events
        .iter()
        .find(|e| {
            matches!(e.fact,
                Occurrence::Trash { card, .. } if card.uid == root
            )
        })
        .unwrap()
        .id;
    let order = |g: &Game, key: crate::OrderWindow, sources: [Uid; 2]| {
        let Some(Pending::Order { remaining }) = &g.runner_pending else {
            panic!("expected {key:?} order, got {:?}", g.actions());
        };
        assert_eq!(remaining.len(), 2);
        assert!(remaining.iter().all(|t| t.order_window() == Some(key)));
        for uid in sources {
            assert!(g.actions().contains(&Action::Runner(Order(uid))));
        }
    };
    let mut g = restore(&g);
    order(&g, crate::OrderWindow::Trash, [riot, digger]);
    g.begin_recording();
    g.apply(Action::Runner(Order(riot))).unwrap();
    assert!(g.activity().events.iter().any(|e| {
        e.parent == Some(trash)
            && e.origin.cause.source().is_some_and(|s| s.uid == riot)
            && matches!(e.fact, Occurrence::Credits(t) if t.delta == 1)
    }));
    assert_eq!((g.runner.credits, g.runner.hand.len()), (paid + 1, grip));
    assert_eq!(g.piece(digger).unwrap().virus, 0);
    let mut g = restore(&g);
    let hq = g.corp.hand[0].uid;
    g.apply(Action::Select(hq)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == hq));
    assert_eq!(g.piece(digger).unwrap().virus, 1);
    assert_eq!(g.piece(audrey).unwrap().virus, 0);
    let mut g = restore(&g);
    order(&g, crate::OrderWindow::AccessTrash, [loup, audrey]);
    g.apply(Action::Runner(Order(audrey))).unwrap();
    assert_eq!(g.piece(audrey).unwrap().virus, 1);
    assert_eq!(
        (g.runner.credits, g.runner.hand.len()),
        (paid + 2, grip + 1)
    );
}

#[test]
fn clean_breach_keeps_only_accessed_hq_copies_visible_until_both_reactions_finish() {
    let mut g = table();
    let first = install(&mut g, "aumakua");
    let second = install(&mut g, "aumakua");
    let grid = install(&mut g, "mwanza_city_grid");
    let print = id("genetics_pavilion").unwrap();
    for card in &mut g.corp.hand {
        card.id = print;
    }
    let before = g.corp.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(grid))).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    for n in 1..=4 {
        let target = g.accessed_card().unwrap();
        let runner = g.observe(Runner, &g.actions()).unwrap();
        assert_eq!(runner.corp.visible_hand.len(), n);
        assert_eq!(runner.focus.as_ref().unwrap().uid, "seen-0");
        assert_eq!(runner.accessing.as_ref().unwrap().uid, "seen-0");
        assert!(
            runner
                .offers
                .iter()
                .all(|o| o.card.as_deref() != Some(g.uid(target).as_str()))
        );
        let mut reordered = restore(&g);
        reordered.corp.hand.reverse();
        let known = active(&g).unwrap().known_hq();
        for card in &mut reordered.corp.hand {
            if !known.contains(&card.uid) {
                card.id = id("hedge_fund").unwrap();
            }
        }
        assert!(runner == reordered.observe(Runner, &reordered.actions()).unwrap());
        if n == 4 {
            // Reorder two distinct titles as well as two copies of the
            // accessed title. The focus is the first of its duplicates.
            reordered.piece_mut(known[0]).unwrap().id = id("pad_campaign").unwrap();
            reordered.piece_mut(known[1]).unwrap().id = id("adonis_campaign").unwrap();
            let mixed = reordered.observe(Runner, &reordered.actions()).unwrap();
            assert_eq!(
                mixed
                    .corp
                    .visible_hand
                    .iter()
                    .map(|p| p.id.unwrap().name())
                    .collect::<Vec<_>>(),
                [
                    "adonis_campaign",
                    "genetics_pavilion",
                    "genetics_pavilion",
                    "pad_campaign"
                ]
            );
            assert_eq!(mixed.focus.as_ref().unwrap().uid, "seen-1");
            reordered.corp.hand.rotate_left(2);
            assert!(mixed == reordered.observe(Runner, &reordered.actions()).unwrap());
        }
        g.apply(Encounter(Choice::Leave)).unwrap();
    }

    let g = restore(&g);
    let runner = g.observe(Runner, &g.actions()).unwrap();
    assert!(runner.accessing.is_none());
    assert_eq!(runner.corp.hand_size, 5);
    assert_eq!(runner.corp.visible_hand.len(), 4);
    for (index, card) in runner.corp.visible_hand.iter().enumerate() {
        assert_eq!(card.uid, format!("seen-{index}"));
        assert_eq!(card.id, Some(print));
    }
    assert_eq!(g.corp.credits, before);
    for order in [first, second] {
        let mut fork = restore(&g);
        fork.apply(Action::Runner(crate::runner::Choice::Order(order)))
            .unwrap();
        for uid in [first, second] {
            assert_eq!(fork.piece(uid).unwrap().virus, 1);
        }
        assert_eq!(fork.corp.credits, before + 10);
        let board = crate::visibility::Board {
            g: &fork,
            seat: Runner,
        };
        assert!(!fork.corp.hand.iter().any(board.hand_visible(Corp)));
    }
}

#[test]
fn access_tools_follow_installation_order_after_the_basic_choices() {
    for (server, print, trash_cost) in [("hq", "spin_doctor", 2), ("rd", "daily_quest", 3)] {
        for host_first in [false, true] {
            let mut g = table();
            let names = if host_first {
                ["cupellation", "gourmand"]
            } else {
                ["gourmand", "cupellation"]
            };
            let tools = names.map(|name| {
                let uid = install(&mut g, name);
                Encounter(if name == "cupellation" {
                    Choice::HostAccess { uid, cost: 1 }
                } else {
                    Choice::TrashToDraw { uid, count: 1 }
                })
            });
            for p in g.corp.hand.iter_mut().chain(&mut g.corp.deck) {
                p.id = id(print).unwrap();
            }
            g.apply(Action::Run(server.into())).unwrap();
            pass(&mut g, Window::Access);
            let [first, second] = tools;
            assert_eq!(
                restore(&g).actions(),
                [
                    Encounter(Choice::Leave),
                    Encounter(Choice::Trash(trash_cost)),
                    first,
                    second,
                ]
            );
        }
    }
}

#[test]
fn a_self_trash_payment_keeps_the_access_private_until_the_corp_answers() {
    let mut g = table();
    g.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
    let tool = install(&mut g, "gourmand");
    let audrey = install(&mut g, "audrey_v2");
    let grip = g.runner.hand.len();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let target = g.accessed_card().unwrap();
    g.apply(Encounter(Choice::TrashToDraw {
        uid: tool,
        count: 1,
    }))
    .unwrap();
    for remove in [false, true] {
        let mut g = restore(&g);
        assert_eq!(g.side, Corp);
        assert_eq!(g.accessed_card(), Some(target));
        assert_eq!(g.corp.deck[0].uid, target);
        assert!(viewed_access(&g, Corp).is_none());
        assert_eq!(viewed_access(&g, Runner).unwrap().uid, target);
        assert_eq!(g.runner.hand.len(), grip);
        assert_eq!(g.piece(audrey).unwrap().virus, 0);
        g.apply(if remove {
            Action::Select(tool)
        } else {
            Action::Answer(false)
        })
        .unwrap();
        assert_eq!(g.runner.removed.iter().any(|p| p.uid == tool), remove);
        assert_eq!(g.runner.discard.iter().any(|p| p.uid == tool), !remove);
        assert!(g.corp.discard.iter().any(|p| p.uid == target && p.faceup));
        assert_eq!(g.runner.hand.len(), grip + 1);
        assert_eq!(g.piece(audrey).unwrap().virus, 1);
    }
}

#[test]
fn the_access_tool_finishes_between_trash_and_access_trash_reactions() {
    use crate::{Occurrence, runner::Choice::Order};

    for print in ["gourmand", "reboot_neutralizing_agent"] {
        let mut g = table();
        g.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
        let loup = g.runner.identity.uid;
        install(&mut g, "reboot_human_rights_riot");
        let audrey = install(&mut g, "audrey_v2");
        let tool = install(&mut g, print);
        let target = id("regolith_mining_license").unwrap();
        for card in &mut g.corp.hand {
            card.id = target;
        }
        let draw = print == "gourmand";
        let choice = if draw {
            Choice::TrashToDraw {
                uid: tool,
                count: 1,
            }
        } else {
            g.named_cards.push((tool, target));
            Choice::FreeTrash(tool)
        };
        let grip = g.runner.hand.len();
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Access);
        let accessed = g.accessed_card().unwrap();
        g.begin_recording();
        g.apply(Encounter(choice)).unwrap();
        let origin = g
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Trash { card, .. } if card.uid == accessed))
            .unwrap()
            .origin;
        assert_eq!(origin.cause.source().unwrap().uid, tool);
        assert_eq!(g.runner.discard.iter().any(|p| p.uid == tool), draw);
        assert_eq!(g.side, Corp);
        assert_eq!(g.runner.hand.len(), grip);
        assert_eq!(g.piece(tool).unwrap().power, 0);

        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Select(g.corp.hand[0].uid)).unwrap();
        assert!(g.activity().events.iter().any(|e| e.origin == origin
            && match e.fact {
                Occurrence::Draw { side: Runner, .. } => draw,
                Occurrence::Counter { card, delta: 1, .. } => !draw && card.uid == tool,
                _ => false,
            }));
        let mut g = restore(&g);
        assert_eq!(g.runner.hand.len(), grip + usize::from(draw));
        assert_eq!(g.piece(tool).unwrap().power, i16::from(!draw));
        assert_eq!(g.piece(audrey).unwrap().virus, 0);
        for source in [loup, audrey] {
            assert!(g.actions().contains(&Action::Runner(Order(source))));
        }
        g.apply(Action::Runner(Order(audrey))).unwrap();
        assert_eq!(g.runner.hand.len(), grip + usize::from(draw) + 1);
        assert_eq!(g.piece(tool).unwrap().power, i16::from(!draw));
        assert_eq!(g.piece(audrey).unwrap().virus, 1);
    }
}

#[test]
fn declining_the_first_copy_does_not_buy_or_expose_the_second_on_resume() {
    let mut g = multi_access(6, 1);
    let first = g.corp.deck[0].uid;
    let second = g.corp.deck[1].uid;
    assert!(view(&g, Runner, &g.actions()).get("priorAccess").is_none());
    g.apply(Encounter(Choice::Leave)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.accessed_card(), Some(second));
    let runner = view(&g, Runner, &g.actions());
    assert_eq!(
        runner["priorAccess"],
        json!({"id":"bellona","index":1,
            "summaryMessage":{"key":"Left in R&D"}})
    );
    assert!(view(&g, Corp, &[]).get("priorAccess").is_none());
    let steal = runner["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["access"] == "steal")
        .unwrap();
    assert_eq!(steal["poolAfter"], 1);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.credits, 1);
    assert_eq!(g.runner.scored[0].uid, second);
    assert_eq!(g.corp.deck[0].uid, first);
    assert!(view(&g, Runner, &g.actions()).get("priorAccess").is_none());
}

#[test]
fn original_prices_and_shortfalls_survive_later_changes_to_the_pool() {
    let mut g = multi_access(6, 2);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(
        view(&g, Runner, &g.actions())["priorAccess"]["summaryMessage"],
        json!({"key":"@join","args":{"separator":" · ",
            "0":{"key":"Stolen"},"1":{"key":"paid {0}₡","args":{"0":5}}
        }})
    );
    assert!(!g.actions().contains(&Encounter(Choice::Steal)));
    g.apply(Encounter(Choice::Leave)).unwrap();
    g.runner.credits += 10;
    let g = restore(&g);
    let runner = view(&g, Runner, &g.actions());
    assert_eq!(runner["priorAccess"]["index"], 2);
    assert_eq!(
        runner["priorAccess"]["summaryMessage"],
        json!({"key":"Can’t steal · need {0}₡ · {1}₡ available.","args":{"0":5,"1":1}})
    );
}

#[test]
fn an_order_prompt_remembers_the_root_before_returning_to_hq() {
    let mut g = table();
    let first = install(&mut g, "manegarm_skunkworks");
    install(&mut g, "manegarm_skunkworks");
    for p in &mut g.server_mut("hq").unwrap().root {
        p.rezzed = false;
    }
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(first))).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    let g = restore(&g);
    assert_eq!(active(&g).unwrap().phase, Window::SelectAccess);
    let runner = view(&g, Runner, &g.actions());
    assert_eq!(
        runner["priorAccess"]["summaryMessage"]["key"],
        "Left in {0} root"
    );
    assert_eq!(
        runner["priorAccess"]["summaryMessage"]["args"]["0"]["key"],
        "HQ"
    );
    assert!(view(&g, Corp, &[]).get("priorAccess").is_none());
}

fn taxed_steal(g: &mut Game, agenda: &str, upgrades: &[&str]) -> Uid {
    for p in &mut g.corp.hand {
        p.id = id(agenda).unwrap();
    }
    for upgrade in upgrades {
        install(g, upgrade);
    }
    g.apply(Action::Run("hq".into())).unwrap();
    pass(g, Window::SelectAccess);
    g.apply(Encounter(Choice::Central)).unwrap();
    g.accessed_card().unwrap()
}

#[test]
fn the_corp_orders_click_and_credit_reactions_to_one_steal_payment() {
    for recording in [false, true] {
        let mut g = table();
        g.corp.identity.id = id("seidr_laboratories_destiny_defined").unwrap();
        let identity = g.corp.identity.uid;
        g.corp.discard.push(g.corp.hand.pop().unwrap());
        let recover = g.corp.discard[0].uid;
        let grid = install(&mut g, "shackleton_grid");
        g.runner.credits = 1;
        g.bad_pub = 1;
        let agenda = taxed_steal(&mut g, "ikawah_project", &[]);
        if recording {
            g.begin_recording();
        }
        g.apply(Encounter(Choice::Steal)).unwrap();
        assert_eq!((g.runner.credits, g.runner.clicks), (0, 2));
        assert_eq!(active(&g).unwrap().credits, 0);
        assert_eq!(g.trigger_order().len(), 2);
        let outside = g.activity().events.iter().find_map(|e| {
            matches!(&e.fact, crate::Occurrence::Credits(t) if t.pool == crate::Pool::Run)
                .then_some(e.id)
        });
        assert_eq!(outside.is_some(), recording);
        for order in [[identity, grid], [grid, identity]] {
            let mut branch = restore(&g);
            if let Some(id) = outside {
                assert!(
                    branch
                        .pending_receipts()
                        .any(|r| r == crate::Receipt::Event(id))
                );
                branch.begin_recording();
            }
            branch.apply(Action::Select(order[0])).unwrap();
            for source in order {
                assert_eq!(branch.side, Corp);
                assert_eq!(branch.prompt.unwrap().source, source);
                assert_eq!(branch.accessed_card(), Some(agenda));
                assert!(branch.runner.scored.is_empty());
                let action = if source == identity {
                    Action::Select(recover)
                } else {
                    assert_eq!(branch.queue.current_parent(), outside);
                    Action::Answer(true)
                };
                branch = restore(&branch);
                if recording {
                    branch.begin_recording();
                }
                branch.apply(action).unwrap();
            }
            assert_eq!(branch.corp.deck[0].uid, recover);
            assert_eq!(branch.runner.hand.len(), 1);
            assert_eq!(branch.runner.scored[0].uid, agenda);
            assert_eq!((branch.runner.credits, branch.runner.clicks), (0, 2));
        }
    }
}

#[test]
fn moving_the_accessed_agenda_during_payment_ends_only_that_steal() {
    use crate::effects::Task;
    let mut g = table();
    g.corp.identity.id = id("seidr_laboratories_destiny_defined").unwrap();
    g.corp.discard = g.corp.hand.split_off(1);
    g.corp.discard[0].id = id("ikawah_project").unwrap();
    let agenda = g.corp.discard[0].uid;
    let other = g.corp.discard[1].uid;
    let next = g.corp.discard[2].uid;
    g.apply(Action::Run("archives".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Archives(agenda))).unwrap();
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.accessed_card(), Some(agenda));
    assert_eq!((g.runner.clicks, g.runner.credits), (2, 10));
    assert!(g.runner.scored.is_empty());
    for pick in [Some(agenda), Some(other), None] {
        let moved = pick == Some(agenda);
        for mut branch in [g.clone(), restore(&g)] {
            branch.begin_recording();
            branch
                .apply(pick.map_or(Action::Answer(false), Action::Select))
                .unwrap();
            if let Some(uid) = pick {
                assert_eq!(branch.corp.deck[0].uid, uid);
            }
            assert_eq!(
                branch
                    .activity()
                    .events
                    .iter()
                    .filter(|e| matches!(e.fact, crate::Occurrence::AccessEnded))
                    .count(),
                1
            );
            let branch = restore(&branch);
            assert_eq!((branch.runner.clicks, branch.runner.credits), (2, 10));
            assert_eq!(branch.runner.scored.is_empty(), moved);
            assert_eq!(branch.accessed_card(), None);
            assert!(
                branch
                    .actions()
                    .contains(&Encounter(Choice::Archives(next)))
            );
            let prior = active(&branch)
                .unwrap()
                .breach
                .prior_access
                .as_ref()
                .unwrap();
            assert_eq!(prior.paid, 2);
            assert_eq!(matches!(prior.result, AccessResult::Accessed), moved);
            assert_eq!(matches!(prior.result, AccessResult::Stolen), !moved);
            assert!(view(&branch, Corp, &[])["priorAccess"].is_null());
        }
    }
    // An earlier split payment could pause on the same reaction before
    // paying the printed part. A closed access cannot charge it again.
    let step = g
        .queue
        .iter_mut()
        .find(|t| matches!(t, Task::CompleteSteal(uid) if *uid == agenda))
        .unwrap();
    *step = Task::PayPrintedSteal(agenda);
    let mut legacy = restore(&g);
    legacy.apply(Action::Select(agenda)).unwrap();
    assert_eq!(legacy.runner.clicks, 2);
    assert_eq!(legacy.corp.deck[0].uid, agenda);
    assert!(legacy.runner.scored.is_empty());
}

#[test]
fn steal_cost_charges_both_clicks_before_the_credit_reaction() {
    use crate::runner::{Choice::Mode, Mode::Draw};
    for manual in [false, true] {
        let mut g = table();
        let bank = install(&mut g, "net_mercur");
        g.piece_mut(bank).unwrap().credits = 1;
        g.runner.credits = if manual { 2 } else { 1 };
        let agenda = taxed_steal(&mut g, "ikawah_project", &["strongbox"]);
        let pool = g.runner.credits;
        let hand = g.runner.hand.len();
        assert_eq!(g.runner.clicks, 3);
        g.manual_funding[Runner as usize] = manual;
        let mut declined = restore(&g);
        declined.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!((declined.runner.clicks, declined.runner.credits), (3, pool));
        assert_eq!(declined.piece(bank).unwrap().credits, 1);
        g.apply(Encounter(Choice::Steal)).unwrap();
        if manual {
            assert_eq!((g.runner.clicks, g.runner.credits), (3, pool));
            g = restore(&g);
            g.apply(Action::Funding(1)).unwrap();
        }
        assert_eq!((g.runner.clicks, g.runner.credits), (1, pool - 1));
        assert_eq!(g.piece(bank).unwrap().credits, 0);
        assert_eq!(g.accessed_card(), Some(agenda));
        assert!(g.runner.scored.is_empty());
        assert!(active(&g).unwrap().breach.prior_access.is_none());
        assert!(view(&g, Corp, &[])["priorAccess"].is_null());
        // A saved spend reaction from before the combined checkpoint has
        // only paid Strongbox's click so far, plus the full credit split.
        let mut legacy = g.clone();
        legacy.runner.clicks += 1;
        current(&mut legacy).unwrap().run_effects_mut().click_lost -= 1;
        let task = legacy
            .queue
            .iter_mut()
            .find(|t| matches!(t, crate::effects::Task::CompleteSteal(uid) if *uid == agenda))
            .unwrap();
        *task = crate::effects::Task::PayPrintedSteal(agenda);
        for mut branch in [g.clone(), restore(&g), restore(&legacy)] {
            branch.apply(Action::Runner(Mode(Draw))).unwrap();
            assert_eq!((branch.runner.clicks, branch.runner.credits), (1, pool - 1));
            assert_eq!(branch.piece(bank).unwrap().credits, 0);
            assert_eq!(branch.runner.hand.len(), hand + 1);
            assert_eq!(branch.runner.scored[0].uid, agenda);
            let prior = active(&branch)
                .unwrap()
                .breach
                .prior_access
                .as_ref()
                .unwrap();
            assert_eq!(prior.paid, 2);
            assert!(matches!(prior.result, AccessResult::Stolen));
        }
    }
}

#[test]
fn steal_cost_damage_keeps_two_hits_but_one_reaction_window() {
    let mut g = table();
    g.corp.identity.id = id("chronos_protocol_selective_mind_mapping").unwrap();
    install(&mut g, "titanium_ribs");
    let clan = install(&mut g, "clan_vengeance");
    for _ in 0..2 {
        g.runner.hand.push(g.runner.deck.pop().unwrap());
    }
    let cards: Vec<_> = g.runner.hand.iter().map(|p| p.uid).collect();
    let agenda = taxed_steal(&mut g, "obokata_protocol", &["ben_musashi"]);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.side, Corp);
    g.apply(Action::Answer(true)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(cards[0])).unwrap();
    assert_eq!(g.side, Runner);
    g.apply(Action::Select(cards[1])).unwrap();
    assert_eq!(g.runner.hand.len(), 5);
    assert_eq!(g.piece(clan).unwrap().power, 0);
    assert_eq!(g.accessed_card(), Some(agenda));
    for mut branch in [g.clone(), restore(&g)] {
        for &uid in &cards[2..6] {
            branch.apply(Action::Select(uid)).unwrap();
        }
        assert_eq!(branch.runner.hand.len(), 1);
        assert_eq!(branch.runner.hand[0].uid, cards[6]);
        assert_eq!(branch.piece(clan).unwrap().power, 0);
        assert!(branch.runner.scored.is_empty());
        let orders = branch.actions();
        assert_eq!(orders.len(), 2);
        for order in orders {
            assert!(
                matches!(order, Action::Runner(crate::runner::Choice::OrderPart(uid, _)) if uid == clan)
            );
            let mut fork = restore(&branch);
            fork.apply(order).unwrap();
            assert_eq!(fork.piece(clan).unwrap().power, 2);
            assert_eq!(fork.runner.scored[0].uid, agenda);
            assert_eq!(fork.runner.hand.len(), 1);
        }
    }
}

#[test]
fn a_funded_steal_commits_the_card_rule_and_leaves_the_copies_for_payment() {
    for (print, expected) in [
        (
            "sds_drone_deployment",
            json!({"kind":"trashInstalledProgram"}),
        ),
        ("reboot_mindmap_optimization", json!({"kind":"trashGrip"})),
        ("degree_mill", json!({"kind":"shuffleInstalled","count":2})),
    ] {
        let mut g = table();
        let program = install(&mut g, "mimic");
        let hardware = install(&mut g, "akamatsu_mem_chip");
        let grip: Vec<_> = g.runner.hand.iter().map(|p| p.uid).collect();
        g.bad_pub = 1;
        g.runner.credits = 5;
        let agenda = taxed_steal(&mut g, print, &["red_herrings"]);
        let steal = Encounter(Choice::Steal);
        let terms = json!([5, 0, 0, 0, expected]);
        assert_eq!(json!(g.offer_terms(&steal))[10], terms);
        let mut decline = restore(&g);
        decline.apply(Encounter(Choice::Leave)).unwrap();
        assert_eq!(decline.runner.credits, 5);
        assert_eq!(decline.rig.len(), 2);
        assert_eq!(decline.runner.hand.len(), grip.len());
        assert!(decline.runner.scored.is_empty());

        for manual in [false, true] {
            let mut paying = restore(&g);
            paying.manual_funding[Runner as usize] = manual;
            if manual {
                paying.begin_recording();
            }
            paying.apply(steal.clone()).unwrap();
            if manual {
                assert_eq!(paying.runner.credits, 5);
                let legacy = json!(paying.payment_v1().unwrap());
                assert_eq!(legacy["steal"], json!([5, 0, 0, 0, true]));
                paying = restore(&paying);
                assert_eq!(json!(paying.payment_v2().unwrap())["steal"], terms);
                paying.apply(Action::Funding(1)).unwrap();
            }
            assert_eq!(paying.runner.credits, 1);
            assert!(paying.runner.scored.is_empty());
            assert_eq!(paying.accessed_card(), Some(agenda));
            assert!(view(&paying, Corp, &[])["priorAccess"].is_null());
            let eligible = match print {
                "sds_drone_deployment" => vec![program],
                "reboot_mindmap_optimization" => grip.clone(),
                _ => vec![program, hardware],
            };
            let offered = paying.actions();
            assert_eq!(offered.len(), eligible.len());
            assert!(
                eligible
                    .iter()
                    .all(|&uid| offered.contains(&Action::Select(uid)))
            );
            for mut branch in [paying.clone(), restore(&paying)] {
                branch.apply(Action::Select(eligible[0])).unwrap();
                if print == "degree_mill" {
                    assert!(branch.runner.scored.is_empty());
                    branch = restore(&branch);
                    assert_eq!(branch.actions(), [Action::Select(hardware)]);
                    branch.apply(Action::Select(hardware)).unwrap();
                    for uid in [program, hardware] {
                        assert!(branch.runner.deck.iter().any(|p| p.uid == uid));
                    }
                } else {
                    assert_eq!(branch.runner.discard.len(), 1);
                    assert_eq!(branch.runner.discard[0].uid, eligible[0]);
                }
                let reopened = restore(&branch);
                assert_eq!(reopened.runner.scored.len(), 1);
                assert_eq!(reopened.runner.scored[0].uid, agenda);
                assert_eq!(reopened.runner.credits, 1);
                assert_ne!(reopened.accessed_card(), Some(agenda));
            }
        }
    }
}

#[test]
fn steal_cost_trashes_only_a_survivor_of_the_random_return_and_net_hit() {
    let mut g = table();
    install(&mut g, "titanium_ribs");
    let clan = install(&mut g, "clan_vengeance");
    let agenda = taxed_steal(
        &mut g,
        "reboot_mindmap_optimization",
        &["daniela_jorge_inacio", "ben_musashi"],
    );
    let mut short = g.clone();
    short.runner.hand.pop();
    assert_eq!(short.actions(), [Encounter(Choice::Leave)]);
    let deck = g.runner.deck.len();
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.deck.len(), deck + 2);
    assert_eq!(g.runner.hand.len(), 3);
    let picked: Vec<_> = g.runner.hand.iter().map(|p| p.uid).collect();
    g.apply(Action::Select(picked[0])).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(picked[1])).unwrap();
    assert_eq!(g.actions(), [Action::Select(picked[2])]);
    assert_eq!(g.piece(clan).unwrap().power, 0);
    assert_eq!(g.accessed_card(), Some(agenda));
    for mut branch in [g.clone(), restore(&g)] {
        branch.apply(Action::Select(picked[2])).unwrap();
        assert!(branch.runner.hand.is_empty());
        assert_eq!(branch.runner.discard.len(), 3);
        assert_eq!(branch.runner.deck.len(), deck + 2);
        assert_eq!(branch.piece(clan).unwrap().power, 1);
        assert_eq!(branch.runner.scored[0].uid, agenda);
    }
}

#[test]
fn emptying_a_bank_does_not_preempt_its_selection_for_a_steal() {
    let mut g = table();
    let bank = install(&mut g, "ghost_runner");
    let program = install(&mut g, "mimic");
    g.piece_mut(bank).unwrap().credits = 1;
    g.runner.credits = 4;
    let agenda = taxed_steal(&mut g, "degree_mill", &["red_herrings"]);
    let deck = g.runner.deck.len();
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!((g.runner.credits, g.piece(bank).unwrap().credits), (0, 0));
    for [first, second] in [[program, bank], [bank, program]] {
        let mut branch = restore(&g);
        branch.apply(Action::Select(first)).unwrap();
        let mut branch = restore(&branch);
        branch.apply(Action::Select(second)).unwrap();
        assert_eq!(branch.runner.scored[0].uid, agenda);
        assert_eq!(branch.runner.deck.len(), deck + 2);
        assert!(branch.runner.discard.is_empty());
        assert!(branch.rig.is_empty());
    }
}

#[test]
fn an_older_steal_can_lose_a_required_install_during_a_spending_reaction() {
    use crate::effects::Task;
    let mut g = table();
    let bank = install(&mut g, "ghost_runner");
    let mercur = install(&mut g, "net_mercur");
    g.piece_mut(bank).unwrap().credits = 1;
    g.runner.credits = 4;
    let agenda = taxed_steal(&mut g, "degree_mill", &["red_herrings"]);
    let card = g.piece(agenda).unwrap().into();
    // Older writers provisionally recorded a steal and settled credit
    // reactions before requesting the two installed cards.
    let r = g.run.as_mut().unwrap();
    r.breach.prior_access = Some(Box::new(PriorAccess {
        id: id("degree_mill").unwrap(),
        index: r.breach.index,
        result: AccessResult::Stolen,
        paid: 5,
        removed_by: None,
        unpaid: Vec::new(),
    }));
    g.queue.push(Task::PayPrintedSteal(agenda));
    crate::pay::steal(
        &mut g,
        5,
        crate::PaymentReason::Steal { card, public: true },
        false,
        vec![],
    )
    .unwrap();
    let orders = g.resolve_forced().unwrap();
    assert_eq!(orders.len(), 2);
    for order in orders {
        let mut fork = restore(&g);
        fork.apply(order).unwrap();
        assert_eq!(fork.actions().len(), 2);
        for answer in fork.actions() {
            let mut branch = restore(&fork);
            branch.begin_recording();
            branch.apply(answer).unwrap();
            assert_eq!(branch.runner.credits, 0);
            assert!(branch.runner.scored.is_empty());
            assert!(branch.corp.hand.iter().any(|p| p.uid == agenda));
            assert_eq!(branch.runner.discard[0].uid, bank);
            assert_eq!(branch.rig[0].uid, mercur);
            let next = branch.accessed_card().unwrap();
            assert_eq!(branch.piece(next).unwrap().id, id("red_herrings").unwrap());
            let prior = active(&branch)
                .unwrap()
                .breach
                .prior_access
                .as_ref()
                .unwrap();
            assert_eq!(prior.paid, 5);
            assert!(matches!(prior.result, AccessResult::Accessed));
            let events = &branch.activity().events;
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e.fact, crate::Occurrence::AccessEnded))
                    .count(),
                1
            );
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e.fact, crate::Occurrence::StealDeclined { .. }))
            );
            assert!(!restore(&branch).actions().is_empty());
        }
    }
}

#[test]
fn an_unpayable_printed_cost_never_completes_an_older_steal() {
    for title in [
        "sds_drone_deployment",
        "reboot_mindmap_optimization",
        "obokata_protocol",
        "ikawah_project",
    ] {
        let mut g = table();
        let agenda = taxed_steal(&mut g, title, &["red_herrings"]);
        g.runner.credits = 0;
        g.runner.clicks = 0;
        g.runner.discard.append(&mut g.runner.hand);
        g.queue.push(crate::effects::Task::PayPrintedSteal(agenda));
        let mut branch = restore(&g);
        assert!(!branch.resolve_forced().unwrap().is_empty(), "{title}");
        let next = branch.accessed_card().unwrap();
        assert_eq!(branch.piece(next).unwrap().id, id("red_herrings").unwrap());
        assert!(branch.corp.hand.iter().any(|p| p.uid == agenda));
        assert!(branch.runner.scored.is_empty());
        assert!(branch.winner.is_none());
    }
}

#[test]
fn an_older_steal_checks_only_the_remaining_hit_at_the_last_card_threshold() {
    let mut g = table();
    g.runner.hand.push(g.runner.deck.pop().unwrap());
    g.runner.credits = 5;
    let agenda = taxed_steal(&mut g, "obokata_protocol", &["red_herrings", "ben_musashi"]);
    assert_eq!(g.runner.hand.len(), 6);
    let mut decline = restore(&g);
    decline.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!((decline.runner.credits, decline.runner.hand.len()), (5, 6));
    assert!(decline.runner.scored.is_empty());
    let mut fresh = g.clone();
    fresh.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!((fresh.runner.credits, fresh.runner.hand.len()), (0, 0));
    assert_eq!(fresh.runner.discard.len(), 6);
    assert_eq!(fresh.runner.scored[0].uid, agenda);

    // Older writers paid five credits and took the supplemental hit
    // before spending reactions. Leave both upgrades in place. Neither
    // can be charged a second time, even if the Runner is one card short.
    g.runner.credits = 0;
    g.runner.discard.extend(g.runner.hand.split_off(4));
    let r = g.run.as_mut().unwrap();
    r.breach.prior_access = Some(Box::new(PriorAccess {
        id: id("obokata_protocol").unwrap(),
        index: r.breach.index,
        result: AccessResult::Stolen,
        paid: 5,
        removed_by: None,
        unpaid: Vec::new(),
    }));
    g.queue.push(crate::effects::Task::PayPrintedSteal(agenda));
    for short in [false, true] {
        let mut pending = g.clone();
        if short {
            pending
                .runner
                .discard
                .push(pending.runner.hand.pop().unwrap());
        }
        for next in [pending.clone(), restore(&pending)] {
            for recording in [false, true] {
                let mut branch = next.clone();
                if recording {
                    branch.begin_recording();
                }
                assert!(!branch.resolve_forced().unwrap().is_empty());
                assert!(branch.winner.is_none());
                assert_eq!(branch.runner.credits, 0);
                assert_eq!(branch.runner.hand.len(), if short { 3 } else { 0 });
                assert_eq!(branch.runner.discard.len(), if short { 3 } else { 6 });
                assert_eq!(branch.runner.scored.iter().any(|p| p.uid == agenda), !short);
                assert_eq!(branch.corp.hand.iter().any(|p| p.uid == agenda), short);
                let prior = active(&branch)
                    .unwrap()
                    .breach
                    .prior_access
                    .as_ref()
                    .unwrap();
                assert_eq!(prior.paid, 5);
                assert_eq!(matches!(prior.result, AccessResult::Stolen), !short);
                assert_eq!(matches!(prior.result, AccessResult::Accessed), short);
                assert!(view(&branch, Corp, &[])["priorAccess"].is_null());
                let events = &branch.activity().events;
                assert_eq!(
                    events
                        .iter()
                        .filter(|e| matches!(e.fact, crate::Occurrence::AccessEnded))
                        .count(),
                    usize::from(recording)
                );
                assert!(!events.iter().any(|e| matches!(
                    e.fact,
                    crate::Occurrence::StealDeclined { .. } | crate::Occurrence::StealFees { .. }
                )));
                let mut reopened = restore(&branch);
                assert_eq!(reopened.resolve_forced().unwrap(), branch.actions());
                assert_eq!(reopened.runner.hand.len(), branch.runner.hand.len());
                assert_eq!(reopened.runner.scored.len(), branch.runner.scored.len());
            }
        }
    }
}

#[test]
fn steal_cost_shuffles_both_cards_before_a_surviving_bank_can_react() {
    use crate::runner::{Choice::Mode, Mode::Load};

    let mut g = table();
    let bank = install(&mut g, "net_mercur");
    let first = install(&mut g, "mimic");
    let other = install(&mut g, "fermenter");
    g.runner.credits = 0;
    g.piece_mut(bank).unwrap().credits = 5;
    let agenda = taxed_steal(&mut g, "degree_mill", &["red_herrings"]);
    let deck = g.runner.deck.len();
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    g.apply(Action::Select(first)).unwrap();
    assert_eq!(g.rig.len(), 3);
    assert_eq!(g.runner.deck.len(), deck);
    assert!(!g.actions().contains(&Action::Select(first)));
    for second in [bank, other] {
        for mut branch in [g.clone(), restore(&g)] {
            branch.apply(Action::Select(second)).unwrap();
            assert_eq!(branch.rig.len(), 1);
            assert_eq!(branch.runner.deck.len(), deck + 2);
            for uid in [first, second] {
                assert!(branch.runner.deck.iter().any(|p| p.uid == uid));
            }
            if second == other {
                assert_eq!(branch.accessed_card(), Some(agenda));
                assert!(branch.runner.scored.is_empty());
                branch = restore(&branch);
                branch.apply(Action::Runner(Mode(Load))).unwrap();
                assert_eq!(branch.piece(bank).unwrap().credits, 1);
            }
            assert_eq!(branch.runner.scored[0].uid, agenda);
            assert_eq!(branch.runner.credits, 0);
            assert_eq!(
                active(&branch)
                    .unwrap()
                    .breach
                    .prior_access
                    .as_ref()
                    .unwrap()
                    .paid,
                5
            );
        }
    }
}

#[test]
fn a_private_shortfall_receipt_preserves_the_card_rule_at_the_failed_access() {
    let mut g = table();
    install(&mut g, "akamatsu_mem_chip");
    g.corp.deck[0].id = id("degree_mill").unwrap();
    g.turn_effects.central_extra_access = 1;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
    let hint = view(&g, Runner, &g.actions())["pickHintMessage"].clone();
    assert_eq!(
        hint["args"]["0"]["key"],
        "Shuffle 2 installed cards into the stack"
    );
    g.begin_recording();
    g.apply(Encounter(Choice::Leave)).unwrap();
    let (rules, unpaid) = g
        .activity()
        .events
        .iter()
        .find_map(|e| {
            if let crate::Occurrence::StealDeclined {
                restrictions,
                unpaid,
                ..
            } = &e.fact
            {
                Some((restrictions, unpaid))
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        unpaid,
        &[UnpaidStealCost::Cards(
            trace7_cards::StealCards::ShuffleInstalled { count: 2 }
        )]
    );
    let reopened = restore(&g);
    assert_eq!(
        view(&reopened, Runner, &reopened.actions())["priorAccess"]["summaryMessage"],
        hint
    );
    assert!(view(&reopened, Corp, &[])["priorAccess"].is_null());

    // Simulate a changed print. Only the old marker needs to consult the
    // printed definition to recover the missing details.
    let new_text = id("sds_drone_deployment").unwrap();
    let old = serde_json::from_value(json!("Card")).unwrap();
    let render =
        |costs: &[UnpaidStealCost]| crate::view::steal_declined(new_text, rules, costs).to_string();
    assert!(render(unpaid).contains("Shuffle 2 installed cards into the stack"));
    assert!(render(&[old]).contains("trash 1 installed program"));
}

#[test]
fn net_damage_blockers_agree_at_offer_refusal_and_reopen() {
    let agenda = id("obokata_protocol").unwrap();
    for (tool, cards, prevented) in [
        ("guru_davinder", 4, true),
        ("guru_davinder", 3, true),
        ("feedback_filter", 3, false),
        ("feedback_filter", 4, false),
    ] {
        let mut g = table();
        install(&mut g, tool);
        g.runner.hand.truncate(cards);
        g.corp.deck[0].id = agenda;
        g.turn_effects.central_extra_access = 1;
        g.apply(Action::Run("rd".into())).unwrap();
        pass(&mut g, Window::Access);
        for mut state in [restore(&g), g] {
            let payable = cards == 4 && !prevented;
            let action = Encounter(Choice::Steal);
            let menu = state.actions();
            assert_eq!(menu.contains(&action), payable);
            assert!(menu.contains(&Encounter(Choice::Leave)));
            assert_eq!(state.steal_shortfall(agenda).is_some(), !payable);
            let hint = view(&state, Runner, &menu)["pickHintMessage"].clone();
            assert!(view(&state, Corp, &[])["pickHintMessage"].is_null());
            if prevented {
                assert_eq!(
                    hint,
                    json!({"key":"Can’t steal · you can’t pay net damage as a cost."})
                );
            } else if !payable {
                assert_eq!(hint["key"], "Additional cost · {0}");
                assert_eq!(hint["args"]["0"]["key"], "{0} net damage");
                assert_eq!(hint["args"]["0"]["args"]["0"], 4);
            } else {
                let mut yes = restore(&state);
                yes.apply(action).unwrap();
                assert_eq!(yes.runner.hand.len(), 0);
                assert_eq!(yes.runner.scored[0].id, agenda);
            }
            state.begin_recording();
            state.apply(Encounter(Choice::Leave)).unwrap();
            assert_eq!(state.runner.hand.len(), cards);
            assert!(state.runner.scored.is_empty());
            let (reasons, unpaid) = state
                .activity()
                .events
                .iter()
                .find_map(|entry| {
                    if let crate::Occurrence::StealDeclined {
                        restrictions,
                        unpaid,
                        ..
                    } = &entry.fact
                    {
                        Some((restrictions, unpaid))
                    } else {
                        None
                    }
                })
                .unwrap();
            assert_eq!(reasons.is_empty(), payable);
            assert_eq!(unpaid.contains(&UnpaidStealCost::PreventedNet), prevented);
            let next = restore(&state);
            assert!(view(&next, Corp, &[])["priorAccess"].is_null());
            let prior = &view(&next, Runner, &next.actions())["priorAccess"]["summaryMessage"];
            if payable {
                assert_eq!(prior["key"], "Left in R&D");
            } else {
                assert_eq!(*prior, hint);
            }
        }
    }
}

#[test]
fn standalone_net_prevention_blocks_a_set_aside_steal_without_disclosing_a_prior_slot() {
    let mut g = table();
    install(&mut g, "guru_davinder");
    let source = g.runner.hand[0].uid;
    g.runner.hand[0].id = id("deep_dive").unwrap();
    let agenda = g.corp.deck[0].uid;
    g.corp.deck[0].id = id("obokata_protocol").unwrap();
    aside::set_aside(&mut g, source, 1, false).unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(agenda)).unwrap();
    let mut next = restore(&g);
    assert_eq!(next.actions(), [Encounter(Choice::Leave)]);
    let key = "Can’t steal · you can’t pay net damage as a cost.";
    assert_eq!(
        view(&next, Runner, &next.actions())["pickHintMessage"]["key"],
        key
    );
    assert!(view(&next, Corp, &[])["pickHintMessage"].is_null());
    next.apply(Encounter(Choice::Leave)).unwrap();
    assert!(next.corp.deck.iter().any(|p| p.uid == agenda));
    assert!(view(&next, Runner, &next.actions())["priorAccess"].is_null());
}

#[test]
fn a_removal_retains_the_charge_without_reporting_a_trash_or_exposing_the_next_card() {
    for manual in [false, true] {
        let mut g = table();
        let slums = install(&mut g, "salsette_slums");
        g.manual_funding[Runner as usize] = manual;
        g.bad_pub = 1;
        g.runner.credits = 3;
        g.corp.deck[0].id = id("marilyn_campaign").unwrap();
        let first = g.corp.deck[0].uid;
        let next = g.corp.deck[1].uid;
        g.turn_effects.central_extra_access = 1;
        g.apply(Action::Run("rd".into())).unwrap();
        pass(&mut g, Window::Access);
        for (choice, removed, trashed) in [
            (
                Choice::RemoveAccess {
                    uid: slums,
                    cost: 3,
                },
                true,
                false,
            ),
            (Choice::Trash(3), false, true),
            (Choice::Leave, false, false),
        ] {
            for mut state in [restore(&g), g.clone()] {
                state.apply(Encounter(choice)).unwrap();
                if manual && (removed || trashed) {
                    assert_eq!(state.accessed_card(), Some(first));
                    assert!(view(&state, Runner, &state.actions())["priorAccess"].is_null());
                    state = restore(&state);
                    state.apply(Action::Funding(1)).unwrap();
                }
                let state = restore(&state);
                assert_eq!(state.accessed_card(), Some(next));
                assert_eq!(state.corp.removed.iter().any(|p| p.uid == first), removed);
                assert_eq!(state.corp.discard.iter().any(|p| p.uid == first), trashed);
                assert_eq!(state.runner.credits, if removed || trashed { 1 } else { 3 });
                assert_eq!(
                    active(&state).unwrap().credits,
                    if removed || trashed { 0 } else { 1 }
                );
                let prior = active(&state)
                    .unwrap()
                    .breach
                    .prior_access
                    .as_deref()
                    .unwrap();
                assert_eq!(prior.paid, if removed || trashed { 3 } else { 0 });
                assert_eq!(
                    prior.removed_by,
                    removed.then(|| id("salsette_slums").unwrap())
                );
                let runner = view(&state, Runner, &state.actions());
                let summary = &runner["priorAccess"]["summaryMessage"];
                if removed {
                    assert_eq!(summary["args"]["0"]["key"], "Removed from game with {0}");
                    assert_eq!(summary["args"]["1"]["args"]["0"], 3);
                } else if trashed {
                    assert_eq!(summary["args"]["0"]["key"], "Trashed");
                } else {
                    assert_eq!(summary["key"], "Left in R&D");
                }
                let peer = view(&state, Corp, &[]);
                assert!(peer["priorAccess"].is_null());
                assert!(peer["accessing"].is_null());
            }
        }
    }
}

#[test]
fn paying_carnivore_under_a_prohibition_is_a_discard_without_a_trash() {
    let mut g = table();
    let tool = install(&mut g, "carnivore");
    let target = g.corp.deck[0].uid;
    g.turn_effects.central_extra_access = 1;
    g.apply(Action::Run("rd".into())).unwrap();
    current(&mut g).unwrap().run_effects_mut().locked = true;
    pass(&mut g, Window::Access);
    let action = Choice::TrashWithGrip {
        uid: tool,
        count: 2,
    };
    assert!(matches!(
        g.access_quote(action),
        Some(AccessDecision::DiscardOnly { .. })
    ));
    g.apply(Encounter(action)).unwrap();
    let hand = g.runner.hand.len();
    let picks = g
        .runner
        .hand
        .iter()
        .take(2)
        .map(|p| p.uid)
        .collect::<Vec<_>>();
    g.apply(Action::Select(picks[0])).unwrap();
    let mut next = restore(&g);
    next.apply(Action::Select(picks[1])).unwrap();
    assert_eq!(next.runner.hand.len(), hand - 2);
    assert!(next.corp.deck.iter().any(|p| p.uid == target));
    assert!(next.corp.discard.is_empty());
    assert_eq!(
        view(&next, Runner, &next.actions())["priorAccess"]["summaryMessage"]["key"],
        "Accessed"
    );
}

#[test]
fn paying_a_tool_can_pause_before_its_destination_is_known() {
    use crate::runner::{Choice::Mode, Mode::Draw};

    for removal in [false, true] {
        let mut g = table();
        let tool = install(
            &mut g,
            if removal {
                "salsette_slums"
            } else {
                "cupellation"
            },
        );
        let bank = install(&mut g, "penumbral_toolkit");
        install(&mut g, "net_mercur");
        g.piece_mut(bank).unwrap().credits = 4;
        g.runner.credits = 0;
        g.turn_effects.central_extra_access = 1;
        g.corp.deck[0].id = id("marilyn_campaign").unwrap();
        let target = g.corp.deck[0].uid;
        let next = g.corp.deck[1].uid;
        g.apply(Action::Run("rd".into())).unwrap();
        pass(&mut g, Window::Access);
        let (choice, price) = if removal {
            (Choice::RemoveAccess { uid: tool, cost: 3 }, 3)
        } else {
            (Choice::HostAccess { uid: tool, cost: 1 }, 1)
        };
        g.apply(Encounter(choice)).unwrap();
        let draw = Action::Runner(Mode(Draw));
        assert!(g.actions().contains(&draw), "{:?}", g.actions());
        assert!(active(&g).unwrap().breach.prior_access.is_none());
        assert_eq!(g.accessed_card(), Some(target));
        assert_eq!(g.piece(bank).unwrap().credits, 4 - price);
        assert_eq!(g.piece(tool).unwrap().used == Some(g.serial), removal);
        let hand = g.runner.hand.len();
        for reinstall in [false, true] {
            let mut paused = g.clone();
            if reinstall {
                let old = paused.piece(tool).unwrap().installation_id();
                paused.return_to_hand(tool).unwrap();
                let mut copy = paused.take(tool).unwrap();
                copy.faceup = true;
                paused.rig.push(copy);
                assert_ne!(old, paused.piece(tool).unwrap().installation_id());
            }
            for mut fork in [restore(&paused), paused] {
                fork.apply(draw.clone()).unwrap();
                assert_eq!(fork.piece(bank).unwrap().credits, 4 - price);
                assert_eq!(fork.runner.hand.len(), hand + 1);
                assert_eq!(fork.accessed_card(), Some(next));
                assert_eq!(fork.corp.removed.iter().any(|p| p.uid == target), removal);
                assert_eq!(
                    fork.corp.deck.iter().any(|p| p.uid == target),
                    !removal && reinstall
                );
                assert_eq!(
                    fork.hosted
                        .iter()
                        .any(|p| p.uid == target && p.host == Some(tool)),
                    !removal && !reinstall
                );
                assert_eq!(
                    fork.piece(tool).unwrap().used == Some(fork.serial),
                    removal && !reinstall
                );
                let prior = active(&fork)
                    .unwrap()
                    .breach
                    .prior_access
                    .as_deref()
                    .unwrap();
                assert_eq!(prior.paid, price);
                assert_eq!(prior.removed_by.is_some(), removal);
                assert_eq!(
                    matches!(prior.result, AccessResult::Hosted(_)),
                    !removal && !reinstall
                );
                assert!(view(&fork, Corp, &[])["priorAccess"].is_null());
            }
        }

        // Earlier saves had a provisional outcome and no installation binding.
        // Their deferred action owns the use but never another credit payment.
        let mut old = serde_json::to_value(&g).unwrap();
        let run = &mut old["run"];
        assert!(
            run["active_breach"]
                .as_object_mut()
                .unwrap()
                .remove("pending")
                .is_some()
        );
        let target_id = g.piece(target).unwrap().id;
        run["prior_access"] = if removal {
            json!({"id":target_id, "index":1, "result":"Accessed"})
        } else {
            json!({"id":target_id, "index":1, "result":{"Hosted":g.piece(tool).unwrap().id}, "paid":1})
        };
        let (name, field) = if removal {
            ("RemoveAccess", "claimed")
        } else {
            ("PaidAccessHost", "installation")
        };
        let task = old["queue"]["pending"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find_map(|q| q.get_mut("task")?.get_mut(name)?.as_object_mut())
            .unwrap();
        assert!(task.remove(field).is_some());
        let mut prior: Game = serde_json::from_value(old).unwrap();
        if removal {
            prior.piece_mut(tool).unwrap().used = None;
        }
        prior
            .bind("production-rules", [&g.formats[0], &g.formats[1]])
            .unwrap();
        if !removal {
            let mut lost = restore(&prior);
            lost.return_to_hand(tool).unwrap();
            lost.apply(draw.clone()).unwrap();
            assert!(lost.corp.deck.iter().any(|p| p.uid == target));
            assert_eq!(lost.accessed_card(), Some(next));
            let receipt = active(&lost)
                .unwrap()
                .breach
                .prior_access
                .as_deref()
                .unwrap();
            assert!(matches!(receipt.result, AccessResult::Accessed));
            assert_eq!(receipt.paid, price);
        }
        let mut prior = restore(&prior);
        prior.apply(draw).unwrap();
        assert_eq!(prior.accessed_card(), Some(next));
        assert_eq!(prior.piece(bank).unwrap().credits, 4 - price);
        assert_eq!(
            prior.piece(tool).unwrap().used == Some(prior.serial),
            removal
        );
        assert_eq!(prior.hosted.iter().any(|p| p.uid == target), !removal);
        assert_eq!(prior.corp.removed.iter().any(|p| p.uid == target), removal);
    }
}

#[test]
fn hosting_an_accessed_agenda_ends_that_access_without_a_steal() {
    let mut g = table();
    let host = install(&mut g, "film_critic");
    g.turn_effects.central_extra_access = 1;
    g.corp.deck[0].id = id("offworld_office").unwrap();
    let target = g.corp.deck[0].uid;
    let next = g.corp.deck[1].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..15 {
        if g.archives_tool_prompt().is_some() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.archives_tool_prompt(), Some((host, target)));
    for mut fork in [restore(&g), g] {
        fork.apply(Action::Answer(true)).unwrap();
        assert_eq!(fork.held_agenda(host), Some(target));
        assert_eq!(fork.accessed_card(), Some(next));
        assert!(fork.runner.scored.is_empty());
        assert_eq!(
            view(&fork, Runner, &fork.actions())["priorAccess"]["summaryMessage"]["key"],
            "Hosted on {0}"
        );
        assert!(view(&fork, Corp, &[])["priorAccess"].is_null());
    }
}

#[test]
fn hosting_before_whistleblower_consumes_the_waiver_on_the_first_matching_agenda() {
    let mut g = table();
    let critic = install(&mut g, "film_critic");
    let whistle = install(&mut g, "whistleblower");
    let print = id("bellona").unwrap();
    for card in &mut g.corp.deck[..2] {
        card.id = print;
    }
    let first = g.corp.deck[0].uid;
    let next = g.corp.deck[1].uid;
    g.runner.credits = 0;
    g.turn_effects.central_extra_access = 1;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Success);
    g.apply(Action::Answer(true)).unwrap();
    g.apply(Action::Name(print)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == whistle));
    pass(&mut g, Window::Access);
    let order = |uid| Action::Runner(crate::runner::Choice::Order(uid));
    let choices = g.actions();
    assert_eq!(choices.len(), 2);
    assert!(choices.contains(&order(critic)) && choices.contains(&order(whistle)));
    assert_eq!(g.accessed_card(), Some(first));
    assert!(active(&g).unwrap().run_effects().free_steals.is_empty());

    for mut steal in [restore(&g), g] {
        let mut host = restore(&steal);
        host.apply(order(critic)).unwrap();
        assert_eq!(host.archives_tool_prompt(), Some((critic, first)));
        let mut host = restore(&host);
        host.apply(Action::Answer(true)).unwrap();
        assert_eq!(host.held_agenda(critic), Some(first));
        assert!(host.runner.scored.is_empty());
        assert_eq!(host.accessed_card(), Some(next));
        assert_eq!(host.actions(), [Encounter(Choice::Leave)]);

        // Stealing first closes that access. The unused host is offered
        // exactly once on the second copy, whose price still applies.
        steal.apply(order(whistle)).unwrap();
        assert_eq!(steal.runner.scored.len(), 1);
        assert_eq!(steal.runner.scored[0].uid, first);
        assert_eq!(steal.runner.credits, 0);
        assert_eq!(steal.archives_tool_prompt(), Some((critic, next)));
        let mut steal = restore(&steal);
        steal.apply(Action::Answer(false)).unwrap();
        assert_eq!(steal.accessed_card(), Some(next));
        assert_eq!(steal.actions(), [Encounter(Choice::Leave)]);
        assert_eq!(steal.runner.credits, 0);
    }
}

#[test]
fn a_prediction_competes_with_edward_on_the_first_access_and_never_moves_to_the_second() {
    let mut g = table();
    g.runner.identity.id = id("edward_kim_humanitys_hammer").unwrap();
    let edward = g.runner.identity.uid;
    let key = install(&mut g, "rng_key");
    // Both operations match the chosen number. A leaked prediction
    // would reveal and pay out on the second Hedge Fund.
    let first = g.corp.deck[0].uid;
    let next = g.corp.deck[1].uid;
    g.turn_effects.central_extra_access = 1;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Success);
    let before = g.runner.credits;
    g.apply(Action::Runner(crate::runner::Choice::Amount(5)))
        .unwrap();
    pass(&mut g, Window::Access);
    let order = |uid| Action::Runner(crate::runner::Choice::Order(uid));
    let choices = g.actions();
    assert_eq!(choices.len(), 2);
    assert!(choices.contains(&order(key)) && choices.contains(&order(edward)));
    assert_eq!(g.accessed_card(), Some(first));
    assert!(g.revealed.is_empty());

    for mut fork in [restore(&g), g] {
        let mut trash = restore(&fork);
        trash.apply(order(edward)).unwrap();
        assert!(trash.revealed.is_empty());
        assert_eq!(trash.runner.credits, before);

        fork.apply(order(key)).unwrap();
        assert_eq!(fork.revealed, [id("hedge_fund").unwrap()]);
        assert_eq!(fork.accessed_card(), Some(first));
        assert!(fork.corp.discard.is_empty());
        let mut reward = restore(&fork);
        reward.apply(Action::Answer(true)).unwrap();
        assert_eq!(reward.runner.credits, before + 3);
        for game in [trash, reward] {
            assert_eq!(game.corp.discard.len(), 1);
            assert_eq!(game.corp.discard[0].uid, first);
            assert!(active(&game).unwrap().run_effects().predictions.is_empty());
            assert_eq!(game.accessed_card(), Some(next));
            assert_eq!(game.actions(), [Encounter(Choice::Leave)]);
        }
    }
}

#[test]
fn hosting_the_horde_target_does_not_trash_the_next_access() {
    let mut g = table();
    g.runner.identity.id = id("reboot_the_horde_defiant_disenfrancistos").unwrap();
    g.runner.identity.power = 4;
    let horde = g.runner.identity.uid;
    let critic = install(&mut g, "film_critic");
    let first = g.corp.deck[0].uid;
    g.corp.deck[0].id = id("project_atlas").unwrap();
    let next = g.corp.deck[1].uid;
    g.turn_effects.central_extra_access = 1;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let order = |uid| Action::Runner(crate::runner::Choice::Order(uid));
    assert_eq!(g.actions().len(), 2);
    assert!(g.actions().contains(&order(critic)) && g.actions().contains(&order(horde)));
    let mut trash = restore(&g);
    trash.apply(order(horde)).unwrap();
    assert_eq!(trash.corp.discard[0].uid, first);
    g.apply(order(critic)).unwrap();
    let mut host = restore(&g);
    host.apply(Action::Answer(true)).unwrap();
    assert_eq!(host.piece(first).unwrap().host, Some(critic));
    assert!(host.corp.discard.is_empty());
    for fork in [host, trash] {
        assert_eq!(fork.accessed_card(), Some(next));
        assert_eq!(fork.runner.identity.power, 5);
        assert!(
            active(&fork)
                .unwrap()
                .run_effects()
                .trash_next_access
                .is_none()
        );
    }
}

#[test]
fn a_steal_waiver_waives_prices_but_cannot_bypass_the_run_lock() {
    let mut g = table();
    let print = id("bellona").unwrap();
    g.corp.deck[0].id = print;
    let first = g.corp.deck[0].uid;
    let second = g.corp.deck[1].uid;
    g.turn_effects.central_extra_access = 1;
    g.runner.credits = 0;
    g.runner.hand[0].id = id("whistleblower").unwrap();
    let tool = crate::Source::from(&g.runner.hand[0]);
    g.apply(Action::Run("rd".into())).unwrap();
    current(&mut g)
        .unwrap()
        .run_effects_mut()
        .free_steals
        .push((print, tool));
    for locked in [false, true] {
        let mut fork = restore(&g);
        current(&mut fork).unwrap().run_effects_mut().locked = locked;
        pass(&mut fork, Window::Access);
        assert!(active(&fork).unwrap().run_effects().free_steals.is_empty());
        if locked {
            assert_eq!(fork.accessed_card(), Some(first));
            assert_eq!(fork.actions(), [Encounter(Choice::Leave)]);
            assert!(fork.steal_shortfall(print).is_none());
            fork.apply(Encounter(Choice::Leave)).unwrap();
        }
        let fork = restore(&fork);
        assert_eq!(fork.accessed_card(), Some(second));
        assert_eq!(fork.runner.credits, 0);
        assert_eq!(fork.runner.scored.iter().any(|p| p.uid == first), !locked);
        let prior = active(&fork)
            .unwrap()
            .breach
            .prior_access
            .as_deref()
            .unwrap();
        assert_eq!(prior.paid, 0);
        assert_eq!(matches!(prior.result, AccessResult::Stolen), !locked);
        assert_eq!(matches!(prior.result, AccessResult::Blocked(_)), locked);
    }
}
