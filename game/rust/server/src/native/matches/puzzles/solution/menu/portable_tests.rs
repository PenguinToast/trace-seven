//! Independent expectations for the destination and price, then dispatch
//! through the normal puzzle interpreter against the current menu.
mod bids;
mod commitments;
mod fixed;
mod grants;
mod holdings;
use super::{
    Action, ManualMatch, Menu, RunChoice,
    Side::{Corp, Runner},
    Step,
};
use crate::native::matches::selective::restore;
use serde_json::{Value, json};

fn reach(mut game: ManualMatch, available: impl Fn(&Action) -> bool) -> ManualMatch {
    for _ in 0..32 {
        let side = game.trusted_game().side;
        let actions = game.menu(side);
        if actions.iter().any(&available) {
            return game;
        }
        let i = actions
            .iter()
            .position(|a| matches!(a, Action::Run(site) if site == "rd"))
            .or_else(|| {
                actions.iter().position(|a| {
                    matches!(a, Action::Continue | Action::Encounter(RunChoice::Done))
                })
            })
            .unwrap_or_else(|| panic!("unexpected decision {actions:?}"));
        game.apply(side, game.revision(), i).unwrap();
    }
    panic!("failed to reach decision")
}

fn studio(id: &str, second: bool) -> ManualMatch {
    let game = ManualMatch::from_puzzle(&json!({
        "id":id,"target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","hand":["hostile_takeover"],"deck":["hedge_fund"],"credits":10},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[
            {"id":"remote1","root":[{"id":"full_immersion_recstudio","rezzed":true}]},
            {"id":"remote2","root":[{"id":"full_immersion_recstudio","rezzed":second}]}
        ]
    })).unwrap();
    reach(
        game,
        |a| matches!(a,Action::Install {server:Some(key),..} if key.starts_with("host/")),
    )
}

fn access(id: &str, rig: Value, locked: bool) -> ManualMatch {
    // Spending a click to run and losing one to Vertigo leaves no clicks
    // when passing the ice. Carnivore can still pay its discard cost.
    let mut p = json!({
        "id":id,"target":{"kind":"points"},"side":"runner","clicks":2,
        "corp":{"identity":"the_syndicate_profit_over_principle","deck":["marilyn_campaign","hedge_fund"],"credits":5},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["diesel","sure_gamble","cleaver"],"deck":["sure_gamble"]},
        "rig":rig
    });
    if locked {
        p["servers"] = json!([{"id":"rd","ice":[{"id":"vertigo","rezzed":true}]}]);
    }
    reach(ManualMatch::from_puzzle(&p).unwrap(), |a| {
        *a == Action::Encounter(RunChoice::Leave)
    })
}

fn read(wire: Value) -> Step {
    serde_json::from_value(wire).unwrap()
}

fn record(game: &ManualMatch, accept: impl Fn(&Action) -> bool) -> Value {
    let menu = Menu::new(game, game.trusted_game().side).unwrap();
    let index = menu.actions().iter().position(accept).unwrap();
    let key = &menu.offer_keys()[index];
    let step = menu.record(menu.key_index(key).unwrap()).unwrap();
    let wire = json!(step);
    assert_eq!(
        read(wire.clone()).selection(game).unwrap().action(),
        &menu.actions()[index]
    );
    assert!(!wire.to_string().contains(key));
    wire
}

fn review(game: &ManualMatch, i: usize, cards: Value) -> Step {
    let menu = Menu::new(game, game.trusted_game().side).unwrap();
    let mut wire = json!(menu.record(i).unwrap());
    wire["bundle"] = json!({"trashInstalled":cards});
    let mut step = read(wire);
    menu.bind_subject(&mut step, i).unwrap();
    assert!(step.variant.is_some());
    step
}

