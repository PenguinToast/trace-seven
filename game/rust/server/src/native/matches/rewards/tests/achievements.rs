//! Achievement boundaries from tests/engine/achievements.test.ts. Use the
//! journal for this move even when no projected log is available.
use super::*;
use crate::native::matches::{board, events::Events, test_seats};

fn deal(side: Side) -> Game {
    let mut g = game(side);
    g.goal = 6;
    g.corp.hand.clear();
    g.runner.hand.clear();
    for (player, print) in [(&mut g.corp, "hedge_fund"), (&mut g.runner, "sure_gamble")] {
        player.deck.truncate(8);
        assert_eq!(player.deck.len(), 8);
        for p in &mut player.deck {
            p.id = id(print).unwrap()
        }
    }
    g
}

fn table() -> Match {
    serde_json::from_value(json!({
        "id":"reward","title":"Test","seed":"seed","at":10,
        "revision":17,"branch":0,"head":17,"score":{},"seats":test_seats()
    }))
    .unwrap()
}

fn goals(g: &Game, before: &Before) -> Vec<String> {
    let mut m = table();
    m.collect_rewards(g, before);
    m.reward_progress
        .pending
        .into_iter()
        .map(|p| {
            assert_eq!(p.side, g.winner.unwrap_or(before.active), "{}", p.goal);
            p.goal
        })
        .collect()
}

fn cast(g: &mut Game, print: &str) -> Before {
    let action = play_action(g, print);
    let before = Progress::capture(g);
    g.begin_recording();
    g.apply(action).unwrap();
    before
}

fn settle_run(g: &mut Game, site: &str) {
    g.apply(Action::Run(site.into())).unwrap();
    for _ in 0..60 {
        if g.run.is_none() && g.phase == Phase::Action {
            return;
        }
        let choices = g.actions();
        let next = [
            Action::Encounter(RunChoice::Steal),
            Action::Continue,
            Action::Encounter(RunChoice::Leave),
        ]
        .into_iter()
        .find(|a| choices.contains(a))
        .unwrap_or_else(|| choices[0].clone());
        g.apply(next).unwrap();
    }
    panic!("unresolved {site} run")
}

fn archive(g: &mut Game, name: &str) {
    let mut p = g.corp.deck.pop().unwrap();
    p.id = id(name).unwrap();
    g.corp.discard.push(p);
}

fn rig(g: &mut Game, name: &str) {
    let mut p = g.runner.deck.pop().unwrap();
    p.id = id(name).unwrap();
    p.faceup = true;
    g.rig.push(p);
    assert!(g.installed().any(|p| p.id.name() == name));
}

fn ice(g: &mut Game, site: &str, active: bool) {
    let mut p = g.corp.deck.pop().unwrap();
    p.id = id("palisade").unwrap();
    p.rezzed = active;
    g.server_mut(site).unwrap().ice.push(p);
    assert_eq!(g.server(site).unwrap().ice[0].rezzed, active);
}

#[test]
fn a_last_card_gamble_earns_two_independent_goals_after_three_centrals() {
    let mut g = deal(Runner);
    g.draw(Runner, 1).unwrap();
    g.draw(Corp, 1).unwrap();
    g.runner.credits = 5;
    for _ in 0..2 {
        archive(&mut g, "offworld_office");
    }
    for site in ["hq", "rd", "archives"] {
        settle_run(&mut g, site)
    }
    assert_eq!(g.runner.scored.len(), 2);
    let prior = g.clone();
    let before = cast(&mut g, "sure_gamble");
    assert_eq!(goals(&g, &before), ["full_house", "all_in"]);
    for n in [1, 3] {
        let mut changed = prior.clone();
        changed
            .runner
            .scored
            .resize(n, prior.runner.scored[0].clone());
        assert_eq!(goals(&g, &Progress::capture(&changed)), ["all_in"]);
    }
    for i in 0..3 {
        let mut changed = prior.clone();
        changed.this_turn.successful = ["hq", "rd"].map(String::from).into();
        match i {
            0 => changed.runner.credits = 6,
            1 => changed.runner.clicks = 2,
            _ => changed.draw(Runner, 1).unwrap(),
        }
        assert!(goals(&g, &Progress::capture(&changed)).is_empty());
    }
    for (option, value) in [
        ("puzzle", json!("test")),
        ("chapter", json!(1)),
        ("runId", json!("lessons")),
        ("lesson", json!("intro")),
        ("bot", Value::Null),
    ] {
        let mut m = table();
        if option == "bot" {
            m.seats[Runner].owner = "AI".into();
        } else {
            m.settings.insert(option.into(), value);
        }
        assert_eq!(m.collect_rewards(&g, &before), None);
        assert!(m.reward_progress.empty(), "{option}");
    }
    g.begin_recording();
    assert!(goals(&g, &Progress::capture(&g)).is_empty());
}

