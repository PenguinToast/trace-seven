use crate::{
    Side::{Corp, Runner},
    test_support::{install, restore, table},
};
use serde_json::{Value, json};

#[test]
fn an_extra_runner_turn_expires_its_predecessors_facts_before_passing_the_result() {
    let mut g = table();
    g.runner_state.last_corp_score = true;
    g.this_turn.stole = true;
    g.this_turn.stolen_points = 2;
    g.this_turn.ran.push("rd".into());
    g.this_turn.successful.push("rd".into());
    g.runner_state.this_turn.encounter_count = 2;
    g.runner_state.this_turn.mark = Some("rd".into());
    g.runner_state.turn_effects.runs_blocked = true;
    g.turn_effects.central_extra_access = 1;
    g.runner_state.prevent_damage = true;
    g.begin_turn(Runner).unwrap();
    let mut g = restore(&g);
    assert!(g.runner_state.last_corp_score);
    assert!(!g.runner_state.prevent_damage);
    assert!(!g.runner_state.turn_effects.runs_blocked);
    assert!(g.runner_state.this_turn.mark.is_none());
    assert_eq!(g.runner_state.this_turn.encounter_count, 0);
    assert_eq!(g.turn_effects.central_extra_access, 0);
    assert!(!g.this_turn.stole);
    assert!(g.this_turn.ran.is_empty());
    g.this_turn.ran.push("hq".into());
    g.this_turn.trashed_corp = true;
    g.runner_state.prevent_damage = true;
    g.begin_turn(Corp).unwrap();
    let mut g = restore(&g);
    assert!(g.runner_state.prevent_damage);
    assert!(g.last_runner.ran());
    assert!(!g.last_runner.succeeded());
    assert!(g.last_runner.trashed_corp && g.last_runner.interfered());
    assert!(!g.last_runner.stole);
    assert_eq!(g.last_runner.stolen_points, 0);
    assert!(!g.this_turn.trashed_corp);
    g.begin_turn(Runner).unwrap();
    assert!(!g.runner_state.last_corp_score);
    assert!(!g.runner_state.prevent_damage);
}

#[test]
fn historical_turn_summaries_preserve_facts_without_guessing_a_server() {
    let g = table();
    let mut old = serde_json::to_value(&g).unwrap();
    old["successful_last_turn"] = Value::Bool(true);
    old["interference_last_turn"] = Value::Bool(true);
    old["runner_state"]["encountered"] = Value::Bool(true);
    let mut restored: crate::Game = serde_json::from_value(old).unwrap();
    assert!(restored.last_runner.ran() && restored.last_runner.succeeded());
    assert!(restored.last_runner.successful.servers().is_empty());
    assert!(restored.last_runner.trashed_corp);
    assert!(!restored.last_runner.stole);
    assert_eq!(restored.runner_state.this_turn.encounter_count, 1);
    restored.runner_state.this_turn.encounter_count = 3;
    restored.runner_state.turn_effects.runs_blocked = true;
    restored.this_turn.stole = true;
    restored.last_runner.trashed_corp = false;
    restored.last_runner.stole = true;
    let save = serde_json::to_value(&restored).unwrap();
    assert_eq!(save["stolen_this_turn"], true);
    assert_eq!(save["stolen_last_turn"], true);
    assert_eq!(save["interference_last_turn"], true);
    assert!(save.get("trashed_corp_last_turn").is_none());
    assert_eq!(save["successful_last_turn"], true);
    assert_eq!(save["ran_last_turn"], true);
    assert_eq!(save["runner_state"]["encounter_count"], 3);
    assert_eq!(save["runner_state"]["encountered"], true);
    assert_eq!(save["runner_state"]["runs_blocked"], true);
    let game: crate::Game = serde_json::from_value(save).unwrap();
    assert_eq!(game.last_runner, restored.last_runner);
    assert!(!game.last_runner.trashed_corp);
    assert!(game.runner_state.turn_effects.runs_blocked);
    assert_eq!(game.runner_state.this_turn.encounter_count, 3);
    assert_eq!(game.this_turn.stolen_points, 0);
    assert!(game.this_turn.stole);
}