#[test]
fn the_same_base_ice_price_can_waive_a_tax_only_after_the_last_layer_goes() {
    let position = |ice, rig| {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","hand":["ice_wall"],"deck":["hedge_fund"],"credits":5},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "servers":[{"id":"hq","ice":ice}],"rig":rig
        })).unwrap();
        reach(
            game,
            |a| matches!(a,Action::Install {server:Some(s),cost:2,..} if s=="hq"),
        )
    };
    let two = position(json!(["ping", "maskirovka"]), json!([]));
    let taxed = position(json!(["ping"]), json!(["network_exchange"]));
    for (game, changed, price) in [(&two, &taxed, 1), (&taxed, &two, 0)] {
        let i = game
            .menu(Corp)
            .iter()
            .position(|a| {
                matches!(a,
                    Action::Install {server:Some(s),cost:2,..} if s=="hq"
                )
            })
            .unwrap();
        let step = review(game, i, json!([{"slot":"hq.ice.1","id":"ping"}]));
        assert_eq!(step.credits, Some(2));
        assert!(step.selection(changed).is_err());
        let mut unbound = json!(step);
        unbound.as_object_mut().unwrap().remove("variant");
        assert!(read(unbound).selection(changed).is_ok());
        let mut m = restore(game);
        m.set_manual_funding([true; 2]);
        let direct = Menu::new(&m, Corp).unwrap().record(i).unwrap();
        let plain = direct.selection(&m).unwrap();
        let reviewed = step.selection(&m).unwrap();
        m.set_manual_funding([false; 2]);
        assert!(plain.index(&m).is_err());
        assert_eq!(reviewed.index(&m).is_ok(), price == 0);
        let choice = step.selection(&m).unwrap();
        let replay =
            super::super::played_move(&m, &m.view(Corp).unwrap(), &json!(step), &choice).unwrap();
        assert_eq!(replay["credits"], price);
        assert!(replay.get("variant").is_none());
        choice.apply(&mut m, Corp).unwrap();
        let g = m.trusted_game();
        assert_eq!(g.corp.credits, 5 - price);
        assert_eq!(g.corp.discard[0].id.name(), "ping");
        assert_eq!(
            g.server("hq").unwrap().ice.last().unwrap().id.name(),
            "ice_wall"
        );
    }
}

#[test]
fn a_program_review_commits_the_price_of_the_entire_list_only_at_confirmation() {
    use trace7_live::manual::RunnerChoice;
    let position = |rig| {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","deck":["hedge_fund"],"credits":5},
            "runner":{"identity":"the_catalyst_convention_breaker","hand":["rezeki"],"credits":5},
            "rig":rig
        })).unwrap();
        let offered = |a: &Action| matches!(a, Action::Install { server: None, .. });
        let mut game = reach(game, offered);
        let i = game.menu(Runner).iter().position(offered).unwrap();
        game.apply_review(Runner, game.revision(), i, None).unwrap();
        game
    };
    let full = position(json!(["cleaver", "unity", "unity"]));
    let discount = position(json!(["cleaver", "unity", "unity", "dzmz_optimizer"]));
    for (game, changed, price) in [(&full, &discount, 2), (&discount, &full, 1)] {
        let first = game.trusted_game().rig[0].uid;
        let i = game
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::Runner(RunnerChoice::Replace(first)))
            .unwrap();
        let menu = Menu::new(game, Runner).unwrap();
        let partial = menu.record(i).unwrap();
        assert!(partial.selection(changed).is_ok());
        let step = review(
            game,
            i,
            json!([{"slot":"rig.1","id":"cleaver"},{"slot":"rig.3","id":"unity"}]),
        );
        assert!(step.selection(changed).is_err());
        let mut m = restore(game);
        step.selection(&m).unwrap().apply(&mut m, Runner).unwrap();
        let g = m.trusted_game();
        assert_eq!(g.runner.credits, 5 - price);
        assert_eq!(g.runner.discard.len(), 2);
        assert_eq!(g.rig[0].uid, game.trusted_game().rig[1].uid);
        assert_eq!(g.rig.last().unwrap().id.name(), "rezeki");
    }
}

