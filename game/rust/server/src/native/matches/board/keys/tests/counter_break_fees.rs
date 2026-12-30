//! The counter-only unit tests cover legal amounts and exact debits.
//! Submit the browser's authenticated choices and verify that both seats
//! can also follow each individual break after the next payment resumes.
use super::*;
use crate::native::matches::{
    board,
    events::{Events, Slots},
    plan::Request,
    selective::{binding, midway, restore},
};
use serde_json::Value;
use trace7_live::manual::Activity;

fn revolver() -> Value {
    json!({"id":"revolver","counters":{"power":3}})
}

fn offer(m: &Match, game: &ManualMatch, accept: impl Fn(&Value) -> bool) -> Value {
    let menu = board::menu(m, game, Runner);
    menu.iter()
        .find(|v| accept(v))
        .unwrap_or_else(|| panic!("no choice in {menu:?}"))
        .clone()
}

fn plan(game: &ManualMatch, offer: &Value, indices: &[usize]) -> Value {
    let view = board::view(game, Runner);
    let target = offer.get("breakQuote").unwrap_or(&offer["paidSub"]);
    let ice = view["servers"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["ice"].as_array().unwrap())
        .find(|i| i["uid"] == target["ice"])
        .unwrap();
    let rows = indices
        .iter()
        .map(|&i| ice["subs"][i]["rowId"].as_str().unwrap())
        .collect::<Vec<_>>();
    let key = offer["key"].as_str().unwrap();
    json!({"key":format!("break/{key}"), "breakPlan":{"ice":ice["uid"],"subs":rows}})
}

fn play(m: &mut Match, game: &mut ManualMatch, request: &Value) -> Vec<Value> {
    recorded_play(m, game, request).0
}