fn opening(active: crate::Side, flags: Value) -> crate::Game {
    let input = json!({
        "id":"turn", "target":{"kind":"points","count":7},
        "side":active.name(), "clicks":3,"turns":3,"flags":flags,
        "corp":{"identity":"weyland_consortium_built_to_last","credits":25,
            "hand":["active_policing","riot_suppression","hedge_fund"],"deck":["ice_wall","hedge_fund"]},
        "runner":{"identity":"chaos_theory_wunderkind","credits":15,
            "hand":["scrubbed","sure_gamble"],"deck":["diesel"]},
        "servers":[{"id":"hq","ice":[{"id":"enigma","rezzed":true}]}]
    });
    serde_json::from_value::<crate::puzzle::Position>(input)
        .unwrap()
        .open()
        .unwrap()
}

fn reopen(game: &crate::Game) -> crate::Game {
    let mut saved: crate::Game =
        serde_json::from_slice(&serde_json::to_vec(game).unwrap()).unwrap();
    saved.bind("puzzle/turn", ["puzzle"; 2]).unwrap();
    assert_eq!(saved.actions(), game.actions());
    saved
}

#[test]
fn last_trash_and_last_steal_share_only_the_interference_condition() {
    use crate::Action;
    for (flags, trash, either) in [
        (json!({}), false, false),
        (json!({"lastTrash":1}), true, true),
        (json!({"lastSteal":1}), false, true),
        (json!({"lastSteal":1,"lastTrash":1}), true, true),
    ] {
        let mut game = opening(Corp, flags);
        for _ in 0..2 {
            if game.phase == crate::Phase::Response {
                game.apply(Action::Continue).unwrap();
            }
        }
        assert_eq!(game.phase, crate::Phase::Action);
        for game in [&game, &reopen(&game)] {
            let playable = |id: &str| {
                let card = game.corp.hand.iter().find(|c| c.id.name() == id).unwrap();
                game.actions()
                    .into_iter()
                    .any(|a| matches!(a,Action::Play{uid,..} if uid==card.uid))
            };
            assert_eq!(playable("active_policing"), either);
            assert_eq!(playable("riot_suppression"), trash);
            assert_eq!(game.corp.credits, 25);
        }
    }
}

#[test]
fn the_turns_first_encounter_can_precede_the_current_or_the_puzzle() {
    use crate::Action;
    for (flags, strength) in [
        (json!({}), 0),
        (json!({"encounters":1}), 2),
        (json!({"breakOuter":1}), 2),
        (json!({"brokeWeakIce":1}), 2),
    ] {
        let mut game = opening(Runner, flags);
        let source = game.runner.hand[0].uid;
        let ice = game.server("hq").unwrap().ice[0].uid;
        let mut played = false;
        for _ in 0..18 {
            if game.window() == Some("encounter-ice") {
                break;
            }
            let menu = game.actions();
            let run = Action::Run("hq".into());
            let action = if let Some(action) = menu
                .iter()
                .find(|a| matches!(a,Action::Play{uid,..} if *uid==source))
            {
                played = true;
                action.clone()
            } else if menu.contains(&run) {
                run
            } else {
                Action::Continue
            };
            game.apply(action).unwrap();
            if played && game.run.is_none() {
                game = reopen(&game)
            }
        }
        assert!(played);
        assert_eq!(game.window(), Some("encounter-ice"));
        for g in [&game, &reopen(&game)] {
            assert_eq!(crate::run::strength(g, ice), Some(strength));
        }
    }
}

