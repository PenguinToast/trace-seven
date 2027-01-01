use super::*;
use crate::{
    Action, Phase,
    Side::{Corp, Runner},
    view::view,
};
use serde_json::{Value, json};

fn position(goal: Value) -> Game {
    let input = json!({
        "id":"warehouse", "target":goal, "side":"runner", "clicks":2,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["offworld_office"],"deck":["offworld_office","palisade"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":2,"scored":["offworld_office"]},
        "servers":[{"id":"remote3","root":["offworld_office"],"ice":["palisade"]}]
    });
    serde_json::from_value::<Position>(input)
        .unwrap()
        .open()
        .unwrap()
}

#[test]
fn only_an_older_recording_preserves_the_extra_pass_for_a_copied_pump() {
    use crate::{
        priority,
        run::{Choice, Grant},
    };
    for (version, recording, stops) in [
        (12, true, true),
        (12, false, false),
        (crate::CURRENT_TIMING, true, false),
        (crate::CURRENT_TIMING, false, false),
    ] {
        let position: Position = serde_json::from_value(json!({
            "id":"copies","side":"runner","clicks":3,"target":{"kind":"points"},
            "solutionVersion":version,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "rig":[{"id":"baba_yaga","hosted":["corroder"]},"cybersolutions_mem_chip"],
            "servers":[{"id":"rd","ice":["ice_wall"]}]
        })).unwrap();
        let mut game = if recording {
            position.open_recording()
        } else {
            position.open()
        }
        .unwrap();
        let mut windows = vec![];
        for _ in 0..12 {
            let menu = game.actions();
            if game.side == Runner
                && let Some(
                    window @ (priority::PaidWindow::Initiation | priority::PaidWindow::ApproachIce),
                ) = game.paid_window()
            {
                let pump = menu
                    .iter()
                    .find(|a| {
                        matches!(
                            a,
                            Action::Encounter(Choice::Granted {
                                grant: Grant::Boost { .. },
                                ..
                            })
                        )
                    })
                    .unwrap();
                let mut saved: Game =
                    serde_json::from_value(serde_json::to_value(&game).unwrap()).unwrap();
                saved.bind("puzzle/copies", ["puzzle"; 2]).unwrap();
                assert_eq!(saved.actions(), menu);
                assert_eq!(priority::smart_stop(&saved, Runner, window, &menu), stops);
                let mut script = saved.observe(Runner, &menu).unwrap();
                saved.recorded_grant_modes(&menu, &mut script.offers);
                let i = menu.iter().position(|a| a == pump).unwrap();
                assert_eq!(
                    script.offers[i].playback_ability_mode(),
                    (version == crate::CURRENT_TIMING).then_some("pump")
                );
                assert!(!saved.action_terms(pump).preparable(&saved));
                saved.apply(pump.clone()).unwrap();
                assert_eq!(saved.runner.credits, 4);
                windows.push(window.key());
            }
            if game.window() == Some("encounter-ice") {
                break;
            }
            let run = Action::Run("rd".into());
            game.apply(if menu.contains(&run) {
                run
            } else {
                Action::Continue
            })
            .unwrap();
        }
        assert_eq!(windows, ["initiation", "approach-ice"]);
    }
}

#[test]
fn unversioned_complete_image_preserves_the_first_naming_menu_on_restore() {
    let input = json!({
        "id":"names","side":"corp","clicks":3,"target":{"kind":"points"},
        "flags":{"lastSuccess":1},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,"hand":["complete_image"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["diesel"],
            "scored":["send_a_message"]}
    });
    let position = || serde_json::from_value::<Position>(input.clone()).unwrap();
    let mut game = position().open_recording().unwrap();
    assert_eq!(
        position().open().unwrap().pool_version,
        crate::CURRENT_CARD_POOL
    );
    game.phase = Phase::Action;
    let operation = game.corp.hand.first().unwrap();
    game.apply(Action::Play {
        uid: operation.uid,
        cost: operation.id.card().cost.unwrap(),
    })
    .unwrap();
    let resume = |game: &Game| {
        let mut branch: Game = serde_json::from_value(serde_json::to_value(game).unwrap()).unwrap();
        branch.bind("puzzle/names", ["puzzle"; 2]).unwrap();
        assert_eq!(branch.actions(), game.actions());
        branch
    };
    let mut branch = resume(&game);
    assert_eq!(branch.pool_version, 1);
    assert_eq!(branch.pool_scope().unwrap().all().len(), 613);
    assert!(branch.actions().iter().all(|a| matches!(a, Action::Name(p)
        if p.card().side == Runner && p.card().kind != crate::Kind::Identity)));
    branch
        .apply(Action::Name(crate::id("sure_gamble").unwrap()))
        .unwrap();
    assert_eq!(resume(&branch).pool_version, 1);
}

#[test]
fn setup_uses_distinct_copies_and_does_not_replay_triggers() {
    let mut g = position(json!({"kind":"steal","server":"rd","count":2}));
    assert_eq!(
        (
            g.runner.points,
            g.serial,
            g.turn,
            g.next_remote,
            g.random_index
        ),
        (2, 10, 5, 4, 0)
    );
    assert_eq!(g.runner.scored[0].uid, g.corp.deck[0].uid + 1);
    let remote = g.server("remote3").unwrap();
    assert!(remote.ice[0].rezzed && !remote.root[0].rezzed);
    assert_eq!(remote.root[0].uid, g.runner.scored[0].uid + 1);
    let from_hand = g.corp.hand[0].uid;
    g.steal(from_hand).unwrap();
    assert_eq!(view(&g, Runner, &[])["puzzleCount"], 0);
    g.steal(g.corp.deck[0].uid).unwrap();
    let mut g: Game = serde_json::from_value(serde_json::to_value(g).unwrap()).unwrap();
    g.bind("puzzle/warehouse", ["puzzle"; 2]).unwrap();
    assert_eq!(view(&g, Runner, &[])["puzzleCount"], 1);
    assert!(view(&g, Corp, &[]).get("puzzleCount").is_none());
    g.steal(g.server("remote3").unwrap().root[0].uid).unwrap();
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.reason.as_deref(), Some("wrongGoal"));
}