fn recorded_play(
    m: &mut Match,
    game: &mut ManualMatch,
    request: &Value,
) -> (Vec<Value>, Vec<trace7_live::manual::BreakActivation>) {
    let choice = Request::parse(Runner, request)
        .unwrap()
        .resolve(m, game, Runner)
        .unwrap();
    let menu = board::menu(m, game, Runner);
    let kind = menu[choice.index(game).unwrap()]["kind"].as_str().unwrap();
    let slots = Slots::capture(game);
    game.begin_recording();
    choice.apply(game, Runner).unwrap();
    m.head += 1;

    let at = binding(game);
    let (bytes, _) = at
        .save_step(game, game.trusted_game().activity(), None)
        .unwrap();
    let frame = at.open_step(&bytes, None).unwrap();
    let (saved, activity) = at.resume_step::<Activity>(&frame).unwrap();
    *game = saved;
    let mut events = Events::derive(game, &activity);
    events.bind_slots(&slots);
    let [corp, runner] = [Corp, Runner].map(|seat| {
        let mut view = board::view(game, seat);
        events.project(game, seat, Runner, kind, &mut view);
        if seat == Runner && !activity.break_activations.is_empty() {
            let g = game.trusted_game();
            let links = view["breakActivations"].as_array().unwrap();
            assert_eq!(links.len(), activity.break_activations.len());
            for (link, part) in links.iter().zip(&activity.break_activations) {
                assert_eq!(link["activation"], g.journal_action(part.activation));
                assert_eq!(link["request"], g.journal_action(part.request));
            }
        } else {
            assert!(view.get("breakActivations").is_none());
        }
        view["events"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["kind"] == "run" && e["break"].is_object())
            .map(|e| e["break"].clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(corp, runner);
    (corp, activity.break_activations)
}

fn activate(m: &mut Match, game: &mut ManualMatch, offer: &Value) -> Vec<Value> {
    play(m, game, &json!({"key":offer["key"]}))
}

fn full(a: &Value) -> bool {
    a["dynamic"] == "auto-pump-and-break"
}

#[test]
fn signed_row_and_ability_first_wait_for_the_same_paid_checkpoint() {
    use crate::native::matches::selective::position;
    use trace7_live::manual::{Action, RunChoice};

    for manual in [true, false] {
        let mut start = position("n_pot", json!([]), 10, true, false);
        start.set_priority([manual; 2], false, false);
        start.set_manual_funding([false, true]);
        for early in [false, true] {
            let mut m = fixture();
            let mut game = start.clone();
            let first = offer(&m, &game, |v| v["breakQuote"].is_object());
            let request = if early {
                plan(&game, &first, &[2])
            } else {
                json!({"key":first["key"]})
            };
            assert!(play(&mut m, &mut game, &request).is_empty());
            assert!(
                Request::parse(Runner, &request)
                    .unwrap()
                    .resolve(&m, &game, Runner)
                    .is_err()
            );
            assert_eq!(game.view(Runner).unwrap()["funding"]["cost"], 3);
            assert!(board::menu(&m, &game, Corp).is_empty());
            let split = offer(&m, &game, |v| v["mode"] == 3);
            assert!(activate(&mut m, &mut game, &split).is_empty());
            let g = game.trusted_game();
            assert_eq!(g.side, Corp);
            assert_eq!(g.runner.credits, 9);
            assert!(g.run.as_ref().unwrap().subs.iter().all(|s| !s.broken));
            assert!(board::menu(&m, &game, Runner).is_empty());
            assert_eq!(
                game.menu(Corp),
                &[Action::Answer(true), Action::Answer(false)]
            );
            for damage in [true, false] {
                let mut fork = restore(&game);
                let choice = fork
                    .menu(Corp)
                    .iter()
                    .position(|a| *a == Action::Answer(damage))
                    .unwrap();
                let answer = &board::menu(&m, &fork, Corp)[choice];
                Request::parse(Corp, &json!({"key":answer["key"]}))
                    .unwrap()
                    .resolve(&m, &fork, Corp)
                    .unwrap()
                    .apply(&mut fork, Corp)
                    .unwrap();
                if !damage && !early {
                    let row = fork
                        .menu(Runner)
                        .iter()
                        .position(|a| *a == Action::Encounter(RunChoice::Sub(2)))
                        .unwrap();
                    fork.apply(Runner, fork.revision(), row).unwrap();
                }
                let g = fork.trusted_game();
                assert_eq!(g.runner.credits, 9);
                assert_eq!(g.reason.as_deref() == Some("flatline"), damage);
                let broken: Vec<_> = g
                    .run
                    .as_ref()
                    .unwrap()
                    .subs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, row)| row.broken.then_some(i))
                    .collect();
                assert_eq!(broken, if damage { vec![] } else { vec![2] });
            }
        }
    }
}

#[test]
fn an_unlimited_break_prices_and_signs_the_whole_encounter_after_restore() {
    use trace7_live::manual::{RunChoice, cards::ice::BreakLimit};

    for rows in [255, 256, 1001] {
        let mut m = fixture();
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","side":"runner","clicks":3,
            "target":{"kind":"steal","card":"offworld_office"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                    "hand":["offworld_office"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":4,
                      "tags":rows - 1,"deck":["sure_gamble"]},
            "rig":["orca"], "servers":[{"id":"hq","ice":["information_overload"]}]
        }))
        .unwrap();
        // Both players bid zero. The successful trace adds the last live row.
        for _ in 0..24 {
            let g = game.trusted_game();
            let seat = g.side;
            if seat == Runner
                && g.phase_name() == "encounter-ice"
                && usize::from(g.runner.tags) == rows
            {
                break;
            }
            let menu = game.menu(seat);
            let next = menu
                .iter()
                .position(|a| matches!(a, Action::Run(s) if s == "hq"))
                .or_else(|| menu.iter().position(|a| *a == Action::Bid(0)))
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap();
            game.apply(seat, game.revision(), next).unwrap();
        }
        let pump = offer(&m, &game, |v| v["dynamic"] == "pump");
        assert_eq!(pump["breakQuote"]["per"], rows.max(999));
        assert_eq!(pump["breakQuote"]["max"], rows);
        assert_eq!(pump["breakQuote"]["boost"], 2);
        activate(&mut m, &mut game, &pump);
        let action = offer(&m, &game, |v| v["breakCount"].is_number());
        assert_eq!(action["terms"]["effect"]["key"], "Break any number");
        assert_eq!(action["breakCount"], rows.max(999));
        assert_eq!(action["breakQuote"]["price"], 2);
        assert_eq!(action["breakQuote"]["per"], rows.max(999));
        assert_eq!(action["breakQuote"]["max"], rows);
        // Leave a gap across the old u8 boundary in the larger selection.
        let indices = (0..rows)
            .filter(|&i| rows == 256 || i != 255)
            .collect::<Vec<_>>();
        let request = plan(&game, &action, &indices);
        let mut game = restore(&game);
        // A fixed rate can cover the same rows for exactly the same cost,
        // but it cannot authorize a changed instruction on restore.
        let (uid, cost) = game
            .menu(Runner)
            .iter()
            .find_map(|a| match a {
                Action::Encounter(RunChoice::Break {
                    uid,
                    cost,
                    count: BreakLimit::Any,
                }) => Some((*uid, *cost)),
                _ => None,
            })
            .unwrap();
        let prior = SignedMenu::earlier_offer(
            &m,
            &game,
            Runner,
            Action::Encounter(RunChoice::Break {
                uid,
                cost,
                count: BreakLimit::Fixed(rows),
            }),
        );
        let mut stale = request.clone();
        stale["key"] = format!("break/{prior}").into();
        assert!(
            Request::parse(Runner, &stale)
                .unwrap()
                .resolve(&m, &game, Runner)
                .is_err()
        );
        let mut duplicate = request.clone();
        duplicate["breakPlan"]["subs"][indices.len() - 1] = request["breakPlan"]["subs"][0].clone();
        let invalid = Request::parse(Runner, &duplicate)
            .unwrap()
            .resolve(&m, &game, Runner)
            .unwrap();
        assert!(invalid.apply(&mut game, Runner).is_err());
        assert_eq!(game.trusted_game().runner.credits, 2);
        let events = play(&mut m, &mut game, &request);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["indices"], json!(indices));
        assert_eq!(game.trusted_game().runner.credits, 0);
    }
}