#[test]
fn a_redirected_central_pick_names_the_breached_pile_but_old_lines_name_the_attack() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","deck":["marilyn_campaign"],"credits":5},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "rig":["eru_ayase_pessoa"],"servers":[{"id":"rd","root":["flagship"]}]
    })).unwrap();
    let start = Action::Ability {
        uid: game.trusted_game().rig[0].uid,
        index: 0,
    };
    let mut game = reach(game, |a| a == &start);
    let i = game.menu(Runner).iter().position(|a| a == &start).unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    let central = Action::Encounter(RunChoice::Central);
    let game = reach(game, |a| a == &central);
    let menu = Menu::new(&game, Runner).unwrap();
    let i = menu.actions().iter().position(|a| a == &central).unwrap();
    let wire = json!({"actor":"runner","kind":"choice","purpose":"access","server":"archives"});
    let legacy = read(wire.clone());
    let choice = legacy.selection(&game).unwrap();
    let view = game.view(Runner).unwrap();
    let replay = super::super::played_move(&game, &view, &wire, &choice).unwrap();
    assert_eq!(
        replay,
        json!({"actor":"runner","kind":"choice","purpose":"access","server":"rd"})
    );
    let mut step = read(replay);
    step.variant = Some(menu.subject(&step, i).unwrap());
    assert_eq!(record(&game, |a| a == &central), json!(step));
    let mut stale = read(wire);
    stale.variant = step.variant.clone();
    assert!(stale.selection(&game).is_err());
    let mut m = restore(&game);
    step.selection(&m).unwrap().apply(&mut m, Runner).unwrap();
    let g = m.trusted_game();
    assert_eq!(g.run.as_ref().unwrap().server, "archives");
    assert_eq!(g.accessed_card(), Some(g.corp.deck[0].uid));
}

#[test]
fn the_destination_names_one_rezzed_host_even_after_reopening_or_changing_handles() {
    let first = studio("original", true);
    let other = studio("quoted", true);
    let host = |game: &ManualMatch| {
        let g = game.trusted_game();
        format!("host/{}", g.handle(&g.server("remote2").unwrap().root[0]))
    };
    let old = host(&first);
    assert_ne!(old, host(&other));
    let action = json!({"actor":"corp","kind":"install","card":{"id":"hostile_takeover"},
        "host":{"id":"full_immersion_recstudio","uid":"remote2.root.1"},"credits":0});
    let mut legacy = action.clone();
    legacy.as_object_mut().unwrap().remove("host");
    legacy["server"] = json!(old);
    let legacy = read(legacy);
    assert!(legacy.selection(&first).is_ok());
    assert!(legacy.selection(&other).is_err());
    let plan = read(action.clone());
    assert!(plan.selection(&studio("quoted", false)).is_err());
    for mut game in [first, restore(&other)] {
        let script = record(
            &game,
            |a| matches!(a, Action::Install {server:Some(key),..} if *key==host(&game)),
        );
        assert_eq!(script, action);
        let replay = super::super::played_move(
            &game,
            &game.view(Corp).unwrap(),
            &script,
            &plan.selection(&game).unwrap(),
        )
        .unwrap();
        assert_eq!(replay["host"], json!({"id":"full_immersion_recstudio"}));
        assert_eq!(replay["card"], json!({"id":"hostile_takeover"}));
        assert!(replay.get("server").is_none());
        let mut wrong = action.clone();
        wrong["credits"] = json!(1);
        assert!(read(wrong).selection(&game).is_err());
        let mut both = action.clone();
        both["server"] = json!(host(&game));
        assert!(read(both).selection(&game).is_err());
        let choice = plan.selection(&game).unwrap();
        let g = game.trusted_game();
        let expected = g.server("remote2").unwrap().root[0].uid;
        let incoming = g.corp.hand[0].uid;
        assert!(
            matches!(choice.action(),Action::Install {server:Some(key),..} if *key==host(&game))
        );
        choice.apply(&mut game, Corp).unwrap();
        let g = game.trusted_game();
        assert_eq!(g.piece(incoming).unwrap().host, Some(expected));
        assert_eq!(g.corp.credits, 10);
    }
}