#[test]
fn specified_steal_takes_precedence_over_ordinary_agenda_points() {
    let mut g = position(json!({"kind":"steal","server":"remote3","card":"offworld_office"}));
    g.steal(g.corp.hand[0].uid).unwrap();
    g.steal(g.corp.deck[0].uid).unwrap();
    assert!(g.winner.is_none());
    g.steal(g.server("remote3").unwrap().root[0].uid).unwrap();
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.reason.as_deref(), Some("puzzleSolved"));
}

#[test]
fn only_direct_installed_trashes_by_solver_count() {
    let mut g = position(json!({"kind":"trash","card":"palisade"}));
    let ice = g.server("remote3").unwrap().ice[0].uid;
    let mut other = g.clone();
    other.trash_by(Corp, ice).unwrap();
    assert!(other.winner.is_none());
    g.trash_by(Runner, g.corp.deck[1].uid).unwrap();
    assert!(g.winner.is_none());
    g.trash_by(Runner, ice).unwrap();
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.reason.as_deref(), Some("puzzleSolved"));
}

#[test]
fn solver_can_use_final_paid_window_before_deadline() {
    let mut g = position(json!({"kind":"points"}));
    g.phase = Phase::End;
    g.apply(Action::Continue).unwrap();
    assert!(g.winner.is_none());
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.reason.as_deref(), Some("turnEnded"));
}

#[test]
fn authored_history_preserves_counts_without_inventing_destinations_or_firing_triggers() {
    let mut g = position(json!({"kind":"steal","server":"hq"}));
    let before = g.runner.credits;
    history::restore(
        &mut g,
        &std::collections::BTreeMap::from([
            ("lastSteal".into(), 1),
            ("success:rd".into(), 2),
            ("success".into(), 3),
            ("ran:rd".into(), 1),
            ("runs".into(), 4),
            ("mark:rd".into(), 1),
            ("action:draw".into(), 1),
            ("action:event".into(), 1),
            ("revealed".into(), 1),
            ("rootInstall:remote4".into(), 2),
            ("encounters".into(), 1),
            ("breakOuter".into(), 2),
            ("brokeWeakIce".into(), 1),
        ]),
        &[],
    )
    .unwrap();
    assert_eq!(g.this_turn.ran.len(), 4);
    assert_eq!(g.this_turn.ran.servers(), ["rd", "rd"]);
    assert_eq!(g.this_turn.successful.len(), 3);
    assert_eq!(g.this_turn.successful.servers(), ["rd", "rd"]);
    assert!(g.runner_state.this_turn.mark_success && g.runner_state.this_turn.mark_run_ended);
    assert!(g.last_runner.stole && g.last_runner.interfered());
    assert!(g.runner_state.this_turn.event_played);
    assert_eq!(g.this_turn.corp_revealed, Some(g.serial));
    assert_eq!(g.this_turn.installed_roots, ["remote4"]);
    assert!(g.server("remote4").is_none());
    assert_eq!(g.runner_state.this_turn.encounter_count, 2);
    assert_eq!(g.runner_state.this_turn.broke_outer, Some(g.serial));
    assert_eq!(g.runner_state.this_turn.weak_break, Some(g.serial));
    assert_eq!(g.runner_state.this_turn.drew, Some(g.serial));
    assert_eq!(g.runner.credits, before);
    assert!(g.queue.is_empty());
}

