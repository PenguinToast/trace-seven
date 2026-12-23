//! Replaying a recorded command must keep accepted passes and the exact
//! remaining choices, even when the next window has a different policy.
use super::*;
use trace7_live::manual::Phase;

const SHIP: &str = "stoneship_chart_room";
const LUNCH: &str = "no_free_lunch";
const END: &str = "end_of_the_line";

fn last(grip: usize, tags: u8, rig: &[&str], corp: Value, root: Option<Value>) -> Table {
    let servers: Vec<_> = root
        .into_iter()
        .map(|card| json!({"id":"remote1","root":[card]}))
        .collect();
    Table::open(
        Corp,
        json!({
            "active":"runner","clicks":0,"rig":rig,"servers":servers,"corp":corp,
            "runner":{"tags":tags,"hand":vec!["sure_gamble";grip],"deck":vec!["diesel";8]}
        }),
    )
}

fn change(t: &mut Table, side: Side, key: &str) {
    t.timing.update(side, key).unwrap();
    t.timing.reconfigure(&mut t.game, side, key).unwrap();
}

#[track_caller]
fn response(t: &Table) {
    assert_eq!(t.side(), Runner);
    assert_eq!(t.view(Runner)["window"], "response");
}

#[track_caller]
fn click(t: &Table) {
    assert_eq!(t.side(), Corp);
    assert_eq!(t.view(Corp)["phase"], "action");
}

#[track_caller]
fn draw(t: &mut Table) {
    t.take(|a| a["abilityMode"] == "draw" && a["id"] == SHIP);
}

fn edit(t: &mut Table, apply: impl FnOnce(&mut trace7_live::manual::Game)) {
    let mut g = t.game.trusted_game().clone();
    apply(&mut g);
    t.game = ManualMatch::opened(g);
    t.timing.configure(&mut t.game);
    t.timing.settle(&mut t.game).unwrap();
}

// replayTiming:32
#[test]
fn the_same_draw_and_tag_offers_stay_passed_until_hypoxia_changes_the_grip() {
    let mut t = last(4, 1, &[SHIP, LUNCH], json!({"hand":["hypoxia"]}), None);
    t.act("end-turn");
    assert_eq!(t.view(Runner)["window"], "end-window");
    t.act("continue");
    for table in [&mut t.fork(), &mut t] {
        click(table);
        table.act("credit");
        click(table);
        table.play("hypoxia");
        response(table);
        assert!(table.menu().iter().any(|a| a["abilityMode"] == "draw"));
    }
}

// replayTiming:58
#[test]
fn a_skipped_discard_and_manual_response_stops_keep_the_first_runner_decision() {
    for mode in ["skip", "always", "able", "hold"] {
        let mut t = last(5, 0, &[SHIP], json!({}), None);
        if mode == "skip" {
            change(&mut t, Runner, "stop/end-window/pass");
        }
        t.act("end-turn");
        if matches!(mode, "always" | "able") {
            change(&mut t, Runner, &format!("stop/response/{mode}"));
        }
        if mode != "skip" {
            t.act("continue");
        }
        if mode == "hold" {
            click(&t);
            change(&mut t, Runner, "hold");
        }
        response(&t);
    }
}

// replayTiming:76
#[test]
fn turn_start_damage_and_a_score_before_or_after_mandatory_draw_renew_the_runner_choice() {
    for cause in ["rez", "early", "late"] {
        let score = cause != "rez";
        let root = if score {
            json!({"id":"luminal_transubstantiation","counters":{"advancement":5}})
        } else {
            json!("reaper_function")
        };
        let mut t = last(
            1,
            0,
            &[SHIP],
            json!({"hand":if score{vec!["neurospike"]}else{vec![]}}),
            Some(root),
        );
        t.act("end-turn");
        t.act("continue");
        t.resume();
        assert_eq!(t.view(Corp)["window"], "start-window");
        if cause == "late" {
            t.act("continue");
        }
        t.act(if score { "score" } else { "rez" });
        if !score {
            assert_eq!(t.view(Corp)["earlyChoice"]["id"], "reaper_function");
            t.take(|a| a["answer"] == true);
        }
        assert_eq!(t.side(), Runner);
        assert_eq!(
            t.view(Runner)["window"],
            if score { "response" } else { "start-window" }
        );
        draw(&mut t);
        if score {
            t.play("neurospike");
        } else {
            t.take(|a| a["answer"] == true);
        }
        let g = t.game.trusted_game();
        assert!(g.winner.is_none());
        assert_eq!(g.runner.hand.len(), 1);
    }
}