#[test]
fn a_host_pick_and_its_decline_cannot_accept_a_different_install_price() {
    use trace7_live::manual::RunnerChoice;
    let install = |rig| {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","deck":["hedge_fund"],"credits":5},
            "runner":{"identity":"the_catalyst_convention_breaker","hand":["cleaver"],"credits":5},
            "rig":rig
        })).unwrap();
        let offered = |a: &Action| matches!(a, Action::Install { server: None, .. });
        let mut game = reach(game, offered);
        let i = game.menu(Runner).iter().position(offered).unwrap();
        game.apply(Runner, game.revision(), i).unwrap();
        game
    };
    let full = install(json!(["omni_drive"]));
    let discount = install(json!(["omni_drive", "dzmz_optimizer"]));
    let menu = Menu::new(&discount, Runner).unwrap();
    assert_eq!(menu.actions().len(), 2);
    for (i, action) in menu.actions().iter().enumerate() {
        let hosted = matches!(action, Action::Runner(RunnerChoice::Host(_)));
        assert!(hosted || *action == Action::Runner(RunnerChoice::Decline));
        let step = menu.record(i).unwrap();
        assert!(step.variant.is_some());
        assert!(step.selection(&full).is_err());
        let mut m = restore(&discount);
        read(json!(step))
            .selection(&m)
            .unwrap()
            .apply(&mut m, Runner)
            .unwrap();
        let g = m.trusted_game();
        let child = g.rig.iter().find(|p| p.id.name() == "cleaver").unwrap();
        assert_eq!(child.host, hosted.then_some(g.rig[0].uid));
        assert_eq!(g.runner.credits, 3);
    }
}

#[test]
fn older_access_lines_still_find_their_original_tools() {
    // The first recorder used a generic selection of the accessed print.
    // Existing collision selectors distinguish the actual tool from Leave
    // and, where available, the basic trash.
    let slums = access("quoted", json!(["salsette_slums", "cupellation"]), false);
    let carnivore = access("quoted", json!(["carnivore"]), true);
    for game in [&slums, &carnivore] {
        let menu = Menu::new(game, Runner).unwrap();
        let i = menu
            .actions()
            .iter()
            .position(|a| {
                matches!(
                    a,
                    Action::Encounter(
                        RunChoice::RemoveAccess { .. } | RunChoice::TrashWithGrip { .. }
                    )
                )
            })
            .unwrap();
        let mut old = read(json!({"actor":"runner","kind":"select",
            "source":{"id":"marilyn_campaign"},"targets":[{"id":"marilyn_campaign"}]}));
        assert!(old.selection(game).is_err());
        old.variant = Some(menu.offer_variant(&old, i).unwrap());
        assert_eq!(
            read(json!(old)).selection(game).unwrap().action(),
            &menu.actions()[i]
        );
    }
    let old = read(json!({"actor":"runner","kind":"ability","credits":1,
        "source":{"id":"cupellation"},"target":{"id":"marilyn_campaign"}}));
    assert!(matches!(
        old.selection(&slums).unwrap().action(),
        Action::Encounter(RunChoice::HostAccess { .. })
    ));
}