#[test]
fn a_run_and_a_basic_run_pay_different_current_tolls() {
    for (flags, toll) in [(json!({"ran:hq":1}), 1), (json!({"action:run":1}), 0)] {
        let mut game = opening(Runner, flags);
        let mut current = game.corp.deck.pop().unwrap();
        current.id = crate::id("enhanced_login_protocol").unwrap();
        let source = current.uid;
        game.corp.resolving.push(current);
        game.announce_current(Corp, source, false).unwrap();
        for g in [&game, &reopen(&game)] {
            assert_eq!(g.this_turn.ran.len(), 1);
            assert_eq!(
                crate::run::fees::basic(g, g.server("hq").unwrap()).clicks,
                toll
            );
        }
    }
}

#[test]
fn a_previous_access_trash_uses_the_bonus_even_when_no_card_was_named() {
    for (flags, bonus) in [
        (json!({"runnerTrash":1}), true),
        (json!({"accessTrash":1}), false),
    ] {
        let mut game = opening(Runner, flags);
        game.runner.identity.id = crate::id("rene_loup_arcemont_party_animal").unwrap();
        let target = game.corp.hand[0].uid;
        for mut game in [game.clone(), reopen(&game)] {
            assert!(game.this_turn.trashed_corp);
            assert_eq!(
                crate::runner::access_trash(&mut game, target, true).is_empty(),
                !bonus
            );
            assert!(crate::runner::access_trash(&mut game, target, true).is_empty());
        }
    }
}

#[test]
fn closing_turn_occurrences_survive_the_last_decision_and_expire_at_handoff() {
    use crate::{Action, Phase};
    let mut g = table();
    let tracker = install(&mut g, "tracker");
    let fencer = install(&mut g, "fencer_fueno");
    g.piece_mut(fencer).unwrap().credits = 3;
    let ice = install(&mut g, "ice_wall");
    g.runner_state
        .turn_effects
        .run_targets
        .push((tracker, "rd".into()));
    g.runner_state.this_turn.installed_program = Some(g.serial);
    g.runner_state.this_turn.rezzed_ice.record(ice);
    g.phase = Phase::End;
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    for mut closing in [g.clone(), restore(&g)] {
        assert!(closing.actions().contains(&Action::Answer(true)));
        assert_eq!(closing.selected_site(tracker), Some("rd"));
        assert_eq!(
            closing.runner_state.this_turn.installed_program,
            Some(g.serial)
        );
        assert_eq!(closing.runner_state.this_turn.rezzed_ice.known(), [ice]);
        let wallet = closing.runner.credits;
        closing.apply(Action::Answer(true)).unwrap();
        assert_eq!(closing.runner.credits, wallet - 1);
        assert_eq!(closing.active, Corp);
        assert_eq!(closing.selected_site(tracker), None);
        assert_eq!(closing.runner_state.this_turn.installed_program, None);
        assert!(!closing.runner_state.this_turn.rezzed_ice.any());
    }
}

#[test]
fn first_rez_pricing_remembers_a_lost_ice_without_making_a_target() {
    use crate::Action;
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let other = install(&mut g, "ice_wall");
    let source = install(&mut g, "rubicon_switch");
    install(&mut g, "watchdog");
    g.runner.tags = 1;
    g.piece_mut(ice).unwrap().rezzed = false;
    let ability = Action::Ability {
        uid: source,
        index: 0,
    };
    let cost = |g: &crate::Game| g.ice_rez_cost(g.piece(other).unwrap());
    assert_eq!(cost(&g), Some(0));
    assert!(!g.actions().contains(&ability));
    g.rez_ice_group(vec![ice]).unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&ability));
    assert_eq!(cost(&g), Some(1));
    g.trash(ice).unwrap();
    g.settle().unwrap();
    for g in [&g, &restore(&g)] {
        assert_eq!(cost(g), Some(1));
        assert!(g.runner_state.this_turn.rezzed_ice.known().is_empty());
        assert!(!g.actions().contains(&ability));
    }
}