#[test]
fn a_scripted_break_cannot_commit_an_affordable_prefix_of_an_unaffordable_plan() {
    let m = fixture();
    for credits in [1, 2] {
        let game = midway("rototurret", json!([revolver()]), credits, false);
        let one = offer(&m, &game, |v| v["abilityMode"] == "power");
        let request = plan(&game, &one, &[0, 1]);
        let choice = Request::parse(Runner, &request)
            .unwrap()
            .resolve(&m, &game, Runner)
            .unwrap();
        assert_eq!(choice.check_scripted(&game, Runner).is_ok(), credits == 2);
        let g = game.trusted_game();
        assert_eq!(g.runner.credits, credits);
        assert_eq!(g.rig[0].power, 3);
    }
}

#[test]
fn both_revolver_paths_publish_one_paid_break_at_each_reopened_funding_choice() {
    for automatic in [false, true] {
        let mut m = fixture();
        let game = midway(
            "rototurret",
            json!([revolver(), {"id":"ghost_runner","counters":{"credit":1}}]),
            2,
            false,
        );
        let action = if automatic {
            let all = offer(&m, &game, full);
            assert_eq!(all["creditCost"], 2);
            json!({"key":all["key"]})
        } else {
            let one = offer(&m, &game, |v| v["abilityMode"] == "power");
            assert_eq!(one["creditCost"], 1);
            plan(&game, &one, &[0, 1])
        };
        let mut game = restore(&game);
        assert!(play(&mut m, &mut game, &action).is_empty());
        for mode in [0, 1] {
            assert_eq!(game.view(Runner).unwrap()["funding"]["cost"], 1);
            let payment = offer(&m, &game, |v| v["mode"] == mode);
            let events = activate(&mut m, &mut game, &payment);
            assert_eq!(events.len(), 1);
            assert_eq!(events[0]["source"]["id"], "revolver");
            assert_eq!(events[0]["indices"], json!([mode]));
        }
        let g = game.trusted_game();
        assert_eq!(g.runner.credits, 1);
        assert_eq!(g.rig[0].power, 1);
        assert!(
            g.runner
                .discard
                .iter()
                .any(|p| p.id.name() == "ghost_runner")
        );
    }
}