#[test]
fn a_granted_play_with_a_click_left_does_not_spend_the_last_click() {
    let mut g = deal(Runner);
    g.draw(Runner, 1).unwrap();
    g.runner.credits = 5;
    g.runner.clicks = 1;
    let before = cast(&mut g, "sure_gamble");
    assert_eq!(goals(&g, &before), ["all_in"]);
    let mut grant = g.activity().events.clone();
    for entry in &mut grant {
        if let Occurrence::Played { click_cost, .. } = &mut entry.fact {
            assert_eq!(*click_cost, 1);
            *click_cost = 0;
        }
    }
    let mut progress = Progress::default();
    progress.record_events(&grant, &before, 1, [true; 2], false);
    assert!(progress.pending.is_empty());
}

#[test]
fn hedge_funds_compare_the_current_turn_deficit_and_all_three_rezzed_defenses() {
    let mut g = deal(Runner);
    archive(&mut g, "send_a_message");
    settle_run(&mut g, "archives");
    assert_eq!(g.runner.points, 3);
    g.side = Corp;
    g.active = Corp;
    g.draw(Corp, 3).unwrap();
    ice(&mut g, "hq", true);
    ice(&mut g, "rd", true);
    ice(&mut g, "archives", false);
    let mut p = Progress::default();
    play(&mut g, &mut p, 1, "hedge_fund");
    assert!(p.pending.is_empty());
    g.turn += 1;
    g.server_mut("archives").unwrap().ice[0].rezzed = true;
    for rev in 2..=3 {
        for _ in 0..4 {
            if g.phase == Phase::Action {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.phase, Phase::Action);
        if rev == 3 {
            let mut closer = g.clone();
            closer.runner.points = 2;
            let mut prev: Progress = serde_json::from_value(json!(p)).unwrap();
            play(&mut closer, &mut prev, rev, "hedge_fund");
            assert_eq!(prev.eligible(Corp, None), ["triple_lock"]);
        }
        play(&mut g, &mut p, rev, "hedge_fund");
        let mut qualified = p.eligible(Corp, None);
        qualified.sort();
        if rev == 2 {
            assert_eq!(qualified, ["triple_lock"]);
        } else {
            assert_eq!(qualified, ["bull_run", "triple_lock"]);
        }
    }
}

#[test]
fn commission_counts_faceup_installed_programs_even_on_ice_before_losing_clicks() {
    let mut g = deal(Runner);
    ice(&mut g, "hq", true);
    for name in ["botulus", "docklands_pass", "unity"] {
        rig(&mut g, name);
    }
    g.rig[0].host = Some(g.server("hq").unwrap().ice[0].uid);
    g.draw(Runner, 1).unwrap();
    g.runner.clicks = 1;
    let mut prior = g.clone();
    let before = cast(&mut g, "creative_commission");
    assert_eq!(goals(&g, &before), ["full_palette"]);
    prior.runner.clicks = 2;
    assert!(goals(&g, &Progress::capture(&prior)).is_empty());
    prior.runner.clicks = 1;
    prior.rig[0].faceup = false;
    assert!(goals(&g, &Progress::capture(&prior)).is_empty());
    let mut held = prior.rig.remove(0);
    held.faceup = true;
    prior.hosted.push(held);
    assert!(goals(&g, &Progress::capture(&prior)).is_empty());
}

#[test]
fn wildcat_strike_tests_the_tag_and_grip_before_either_corp_response() {
    for gain in [false, true] {
        let mut g = deal(Runner);
        g.runner.tags = 1;
        g.draw(Runner, 1).unwrap();
        let mut before = cast(&mut g, "wildcat_strike");
        assert_eq!(g.side, Corp);
        g.apply(Action::Answer(gain)).unwrap();
        assert_eq!(g.runner.hand.len(), if gain { 0 } else { 4 });
        assert_eq!(goals(&g, &before), ["nothing_to_lose"]);
        before.tagged = false;
        assert!(goals(&g, &before).is_empty());
        before.tagged = true;
        before.grip = 2;
        assert!(goals(&g, &before).is_empty());
    }
}

#[test]
fn vulture_fund_uses_exactly_seven_and_at_least_two_bad_publicity_before_payment() {
    let mut g = deal(Corp);
    g.draw(Corp, 1).unwrap();
    g.corp.credits = 7;
    g.bad_pub = 2;
    let mut before = cast(&mut g, "vulture_fund");
    assert_eq!(goals(&g, &before), ["junk_bonds"]);
    before.bad_pub = 1;
    assert!(goals(&g, &before).is_empty());
    before.bad_pub = 3;
    before.credits[Corp as usize] = 8;
    assert!(goals(&g, &before).is_empty());
}

fn project(g: &Game, viewer: Side) -> Value {
    let mut state = g.clone();
    state.generation = 0;
    let game = ManualMatch::opened(state);
    let mut view = board::view(&game, viewer);
    Events::capture(&game).project(&game, viewer, g.side, "continue", &mut view);
    view
}

#[test]
fn only_the_third_jeitinho_wins_and_the_deciding_score_owns_both_result_links() {
    for n in 1..=3 {
        let mut g = deal(Runner);
        for _ in 1..n {
            let mut card = g.runner.deck.pop().unwrap();
            card.id = id("jeitinho").unwrap();
            card.faceup = true;
            card.score_value = Some(0);
            g.runner.scored.push(card);
        }
        rig(&mut g, "jeitinho");
        g.this_turn.successful = ["hq", "rd", "archives"].map(String::from).into();
        g.runner.clicks = 0;
        g.begin_recording();
        let before = Progress::capture(&g);
        g.apply(Action::EndTurn).unwrap();
        for _ in 0..12 {
            let actions = g.actions();
            if actions.contains(&Action::Answer(true)) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.runner.scored.len(), n);
        assert_eq!(g.winner, (n == 3).then_some(Runner));
        if n == 3 {
            assert_eq!(goals(&g, &before), ["hat_trick"]);
            let corp = project(&g, Corp);
            let runner = project(&g, Runner);
            let award = corp["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["kind"] == "addToScore")
                .unwrap();
            assert_eq!(award["action"]["id"], "jeitinho");
            assert_eq!(runner["resultAction"], award["action"]);
            let result = corp["logMessages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|l| l["kind"] == "result")
                .unwrap();
            assert!(award["eventId"].is_string());
            assert_eq!(
                result["cause"],
                json!({"kind":"event","event":award["eventId"]})
            );
        } else {
            assert!(goals(&g, &before).is_empty());
        }
        assert!(goals(&g, &Progress::capture(&g)).is_empty());
    }
}

#[test]
fn cold_calculation_requires_fatal_damage_one_over_the_grip_from_end_of_the_line() {
    for grip in 2..=4 {
        let mut g = deal(Corp);
        g.runner.tags = 1;
        g.draw(Runner, grip).unwrap();
        g.draw(Corp, 1).unwrap();
        let before = cast(&mut g, "end_of_the_line");
        assert_eq!(g.winner, (grip < 4).then_some(Corp));
        if grip == 3 {
            assert_eq!(goals(&g, &before), ["cold_calculation"]);
        } else {
            assert!(goals(&g, &before).is_empty());
        }
        if grip < 4 {
            let outcome = g.outcome.as_mut().unwrap();
            let origin = outcome.origin.as_mut().unwrap();
            let mut source = origin.cause.source().unwrap();
            source.print = id("orbital_superiority").unwrap();
            origin.cause = Cause::Card(source);
            assert!(goals(&g, &before).is_empty());
        }
    }
}

#[test]
fn ground_control_uses_the_runner_goal_and_the_effect_that_actually_finished_scoring() {
    for ending in ["orbital", "grid", "two-short", "corp-points"] {
        let mut g = deal(Corp);
        for name in [
            "offworld_office",
            if ending == "two-short" {
                "offworld_office"
            } else {
                "send_a_message"
            },
        ] {
            let mut p = g.corp.deck.pop().unwrap();
            p.id = id(name).unwrap();
            p.faceup = true;
            g.runner.scored.push(p);
        }
        g.runner.points = if ending == "two-short" { 4 } else { 5 };
        if ending == "corp-points" {
            for _ in 0..2 {
                let mut p = g.corp.deck.pop().unwrap();
                p.id = id("offworld_office").unwrap();
                p.faceup = true;
                g.corp.scored.push(p);
            }
            g.corp.points = 4;
        }
        let mut site = trace7_rules::Server::new("remote1".into());
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id("orbital_superiority").unwrap();
        agenda.advancement = g.requirement(&agenda);
        let uid = agenda.uid;
        site.root.push(agenda);
        if ending == "grid" {
            let mut p = g.corp.deck.pop().unwrap();
            p.id = id("djupstad_grid").unwrap();
            p.rezzed = true;
            site.root.push(p);
        } else {
            g.runner.tags = 1;
        }
        g.servers.push(site);
        assert!(g.installed().any(|p| p.uid == uid));
        if ending == "grid" {
            assert!(
                g.installed()
                    .any(|p| p.id.name() == "djupstad_grid" && p.rezzed)
            );
        }
        g.phase = Phase::Response;
        let before = Progress::capture(&g);
        g.begin_recording();
        g.apply(Action::Score(uid)).unwrap();
        for _ in 0..10 {
            if g.winner.is_some() {
                break;
            }
            let offered = g.actions();
            g.apply(offered[0].clone()).unwrap();
        }
        assert_eq!(g.winner, Some(Corp), "{ending}");
        assert_eq!(
            g.reason.as_deref(),
            Some(if ending == "corp-points" {
                "points"
            } else {
                "flatline"
            })
        );
        if ending == "orbital" {
            assert_eq!(goals(&g, &before), ["ground_control"]);
        } else {
            assert!(goals(&g, &before).is_empty(), "{ending}");
        }
    }
}

#[test]
fn chastushka_requires_a_fresh_rd_loss_and_the_failed_draw_owns_exhaustion() {
    use trace7_rules::runner::{Choice::Resource, resource::Choice::Card};
    for hq in [3, 4] {
        let mut g = deal(Runner);
        g.draw(Corp, hq).unwrap();
        g.corp.deck.truncate(1);
        g.draw(Runner, 1).unwrap();
        let before = cast(&mut g, "chastushka");
        for _ in 0..40 {
            if g.run.is_none() {
                break;
            }
            let actions = g.actions();
            let next = actions
                .iter()
                .find(|a| matches!(a, Action::Runner(Resource(Card(_)))))
                .cloned()
                .unwrap_or(Action::Continue);
            g.apply(next).unwrap();
        }
        assert_eq!(g.corp.discard.len(), 4);
        assert_eq!(g.corp.deck.len(), hq - 3);
        if hq == 3 {
            assert_eq!(goals(&g, &before), ["burn_after_reading"]);
        } else {
            assert!(goals(&g, &before).is_empty());
        }
        g.begin_recording();
        assert!(goals(&g, &Progress::capture(&g)).is_empty());
        if hq == 3 {
            // Let the next turn's mandatory draw supply its own rule origin.
            g.runner.clicks = 0;
            for _ in 0..16 {
                if g.winner.is_some() {
                    break;
                }
                let action = if g.phase == Phase::Action {
                    Action::EndTurn
                } else {
                    Action::Continue
                };
                g.apply(action).unwrap();
            }
            assert_eq!(g.reason.as_deref(), Some("exhaustion"));
            let runner = project(&g, Runner);
            let result = runner["logMessages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|l| l["kind"] == "result")
                .unwrap();
            assert_eq!(result["cause"], json!({"kind":"rule","rule":"draw"}));
        }
    }
}