#[test]
fn authored_draw_actions_consume_first_draw_and_allowances_without_replaying_rewards() {
    use crate::test_support::{install, restore, table};
    for active in [Corp, Runner] {
        for prior in [0, 1] {
            let mut g = table();
            g.active = active;
            g.side = active;
            g.corp.identity.id = crate::id("palana_foods_sustainable_growth").unwrap();
            let show = install(&mut g, "daily_business_show");
            install(&mut g, "genetics_pavilion");
            let before = g.player(active).hand.len();
            let credits = g.corp.credits;
            history::restore(
                &mut g,
                &std::collections::BTreeMap::from([("action:draw".into(), prior)]),
                &[],
            )
            .unwrap();
            let mut g = restore(&g);
            assert_eq!(g.corp.credits, credits);
            assert_eq!(g.player(active).hand.len(), before);
            g.draw(active, if active == Corp { 1 } else { 3 }).unwrap();
            g.settle().unwrap();
            assert_eq!(g.player(active).hand.len(), before + 2 - usize::from(prior));
            assert_eq!(
                g.prompt.map(|p| p.source),
                (active == Corp && prior == 0).then_some(show)
            );
            assert_eq!(
                g.corp.credits,
                credits + i16::from(active == Runner && prior == 0)
            );
        }
    }
}

#[test]
fn a_later_trash_batch_cannot_reuse_the_opening_bonus() {
    for spent in [true, false] {
        let setup = json!({
            "id":"warehouse","side":"runner","clicks":2,"target":{"kind":"steal","server":"remote1"},
            "corp":{"identity":"haas_bioroid_precision_design","credits":5},
            "runner":{"identity":"barry_baz_wong_tri_maf_veteran","credits":5,"hand":["sure_gamble","creative_commission","mayfly"]},
            "servers":[{"id":"remote1","root":["offworld_office"]},{"id":"remote2","root":[{"id":"hostile_architecture","rezzed":true}]}],
            "flags":{"firstInstalledCorpTrash":u8::from(spent)}
        });
        let game = serde_json::from_value::<Position>(setup)
            .unwrap()
            .open()
            .unwrap();
        let mut g: Game = serde_json::from_value(serde_json::to_value(game).unwrap()).unwrap();
        g.bind("puzzle/warehouse", ["puzzle"; 2]).unwrap();
        let target = g.servers.iter().find(|s| s.id == "remote2").unwrap().root[0].uid;
        g.trash_corp_group(Runner, vec![target], true).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.hand.len(), if spent { 3 } else { 1 });
    }
}

fn prior_turn(seat: Side, rig: Value, flags: Value, abilities: Value) -> Game {
    let setup = json!({
       "id":"history","side":seat,"clicks":2,"target":{"kind":if seat==Runner{"steal"}else{"score"}},
       "corp":{"identity":"haas_bioroid_precision_design","credits":5,"hand":["petty_cash"],"discard":["petty_cash"]},
       "runner":{"identity":"barry_baz_wong_tri_maf_veteran","credits":5},
       "rig":rig,"flags":flags,"abilitiesUsed":abilities,
    });
    let mut g = serde_json::from_value::<Position>(setup)
        .unwrap()
        .open()
        .unwrap();
    g.phase = Phase::Action;
    g
}

fn reopen(g: &Game) -> Game {
    let mut restored: Game = serde_json::from_value(serde_json::to_value(g).unwrap()).unwrap();
    restored.bind("puzzle/history", ["puzzle"; 2]).unwrap();
    restored
}

#[test]
fn authored_empty_counters_stay_distinct_from_an_unused_copy_on_restore() {
    let game = prior_turn(
        Runner,
        json!([{"id":"revolver","counters":{"power":0}}, "revolver"]),
        json!({}),
        json!([]),
    );
    for g in [&game, &reopen(&game)] {
        for seat in [Runner, Corp] {
            let board = view(g, seat, &[]);
            assert_eq!(board["rig"][0]["counters"], json!({"power":0}));
            assert!(board["rig"][1].get("counters").is_none());
        }
    }
}