#[test]
fn signed_boost_then_two_mixed_breaks_match_manual_play_after_reopening() {
    for path in ["full", "selected", "manual"] {
        let mut m = fixture();
        let mut game = midway("karuna", json!([revolver()]), 4, false);
        let pump = offer(&m, &game, |v| v["dynamic"] == "pump");
        let all = offer(&m, &game, full);
        assert_eq!(all["boostCredits"], 2);
        assert_eq!(all["creditCost"], 4);
        assert_eq!(all["breakCounter"], json!({"type":"power","count":2}));
        let expected = plan(&game, &pump, &[0, 1]);
        game = restore(&game);
        let request = match path {
            "full" => json!({"key":all["key"]}),
            "selected" => plan(&game, &pump, &[0, 1]),
            _ => {
                assert!(activate(&mut m, &mut game, &pump).is_empty());
                assert_eq!(game.trusted_game().runner.credits, 2);
                assert_eq!(game.trusted_game().rig[0].power, 3);
                let power = offer(&m, &game, |v| v["abilityMode"] == "power");
                plan(&game, &power, &[0, 1])
            }
        };
        let (events, links) = recorded_play(&mut m, &mut game, &request);
        for (i, event) in events.iter().enumerate() {
            assert_eq!(event["rowIds"], json!([expected["breakPlan"]["subs"][i]]));
        }
        assert_eq!(
            events
                .iter()
                .map(|e| e["indices"].clone())
                .collect::<Vec<_>>(),
            [json!([0]), json!([1])]
        );
        assert_eq!(links.len(), if path == "manual" { 2 } else { 3 });
        assert!(links.iter().all(|l| l.request == links[0].activation));
        let g = game.trusted_game();
        assert_eq!(g.runner.credits, 0);
        assert_eq!(g.rig[0].power, 1);
    }
}

#[test]
fn the_previous_power_key_expires_after_e3_spends_the_last_credit() {
    let mut m = fixture();
    let mut game = midway(
        "tsurugi",
        json!([revolver(), "e3_feedback_implants"]),
        4,
        false,
    );
    let pump = offer(&m, &game, |v| v["dynamic"] == "pump");
    activate(&mut m, &mut game, &pump);
    let power = offer(&m, &game, |v| v["abilityMode"] == "power");
    let original = plan(&game, &power, &[0, 2]);
    let stale = plan(&game, &power, &[2]);
    let events = play(&mut m, &mut game, &original);
    assert_eq!(events[0]["indices"], json!([0]));
    assert_eq!(game.trusted_game().runner.credits, 1);
    let e3 = offer(&m, &game, |v| v["answer"] == true);
    let interrupt = plan(&game, &e3, &[1]);
    let events = play(&mut m, &mut game, &interrupt);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["source"]["id"], "e3_feedback_implants");
    assert_eq!(events[0]["indices"], json!([1]));
    assert!(
        Request::parse(Runner, &stale)
            .unwrap()
            .resolve(&m, &game, Runner)
            .is_err()
    );
    assert_eq!(game.trusted_game().runner.credits, 0);
    assert_eq!(game.trusted_game().rig[0].power, 2);
}

#[test]
fn a_reopened_donor_decision_continues_the_signed_break_request() {
    use crate::native::matches::selective::position;
    let mut m = fixture();
    let mut game = position(
        "karuna",
        json!([
            {"id":"hantu","counters":{"virus":1}}, {"id":"hivemind","counters":{"virus":1}}
        ]),
        2,
        false,
        false,
    );
    let all = offer(&m, &game, full);
    let (events, first) = recorded_play(&mut m, &mut game, &json!({"key":all["key"]}));
    assert!(events.is_empty());
    assert_eq!(first.len(), 1);
    let root = first[0].activation;
    assert_eq!(first[0].request, root);
    let donor = offer(&m, &game, |v| v["id"] == "hivemind");
    let (events, rest) = recorded_play(&mut m, &mut game, &json!({"key":donor["key"]}));
    assert_eq!(rest.len(), 2);
    assert_ne!(rest[0].activation, rest[1].activation);
    assert!(
        rest.iter()
            .all(|a| a.request == root && a.activation != root)
    );
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["indices"], json!([0]));
    assert_eq!(events[1]["indices"], json!([1]));
    let g = game.trusted_game();
    assert_eq!(
        (g.runner.credits, g.rig[0].virus, g.rig[1].virus),
        (0, 1, 0)
    );
}