#[test]
fn removal_and_hosting_bind_the_tool_target_operation_and_quoted_debit() {
    let game = access("quoted", json!(["salsette_slums", "cupellation"]), false);
    for (tool, slot, mode, price) in [
        ("salsette_slums", "rig.1", "remove-access", 3),
        ("cupellation", "rig.2", "host", 1),
    ] {
        let wire = json!({"actor":"runner","kind":"ability","source":{"id":tool,"uid":slot},
            "target":{"id":"marilyn_campaign"},"mode":mode,"credits":price});
        for (field, wrong) in [
            ("mode", json!("discard-only")),
            ("source", json!({"id":tool,"uid":"rig.3"})),
            ("target", json!({"id":"hedge_fund"})),
            ("credits", json!(price - 1)),
        ] {
            let mut stale = wire.clone();
            stale[field] = wrong;
            assert!(read(stale).selection(&game).is_err());
        }
        let mut m = restore(&game);
        let choice = read(wire).selection(&m).unwrap();
        let script = record(&m, |a| a == choice.action());
        assert_eq!(
            script,
            json!({"actor":"runner","kind":"ability","source":{"id":tool,"uid":slot},
            "target":{"id":"marilyn_campaign"},"mode":mode,"credits":price})
        );
        let replay =
            super::super::played_move(&m, &m.view(Runner).unwrap(), &script, &choice).unwrap();
        assert_eq!(replay["source"], json!({"id":tool}));
        assert_eq!(replay["target"], json!({"id":"marilyn_campaign"}));
        assert_eq!(replay["mode"], mode);
        assert_eq!(replay["credits"], price);
        let target = m.trusted_game().accessed_card().unwrap();
        let host = m.trusted_game().rig[1].uid;
        choice.apply(&mut m, Runner).unwrap();
        let g = m.trusted_game();
        assert_eq!(g.runner.credits, 5 - price);
        assert!(g.corp.discard.is_empty());
        if mode == "host" {
            assert_eq!(g.piece(target).unwrap().host, Some(host));
        } else {
            assert!(g.corp.removed.iter().any(|p| p.uid == target));
        }
    }
}

#[test]
fn a_discard_only_activation_cannot_turn_into_a_trash_with_the_same_tool() {
    let locked = access("quoted", json!(["carnivore"]), true);
    let free = access("quoted", json!(["carnivore"]), false);
    let mut wire = json!({"actor":"runner","kind":"ability","mode":"discard-only",
        "source":{"id":"carnivore","uid":"rig.1"},"target":{"id":"marilyn_campaign"},
        "accessCost":{"kind":"discardOnly","count":2}});
    let selected = read(wire.clone());
    let tool = |a: &Action| matches!(a, Action::Encounter(RunChoice::TrashWithGrip { .. }));
    assert_eq!(record(&locked, tool), wire);
    let ordinary = record(&free, tool);
    assert_eq!(ordinary["kind"], "trash");
    assert_eq!(
        ordinary["accessCost"],
        json!({"kind":"grip","count":2,"returned":0})
    );
    assert!(read(ordinary).selection(&locked).is_err());
    assert!(selected.selection(&free).is_err());
    wire["accessCost"]["count"] = json!(1);
    assert!(read(wire).selection(&locked).is_err());
    assert!(
        Menu::new(&locked, Runner)
            .unwrap()
            .index(&selected)
            .is_some()
    );
    let mut m = restore(&locked);
    let target = m.trusted_game().accessed_card().unwrap();
    selected
        .selection(&m)
        .unwrap()
        .apply(&mut m, Runner)
        .unwrap();
    for _ in 0..2 {
        let i = m
            .menu(Runner)
            .iter()
            .position(|a| matches!(a, Action::Select(_)))
            .unwrap();
        m.apply(Runner, m.revision(), i).unwrap();
    }
    let g = m.trusted_game();
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.runner.credits, 5);
    assert!(g.corp.deck.iter().any(|p| p.uid == target));
    assert!(g.corp.discard.is_empty());
}