// replayTiming:111
#[test]
fn open_credit_clicks_renew_a_declined_draw_only_at_a_public_threat_threshold_independent_of_hq() {
    for op in [END, "hedge_fund"] {
        let mut t = last(3, 1, &[SHIP], json!({"hand":[op],"credits":1}), None);
        t.act("end-turn");
        change(&mut t, Corp, "stop/response/always");
        t.act("continue");
        for credits in 1..3 {
            assert_eq!(t.game.trusted_game().corp.credits, credits);
            assert_eq!(t.view(Corp)["window"], "response");
            t.act("continue");
            click(&t);
            t.act("credit");
        }
        t.act("continue");
        response(&t);
        draw(&mut t);
        if op == END {
            t.act("continue");
            t.play(END);
            assert_eq!(t.game.trusted_game().runner.hand.len(), 1);
        }
    }
}

// replayTiming:141
#[test]
fn a_first_use_reset_or_a_change_in_power_tags_or_payout_renews_the_response() {
    for id in [
        "the_class_act",
        "amanuensis",
        "nihilo_agent",
        "nico_campaign",
    ] {
        let draws = matches!(id, "the_class_act" | "nico_campaign");
        let mut rig = vec![if draws { SHIP } else { LUNCH }];
        let root = match id {
            "nico_campaign" => Some(json!({"id":id,"rezzed":true,"counters":{"credit":9}})),
            "nihilo_agent" => Some(json!({"id":id,"rezzed":true})),
            _ => {
                rig.push(id);
                None
            }
        };
        let mut t = last(
            5,
            if id == "nihilo_agent" { 2 } else { 1 },
            &rig,
            json!({"credits":if id=="nico_campaign"{0}else{5}}),
            root,
        );
        if id == "the_class_act" {
            edit(&mut t, |g| g.runner_state.drew = Some(g.serial));
        }
        t.act("end-turn");
        t.act("continue");
        response(&t);
        if draws {
            draw(&mut t);
        } else {
            t.take(|a| a["abilityMode"] == "remove-tag");
        }
        match id {
            "nihilo_agent" => assert_eq!(t.game.trusted_game().runner.tags, 0),
            "nico_campaign" => assert_eq!(t.game.trusted_game().corp.credits, 3),
            _ => assert_eq!(t.view(Runner)["focus"]["id"], id),
        }
    }
}

// replayTiming:167
#[test]
fn a_response_pass_survives_one_credit_and_recovery_but_not_lethal_damage() {
    let mut t = last(4, 1, &[SHIP], json!({"hand":["hypoxia",END]}), None);
    edit(&mut t, |g| {
        g.phase = Phase::Mulligan;
        g.active = Corp;
        g.side = Corp;
    });
    t.act("keep");
    t.act("keep");
    response(&t);
    let mut menu = t.menu();
    menu.reverse();
    t.apply(menu.iter().find(|a| a["kind"] == "continue").unwrap());
    t.act("credit");
    click(&t);
    for table in [&mut t.fork(), &mut t] {
        table.play("hypoxia");
        assert_eq!(table.game.trusted_game().runner.hand.len(), 3);
        response(table);
        draw(table);
        table.play(END);
        let g = table.game.trusted_game();
        assert!(g.winner.is_none());
        assert_eq!(g.runner.hand.len(), 1);
    }
}

fn buffered(active: Side) -> Table {
    Table::open(
        active,
        json!({"rig":["buffer_drive"],"runner":{"discard":["sure_gamble"],"deck":vec!["sure_gamble";9]}}),
    )
}

// replayTiming:208
#[test]
fn a_restored_combined_action_and_run_pass_do_not_rewind_when_the_next_stop_changes() {
    for active in [Corp, Runner] {
        let mut t = buffered(active);
        if active == Runner {
            t.take(|a| a["kind"] == "run" && a["server"] == "rd");
        }
        let window = if active == Runner {
            "approach-server"
        } else {
            "response"
        };
        let prior = t.menu();
        t.resume();
        assert_eq!(t.menu(), prior);
        // The old test mutates a global card hook. A change in the saved
        // seat policy now requests the next stop on this very same line.
        t.timing
            .update(Runner, &format!("stop/{window}/able"))
            .unwrap();
        t.timing.configure(&mut t.game);
        t.act(if active == Runner {
            "continue"
        } else {
            "credit"
        });
        assert_eq!(t.view(Runner)["window"], window);
        assert!(t.menu().iter().any(|a| a["id"] == "buffer_drive"));
        for a in t.menu() {
            assert!(a.get("sourcePiece").is_none() && a.get("semanticId").is_none());
        }
    }
}