#[test]
fn audrey_projects_one_break_batch_per_selected_virus_payment_after_restore() {
    let mut m = fixture();
    let mut game = midway(
        "spiderweb",
        json!([
            {"id":"audrey_v2","counters":{"virus":2}}, {"id":"hivemind","counters":{"virus":1}}
        ]),
        2,
        false,
    );
    let pump = offer(&m, &game, |v| v["gripPump"].is_number());
    let quote = &pump["gripBreak"];
    assert_eq!(quote["cards"], 1);
    assert_eq!(quote["price"], 1);
    assert_eq!(quote["per"], 2);
    assert_eq!(quote["max"], 3);
    assert_eq!(quote["breakCounter"], json!({"type":"virus","count":1}));
    activate(&mut m, &mut game, &pump);
    let card = offer(&m, &game, |v| v["pickPurpose"] == "trash");
    activate(&mut m, &mut game, &card);
    let all = offer(&m, &game, full);
    assert_eq!(all["creditCost"], 2);
    assert_eq!(all["breakCounter"]["count"], 2);
    assert!(activate(&mut m, &mut game, &all).is_empty());
    for (source, batch) in [("audrey_v2", json!([0, 1])), ("hivemind", json!([2]))] {
        let payment = offer(&m, &game, |v| v["id"] == source);
        let events = activate(&mut m, &mut game, &payment);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["source"]["id"], "audrey_v2");
        assert_eq!(events[0]["indices"], batch);
    }
    let g = game.trusted_game();
    assert_eq!(g.runner.credits, 0);
    assert_eq!((g.rig[0].virus, g.rig[1].virus), (1, 0));
}

#[test]
fn an_older_pool_signs_and_resumes_the_current_total_price() {
    let mut m = fixture();
    let game = midway("rototurret", json!([revolver()]), 2, true);
    assert_eq!(game.trusted_game().pool_version, 8);
    let all = offer(&m, &game, full);
    assert_eq!(all["creditCost"], 2);
    let mut game = restore(&game);
    assert_eq!(offer(&m, &game, full), all);
    let events = activate(&mut m, &mut game, &all);
    assert_eq!(events.len(), 2);
    let g = game.trusted_game();
    assert_eq!(g.pool_version, 8);
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.rig[0].power, 1);
}

#[test]
fn a_hosted_virus_breaks_only_the_selected_ansel_row_after_reconnect() {
    let mut m = fixture();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","side":"runner","clicks":3,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "hand":["hedge_fund"],"deck":["offworld_office"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4,
                  "hand":["sure_gamble","carmen"],"deck":["creative_commission"]},
        "rig":[{"id":"fermenter","counters":{"virus":2}},"marrow","ghosttongue"],
        "servers":[{"id":"rd","root":[],"ice":[{"id":"ansel_2_0","rezzed":false,
          "hosted":[{"id":"botulus","counters":{"virus":1}}]}]}]
    }))
    .unwrap();
    for _ in 0..24 {
        let g = game.trusted_game();
        let actor = g.side;
        if actor == Runner && g.phase_name() == "encounter-ice" {
            break;
        }
        let menu = game.menu(actor);
        let index = menu
            .iter()
            .position(|a| matches!(a, Action::Run(id) if id == "rd"))
            .or_else(|| {
                menu.iter()
                    .position(|a| matches!(a, Action::Rez { cost: 8, .. }))
            })
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap();
        game.apply(actor, game.revision(), index).unwrap();
    }
    let action = offer(&m, &game, |v| {
        v["id"] == "botulus" && v["breakQuote"].is_object()
    });
    assert_eq!(game.trusted_game().corp.credits, 2);
    let request = plan(&game, &action, &[0]);
    let check = |game: &ManualMatch| {
        let v = game.observation(Runner).unwrap();
        let selected = v
            .offers
            .iter()
            .find(|a| a.id.is_some_and(|id| id.name() == "botulus") && a.direct_break().is_some())
            .unwrap();
        let q = selected.direct_break().unwrap();
        assert_eq!(q.rate.payment.counter(), Some(("virus", 1)));
        assert_eq!(
            (
                q.rate.credits,
                q.rate.clicks,
                q.rate.capacity(q.max),
                q.max,
                q.rows.len()
            ),
            (0, 0, 1, 1, 4)
        );
        assert_eq!(action["breakQuote"]["max"], q.max);
        assert_eq!(action["breakQuote"]["per"], q.rate.capacity(q.max));
        assert_eq!(action["breakQuote"]["eligible"], json!([0, 1, 2, 3]));
        assert_eq!(request["breakPlan"]["ice"], q.ice);
        assert_eq!(
            plan(game, &action, &[0, 1, 2, 3])["breakPlan"]["subs"],
            json!(q.rows)
        );
        assert!(game.observation(Corp).is_err());
    };
    check(&game);
    let mut game = restore(&game);
    check(&game);
    let over = plan(&game, &action, &[0, 1]);
    let revision = game.revision();
    if let Ok(selection) = Request::parse(Runner, &over)
        .unwrap()
        .resolve(&m, &game, Runner)
    {
        assert!(selection.apply(&mut game, Runner).is_err());
    }
    assert_eq!(game.revision(), revision);
    check(&game);
    let bank = (
        game.trusted_game().runner.credits,
        game.trusted_game().runner.clicks,
    );
    let events = play(&mut m, &mut game, &request);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["source"]["id"], "botulus");
    assert_eq!(events[0]["indices"], json!([0]));
    let g = game.trusted_game();
    assert_eq!(bank, (g.runner.credits, g.runner.clicks));
    let viruses = |name| g.rig.iter().find(|p| p.id.name() == name).unwrap().virus;
    assert_eq!((viruses("botulus"), viruses("fermenter")), (0, 2));
    let run = g.run.as_ref().unwrap();
    assert_eq!(
        run.subs.iter().map(|s| s.broken).collect::<Vec<_>>(),
        [true, false, false, false]
    );
}