#[test]
fn card_prices_bind_the_zone_and_count_while_old_selectors_keep_their_original_bytes() {
    // Frozen access/v1 selectors from the previous recorder. Its localizable
    // labels are inputs only for reading those existing commands.
    for (print, cost, label, old, changed) in [
        (
            "sds_drone_deployment",
            json!({"kind":"trashInstalledProgram"}),
            "trash 1 installed program",
            "8ad7c0d9d3560c1820bd78f4c1fba485",
            json!({"kind":"trashGrip"}),
        ),
        (
            "reboot_mindmap_optimization",
            json!({"kind":"trashGrip"}),
            "Trash a card from the grip",
            "d208d434dc38b1aa00ca3b8058cb3719",
            json!({"kind":"trashInstalledProgram"}),
        ),
        (
            "degree_mill",
            json!({"kind":"shuffleInstalled","count":2}),
            "Shuffle 2 installed cards into the stack",
            "fc7104615d5ec83618248daccc956a86",
            json!({"kind":"shuffleInstalled","count":1}),
        ),
    ] {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","deck":[print],"credits":0},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["diesel","sure_gamble"]},
            "rig":["mimic","akamatsu_mem_chip"],
            "servers":[{"id":"rd","root":[{"id":"daniela_jorge_inacio","rezzed":false}]}]
        })).unwrap();
        let central = Action::Encounter(RunChoice::Central);
        let mut game = reach(game, |a| a == &central);
        let i = game
            .menu(Runner)
            .iter()
            .position(|a| a == &central)
            .unwrap();
        game.apply(Runner, game.revision(), i).unwrap();
        let steal = Action::Encounter(RunChoice::Steal);
        let game = reach(game, |a| a == &steal);
        let current = record(&game, |a| a == &steal);
        assert_eq!(current["accessCost"]["requirement"], cost);
        assert!(!current.to_string().contains(label));
        let mut legacy = current.clone();
        legacy["accessCost"]["requirement"] = json!({"key":label});
        legacy["variant"] = json!(old);
        for command in [&legacy, &current] {
            let reopened = restore(&game);
            let choice = read(command.clone()).selection(&reopened).unwrap();
            assert_eq!(choice.action(), &steal);
            let replay = super::super::played_move(
                &reopened,
                &reopened.view(Runner).unwrap(),
                command,
                &choice,
            )
            .unwrap();
            assert_eq!(replay["accessCost"]["requirement"], json!({"key":label}));
        }
        let mut mixed = current.clone();
        mixed["accessCost"]["requirement"]["key"] = json!(label);
        assert!(serde_json::from_value::<Step>(mixed).is_err());
        let mut stale = current;
        stale["accessCost"]["requirement"] = changed;
        assert!(read(stale.clone()).selection(&game).is_err());
        stale.as_object_mut().unwrap().remove("variant");
        assert!(read(stale).selection(&game).is_err());
        legacy["accessCost"]["requirement"] = json!({"key":"future translation"});
        assert!(serde_json::from_value::<Step>(legacy).is_err());
    }
}

#[test]
fn adding_or_losing_an_extra_cost_expires_a_steal_even_with_the_same_credit_total() {
    let position = |rezzed| {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","deck":["melies_city_luxury_line"],"credits":0},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                      "hand":["diesel","sure_gamble","cleaver"]},
            "servers":[{"id":"rd","root":[{"id":"daniela_jorge_inacio","rezzed":rezzed}]}]
        })).unwrap();
        let central = Action::Encounter(RunChoice::Central);
        let mut game = reach(game, |a| a == &central);
        let i = game
            .menu(Runner)
            .iter()
            .position(|a| a == &central)
            .unwrap();
        game.apply(Runner, game.revision(), i).unwrap();
        reach(game, |a| *a == Action::Encounter(RunChoice::Steal))
    };
    let clean = position(false);
    let taxed = position(true);
    for (game, changed, returned) in [(&clean, &taxed, 0), (&taxed, &clean, 2)] {
        let wire = record(game, |a| *a == Action::Encounter(RunChoice::Steal));
        assert_eq!(wire["card"], json!({"id":"melies_city_luxury_line"}));
        assert_eq!(wire["clicks"], 1);
        assert_eq!(wire["credits"], 0);
        if returned == 0 {
            assert!(wire.get("accessCost").is_none());
        } else {
            assert_eq!(
                wire["accessCost"],
                json!({"kind":"steal","net":0,"returned":2})
            );
        }
        let step = read(wire);
        assert!(step.selection(changed).is_err());
        let mut m = restore(game);
        let before = m.trusted_game().runner.clicks;
        step.selection(&m).unwrap().apply(&mut m, Runner).unwrap();
        let g = m.trusted_game();
        assert_eq!(g.runner.clicks, before - 1);
        assert_eq!(g.runner.hand.len(), 3 - returned);
        assert_eq!(g.runner.scored.len(), 1);
    }
}