// replayTiming:232
#[test]
fn a_mulligan_key_is_stale_for_the_other_player_after_a_cold_restore() {
    let mut t = buffered(Corp);
    edit(&mut t, |g| g.phase = Phase::Mulligan);
    let keep = t.offer(|a| a["kind"] == "keep");
    t.apply(&keep);
    t.resume();
    let before = t.menu();
    assert_eq!(t.side(), Runner);
    t.stale(&keep);
    assert_eq!(t.menu(), before);
    t.resume();
}

// replayTiming:241
#[test]
fn completed_campaigns_and_pending_copy_order_reopen_without_replaying_automation() {
    for automatic in [true, false] {
        let root = |n| json!({"id":format!("remote{n}"),"root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":9}}]});
        let mut t = Table::open(
            Corp,
            json!({"active":"runner","clicks":0,"servers":[root(1),root(2)]}),
        );
        if !automatic {
            t.timing.update(Corp, "windows").unwrap();
            t.timing.configure(&mut t.game);
        }
        t.act("end-turn");
        if !automatic {
            for _ in 0..8 {
                if t.view(Corp)["phase"] == "choice" {
                    break;
                }
                t.act("continue");
            }
        }
        assert_eq!(
            t.view(Corp)["phase"],
            if automatic { "action" } else { "choice" }
        );
        let parent = t.menu();
        t.resume();
        assert_eq!(t.menu(), parent);
        if !automatic {
            let copy = t.game.trusted_game().server("remote2").unwrap().root[0].clone();
            let uid = t.game.trusted_game().handle(&copy);
            let payouts = t.menu();
            assert_eq!(payouts.len(), 2);
            assert!(payouts.iter().all(|a| a["triggerIncome"] == 3));
            // A changed preference cannot answer a pending ordering prompt.
            t.timing.update(Corp, "windows").unwrap();
            t.timing.configure(&mut t.game);
            t.resume();
            assert_eq!(t.menu(), payouts);
            let selected = t.offer(|a| a["card"] == uid);
            let mut restored = Table {
                meta: serde_json::from_value(json!(t.meta)).unwrap(),
                game: t.cold(),
                timing: t.timing.clone(),
            };
            for board in [&mut restored, &mut t] {
                board.apply(&selected);
            }
            for side in [Corp, Runner] {
                assert_eq!(restored.view(side), t.view(side));
            }
        }
        for server in ["remote1", "remote2"] {
            assert_eq!(
                t.game.trusted_game().server(server).unwrap().root[0].credits,
                6
            );
        }
    }
}

// replayTiming:280
#[test]
fn an_automatic_heap_pick_restores_the_same_physical_copy_to_the_top_of_stack() {
    let mut t = buffered(Runner);
    t.resume();
    let target = t.game.trusted_game().runner.discard[0].uid;
    t.take(|a| a["id"] == "buffer_drive");
    let g = t.game.trusted_game();
    assert_eq!(g.runner.deck.first().unwrap().uid, target);
    assert!(g.runner.discard.iter().all(|p| p.uid != target));
}

// replayTiming:290
#[test]
fn privileged_access_preserves_each_optional_install_and_a_manual_second_mode_prompt() {
    for manual in [false, true] {
        let mut t = Table::open(
            Runner,
            json!({
                "runner":{"hand":["privileged_access"],"credits":10,"scored":["bellona"],"discard":["daily_casts","unity"]}
            }),
        );
        t.play("privileged_access");
        let resource = t.wait_for(|a| a["mode"] == "install-a-resource");
        t.apply(&resource);
        if manual {
            change(&mut t, Runner, "windows");
        }
        t.act("decline");
        t.resume();
        if manual {
            t.act("install-a-program");
        }
        assert!(t.menu().iter().any(|a| a["mode"] == "decline"));
        t.take(|a| a["id"] == "unity");
        let g = t.game.trusted_game();
        assert!(
            g.runner
                .discard
                .iter()
                .any(|p| p.id.name() == "daily_casts")
        );
        assert!(g.rig.iter().any(|p| p.id.name() == "unity"));
    }
}