// server/position:57. The catalog is pinned independently of the settlement.
#[test]
fn a_pool_nine_break_resumes_after_the_first_debit_before_the_second() {
    let mut m = fixture();
    let mut game = crate::native::matches::selective::midway_at(
        "rototurret",
        json!([revolver(),{"id":"ghost_runner","counters":{"credit":1}}]),
        2,
        Some(9),
    );
    let all = offer(&m, &game, full);
    assert_eq!(all["creditCost"], 2);
    assert!(activate(&mut m, &mut game, &all).is_empty());
    let first = offer(&m, &game, |a| a["mode"] == 0);
    assert_eq!(
        activate(&mut m, &mut game, &first)[0]["indices"],
        json!([0])
    );
    assert_eq!(game.trusted_game().runner.credits, 1);
    let mut cold = restore(&game);
    assert_eq!(
        board::menu(&m, &game, Runner),
        board::menu(&m, &cold, Runner)
    );
    let second = offer(&m, &cold, |a| a["mode"] == 1);
    assert_eq!(
        activate(&mut m, &mut cold, &second)[0]["indices"],
        json!([1])
    );
    let g = cold.trusted_game();
    assert_eq!(g.runner.credits, 1);
    assert_eq!(g.rig[0].power, 1);
    assert_eq!(
        g.runner
            .discard
            .iter()
            .filter(|p| p.id.name() == "ghost_runner")
            .count(),
        1
    );
    assert!(g.run.as_ref().unwrap().subs.iter().all(|r| r.broken));
    assert_eq!(g.pool_version, 9);
    assert_eq!(game.trusted_game().rig[0].power, 2);
}

// server/position:79. Old pools now use today's price even on a rewind.
// A real signed offer for a free pair must not be accepted in its place.
#[test]
fn unpaid_revolver_quotes_reject_the_free_price_and_every_pre_fork_key() {
    let base = midway("rototurret", json!([revolver()]), 2, true);
    let before = board::view(&base, Runner);
    let mut previous = None;
    for branch in [0, 1] {
        let mut m = fixture();
        m.branch = branch;
        let untaxed =
            crate::native::matches::selective::encounter("rototurret", json!([revolver()]), 2);
        let free = offer(&m, &untaxed, full);
        assert_eq!(free["creditCost"].as_i64().unwrap_or_default(), 0);
        let mut game = restore(&base);
        let price = offer(&m, &game, full);
        assert_eq!(price["creditCost"], 2);
        for stale in std::iter::once(&free["key"]).chain(previous.as_ref()) {
            assert!(
                SignedMenu::new(&m, &game, Runner)
                    .authorize(stale.as_str().unwrap())
                    .is_err()
            );
        }
        previous = Some(price["key"].clone());
        assert_eq!(activate(&mut m, &mut game, &price).len(), 2);
        let g = game.trusted_game();
        assert_eq!(
            (g.runner.credits, g.rig[0].power, g.pool_version),
            (0, 1, 8)
        );
        assert_eq!(board::view(&restore(&base), Runner), before);
        assert_eq!(base.trusted_game().runner.credits, 2);
    }
}