#[test]
fn named_use_binds_only_to_the_matching_nested_physical_copy() {
    use crate::corp::history::Repeat;
    let game = prior_turn(
        Runner,
        json!([{"id":"muse","hosted":["stargate"]},"stargate"]),
        json!({"acted":1,"actions":2,"distinct":2,"action:credit":1}),
        json!([{"copy":"rig.1.hosted.1","count":1}]),
    );
    for g in [&game, &reopen(&game)] {
        let prior = g.this_turn.repeats.as_ref().unwrap();
        assert_eq!(prior.len(), 2);
        assert!(prior.contains(&Repeat::Credit));
        for p in g.rig.iter().filter(|p| p.id.name() == "stargate") {
            assert_eq!(
                prior.contains(&Repeat::Ability(p.handle, 0)),
                p.host.is_some()
            );
        }
    }
}

#[test]
fn removed_copies_keep_their_separate_archives_and_ability_uses_after_restore() {
    use crate::corp::history::Repeat;
    let position = json!({
        "id":"history","side":"corp","clicks":2,"target":{"kind":"score"},
        "corp":{"identity":"mirrormorph_endless_iteration","credits":5,
            "other":[{"id":"petty_cash","marks":{"removed":1}}]},
        "runner":{"identity":"barry_baz_wong_tri_maf_veteran","credits":5,
            "other":[{"id":"buffer_drive","marks":{"removed":1}},
                    {"id":"rotary","marks":{"removed":1}}]},
        "abilitiesUsed":[{"copy":"corp.other.1","count":1},{"copy":"runner.other.2","count":1}],
    });
    let game = serde_json::from_value::<Position>(position)
        .unwrap()
        .open()
        .unwrap();
    for g in [&game, &reopen(&game)] {
        let entries = g.this_turn.repeats.as_ref().unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries.contains(&Repeat::Archive(g.corp.removed[0].handle)));
        assert!(entries.contains(&Repeat::Ability(g.runner.removed[1].handle, 0)));
        assert!(g.distinct_actions(2));
    }
}

#[test]
fn anonymous_past_clicks_count_toward_three_but_never_impersonate_a_known_action() {
    for distinct in [1, 2] {
        let game = prior_turn(
            Corp,
            json!([]),
            json!({"actions":2,"distinct":distinct}),
            json!([]),
        );
        for mut g in [reopen(&game), game] {
            assert!(g.unused_action(&Action::Credit));
            g.apply(Action::Credit).unwrap();
            assert_eq!(g.action_count(), 1);
            assert_eq!(g.distinct_actions(3), distinct == 2);
        }
    }
    let mut g = position(json!({"kind":"points"}));
    let impossible = std::collections::BTreeMap::from([
        ("action:draw".into(), 2),
        ("actions".into(), 2),
        ("distinct".into(), 2),
    ]);
    assert!(history::restore(&mut g, &impossible, &[]).is_err());
}

#[test]
fn prior_basic_actions_have_independent_total_distinct_and_repeat_counts() {
    use crate::corp::history::Repeat;
    let game = prior_turn(
        Corp,
        json!([]),
        json!({"action:credit":1,"action:advance":1,"lastSuccess:hq":1}),
        json!([]),
    );
    for mut g in [reopen(&game), game] {
        g.apply(Action::Credit).unwrap();
        assert_eq!(
            g.this_turn.repeats.as_deref(),
            Some([Repeat::Advance, Repeat::Credit, Repeat::Credit].as_slice())
        );
        assert_eq!(g.action_count(), 2);
    }
}

#[test]
fn a_resource_click_already_in_the_aggregate_is_counted_once_then_incremented_for_new_activations()
{
    use crate::corp::history::Repeat;
    for flags in [
        json!({}),
        json!({"resourceActions":1,"acted":1,"actions":1,"distinct":1}),
    ] {
        let mut g = prior_turn(
            Runner,
            json!(["smartware_distributor",{"id":"juli_moreira_lee","counters":{"power":3}}]),
            flags,
            json!([{"copy":"rig.1","count":1}]),
        );
        let used = Repeat::Ability(g.rig[0].handle, 0);
        assert_eq!(g.this_turn.repeats.as_deref(), Some([used].as_slice()));
        g.apply(Action::Ability {
            uid: g.rig[0].uid,
            index: 0,
        })
        .unwrap();
        assert_eq!(
            g.this_turn.repeats.as_deref(),
            Some([used, used].as_slice())
        );
        assert_eq!(g.action_count(), 2);
        assert_eq!(g.rig[1].power, 3);
    }
}
