use super::*;
use crate::view::view;
use serde_json::json;

fn multi_access(credits: i16, extra: u16) -> Game {
    let mut g = table();
    g.runner.credits = credits;
    for p in &mut g.corp.deck[..2] {
        p.id = id("bellona").unwrap();
    }
    g.central_extra_access = extra;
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
            assert!(!g.added_archives);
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
        assert!(g.installed().any(|p| p.uid == target && p.rezzed));
        assert!(!g.added_archives);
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
            assert_eq!(fork.added_archives, !shuffle);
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
            let prior = active(&fork).unwrap().prior_access.as_ref().unwrap();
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
    let before = g.run.as_ref().unwrap().index;
    g.apply(pick.clone()).unwrap();
    assert_eq!(g.run.as_ref().unwrap().index, before + 1);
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
            assert_eq!(g.runner_state.central_access_trash, None);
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
