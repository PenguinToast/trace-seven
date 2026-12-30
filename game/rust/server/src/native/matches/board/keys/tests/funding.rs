use super::*;
use crate::native::matches::{board, plan::Request};
use serde_json::Value;
use trace7_live::manual::{Binding, Frame};

fn search_offer() -> (ManualMatch, usize) {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"funding","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":3,"deck":["mantle"]},
        "rig":[{"id":"mantle","counters":{"credit":1}},{"id":"mantle","counters":{"credit":1}},"self_modifying_code"]
    })).unwrap();
    game.set_manual_funding([true; 2]);
    for _ in 0..8 {
        let side = game.trusted_game().side;
        let menu = game.menu(side);
        if let Some(i) = menu
            .iter()
            .position(|a| matches!(a, Action::Ability { .. }))
        {
            return (game, i);
        }
        let i = menu.iter().position(|a| *a == Action::Continue).unwrap();
        game.apply(side, game.revision(), i).unwrap();
    }
    panic!("No search window")
}

fn activate() -> ManualMatch {
    let (mut game, i) = search_offer();
    game.apply(Runner, game.revision(), i).unwrap();
    assert_eq!(game.trusted_game().funding.as_ref().unwrap().cost, 2);
    game
}

#[test]
fn a_bound_search_cannot_lose_the_runners_request_to_choose_accounts() {
    use crate::native::matches::Timing;
    let m = fixture();
    let (game, i) = search_offer();
    let request = json!({"key": board::menu(&m, &game, Runner)[i]["key"]});
    let choice = Request::parse(Runner, &request)
        .unwrap()
        .resolve(&m, &game, Runner)
        .unwrap();
    let mut changed = game.clone();
    assert!(
        choice
            .clone()
            .play_step(&mut changed, Runner, &mut Timing::smart())
            .is_err()
    );
    assert_eq!(changed.revision(), game.revision());
    assert_eq!(changed.trusted_game().runner.credits, 3);
    assert_eq!(changed.trusted_game().rig.len(), 3);

    // A different Corp setting has no authority over Runner spending.
    let mut policy = Timing::smart();
    policy.update(Runner, "funding").unwrap();
    let mut manual = game;
    choice.play_step(&mut manual, Runner, &mut policy).unwrap();
    assert_eq!(manual.trusted_game().funding.as_ref().unwrap().cost, 2);
    assert_eq!(manual.trusted_game().runner.credits, 3);
}

fn resume(game: &ManualMatch, parent: Option<&Frame>) -> (ManualMatch, Frame) {
    let at = Binding {
        seed: "puzzle/funding",
        key: &[42; 32],
        id: "scope",
        formats: ["puzzle"; 2],
        step: parent.map_or(0, |f| f.step() + 1),
    };
    let (bytes, _) = at.save_step(game, &(), parent).unwrap();
    let frame = at.open_step(&bytes, parent).unwrap();
    let (restored, ()) = at.resume_step(&frame).unwrap();
    assert_eq!(restored.menu(Runner), game.menu(Runner));
    assert_eq!(restored.view(Runner), game.view(Runner));
    assert_eq!(restored.view(Corp), game.view(Corp));
    (restored, frame)
}

#[test]
fn direct_grip_commitments_reveal_only_the_paid_target_once_across_resume_and_rewind() {
    use crate::native::matches::perspective;
    for (print, clicks) in [("the_twinning", 3), ("lie_low", 2)] {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"funding","side":"runner","target":{"kind":"points"},"clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":7,
                "hand":[print,"diesel"],"deck":["mantle"]},
            "servers":[{"id":"remote1","root":["offworld_office"]}],
            "rig":[{"id":"net_mercur","counters":{"credit":1}}]
        })).unwrap();
        game.set_manual_funding([false, true]);
        let index = loop {
            assert!(game.revision() < 8, "No funded basic action offered");
            let side = game.trusted_game().side;
            let menu = game.menu(side);
            if let Some(index) = menu.iter().position(|a| {
                matches!(a, Action::Install {uid,..} | Action::Play {uid,..}
                  if game.trusted_game().piece(*uid).is_some_and(|p| p.id.name()==print))
            }) {
                break index;
            }
            let i = menu.iter().position(|a| *a == Action::Continue).unwrap();
            game.apply(side, game.revision(), i).unwrap();
        };
        let (prior, parent) = resume(&game, None);
        game.apply(Runner, game.revision(), index).unwrap();
        let (mut pending, _) = resume(&game, Some(&parent));
        assert!(pending.trusted_game().funding.is_some());
        // The physical balance and grip remain untouched until settlement.
        assert_eq!(pending.trusted_game().runner.clicks, 4);
        assert_eq!(pending.trusted_game().runner.hand.len(), 2);
        let obs = pending.observation(Runner).unwrap();
        assert_eq!(obs.runner.clicks, clicks);
        assert_eq!(obs.hand.len(), 1);
        assert_eq!(obs.runner.hand_size, 1);
        assert_eq!(
            obs.runner
                .other
                .iter()
                .filter(|p| p.id.is_some_and(|id| id.name() == print))
                .count(),
            1
        );
        for (at, committed) in [(&pending, true), (&prior, false)] {
            let seats = [Corp, Runner].map(|s| at.view(s).unwrap());
            for viewer in ["corp", "public", "runner", "omni"] {
                let view = perspective::project(&seats, viewer).unwrap();
                let runner = &view["runner"];
                let hand = runner["hand"].as_array().unwrap();
                let hidden = matches!(viewer, "corp" | "public");
                assert_eq!(runner["clicks"], if committed { clicks } else { 4 });
                assert_eq!(hand.len(), if committed { 1 } else { 2 });
                assert_eq!(hand.iter().any(|p| p["id"] == "diesel"), !hidden);
                assert_eq!(hand.iter().any(|p| p["id"] == print), !hidden && !committed);
                assert_eq!(
                    runner["other"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|p| p["id"] == print)
                        .count(),
                    usize::from(committed)
                );
                assert_eq!(
                    view["servers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .flat_map(|s| s["root"].as_array().unwrap())
                        .any(|p| p["id"] == "offworld_office"),
                    matches!(viewer, "corp" | "omni")
                );
                if hidden {
                    assert!(view["funding"].is_null());
                }
            }
        }
        let pay = pending
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::Funding(0))
            .unwrap();
        pending.apply(Runner, pending.revision(), pay).unwrap();
        assert_eq!(i64::from(pending.trusted_game().runner.clicks), clicks);
        assert_eq!(pending.trusted_game().runner.hand.len(), 1);
    }
}

fn offer(m: &Match, game: &ManualMatch, amount: i16) -> String {
    let i = game
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::Funding(amount))
        .unwrap();
    SignedMenu::new(m, game, Runner).key(i)
}

fn submit(m: &Match, game: &mut ManualMatch, side: Side, value: &Value) -> Result<()> {
    Request::parse(side, value)?
        .resolve(m, game, side)?
        .apply(game, side)
}

#[test]
fn a_signed_split_keeps_each_identical_card_and_a_zero_reservation_across_checkpoints() {
    let m = fixture();
    for partial in [false, true] {
        let active = activate();
        let first = offer(&m, &active, 0);
        let (mut game, parent) = resume(&active, None);
        let mut amounts = game.menu(Runner).to_vec();
        amounts.reverse();
        let reordered = SignedMenu::sign(&m, &game, Runner, &amounts);
        assert_eq!(
            amounts[reordered.authorize(&first).unwrap()],
            Action::Funding(0)
        );
        let initial = board::view(&game, Runner);
        let sources = &initial["funding"]["sources"];
        let skipped = json!({"source":sources[0]["uid"],"amount":0});
        let used = json!({"source":sources[1]["uid"],"amount":1});
        let pool = json!({"source":"pool","amount":1});
        assert_ne!(skipped["source"], used["source"]);
        let (key, mut parts, base) = if partial {
            submit(&m, &mut game, Runner, &json!({"key":first})).unwrap();
            let (restored, base) = resume(&game, Some(&parent));
            game = restored;
            assert_eq!(
                board::view(&game, Runner)["funding"]["sources"][0]["assigned"],
                0
            );
            (offer(&m, &game, 1), vec![used, pool], base)
        } else {
            (first, vec![skipped, used, pool], parent)
        };
        // Compare the signed individual answers from this same checkpoint.
        // The pool contribution is forced and must consume no extra key.
        let mut individual = game.clone();
        if !partial {
            let skip = offer(&m, &individual, 0);
            submit(&m, &mut individual, Runner, &json!({"key":skip})).unwrap();
        }
        let spend = offer(&m, &individual, 1);
        submit(&m, &mut individual, Runner, &json!({"key":spend})).unwrap();

        let mut reversed = game.clone();
        let split = |parts: &[Value]| json!({"key":format!("fund/{key}"),"fundingPlan":parts});
        let recorded = |game: &ManualMatch, parts: &[Value]| {
            use crate::native::matches::playback::Detail;
            let command = Request::parse(Runner, &split(parts))
                .unwrap()
                .resolve(&m, game, Runner)
                .unwrap();
            let selected = command.selected().unwrap();
            Detail::ordinary(game.trusted_game(), Runner, &selected, "pay", &Value::Null)
                .unwrap()
                .movement("runner")
        };
        let movement = recorded(&game, &parts);
        assert_eq!(movement["kind"], "pay");
        let paid = std::iter::once(&movement)
            .chain(movement["remaining"].as_array().unwrap())
            .filter(|entry| entry["credits"] != 0)
            .map(|entry| {
                (
                    entry["account"].clone(),
                    entry["source"]["uid"].clone(),
                    entry["credits"].clone(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            paid,
            [
                (json!("card"), sources[1]["uid"].clone(), json!(1)),
                (json!("pool"), Value::Null, json!(1)),
            ]
        );
        submit(&m, &mut game, Runner, &split(&parts)).unwrap();
        parts.reverse();
        assert_eq!(recorded(&reversed, &parts), movement);
        submit(&m, &mut reversed, Runner, &split(&parts)).unwrap();
        assert_eq!(game.revision(), individual.revision());
        for seat in [Runner, Corp] {
            assert_eq!(game.view(seat), individual.view(seat));
            assert_eq!(game.view(seat), reversed.view(seat));
        }
        let (search, _) = resume(&game, Some(&base));
        let g = search.trusted_game();
        assert_eq!(g.rig.len(), 2);
        assert_eq!(
            (g.rig[0].credits, g.rig[1].credits, g.runner.credits),
            (1, 0, 2)
        );
        assert_eq!(g.runner.discard.len(), 1);
        assert_eq!(g.runner.discard[0].id.name(), "self_modifying_code");
        assert!(
            board::menu(&m, &search, Runner)
                .iter()
                .any(|a| a["id"] == "mantle")
        );
    }
}

#[test]
fn invalid_splits_cannot_replace_an_assignment_or_change_the_pending_decision() {
    let m = fixture();
    let mut game = activate();
    let initial = offer(&m, &game, 1);
    submit(&m, &mut game, Runner, &json!({"key":initial})).unwrap();
    let (mut game, _) = resume(&game, None);
    let key = offer(&m, &game, 0);
    let before = board::view(&game, Runner);
    let sources = &before["funding"]["sources"];
    let assigned = json!({"source":sources[0]["uid"],"amount":1});
    let skip = json!({"source":sources[1]["uid"],"amount":0});
    let pool = json!({"source":"pool","amount":1});
    let valid = json!({"key":format!("fund/{key}"),"fundingPlan":[skip,pool]});
    let revision = game.revision();
    let mut invalid = vec![
        json!([]),
        json!([pool]),
        json!([skip, skip]),
        json!([skip,{"source":"run","amount":1}]),
        json!([{"source":assigned["source"],"amount":0},pool]),
        json!([assigned, skip, pool]),
        json!([{"source":skip["source"],"amount":1},{"source":"pool","amount":0}]),
    ];
    for amount in [json!(-1), json!(0), json!(0.5), json!(2), Value::Null] {
        invalid.push(json!([skip,{"source":"pool","amount":amount}]));
    }
    for parts in invalid {
        let frame = json!({"key":valid["key"],"fundingPlan":parts});
        assert!(submit(&m, &mut game, Runner, &frame).is_err());
    }
    assert!(submit(&m, &mut game, Corp, &valid).is_err());
    for frame in [
        json!({"key":"funding","fundingPlan":[skip,pool]}),
        json!({"key":valid["key"],"fundingPlan":[skip,pool],"pickKeys":[key]}),
        json!({"key":format!("fund/{initial}"),"fundingPlan":[skip,pool]}),
    ] {
        assert!(submit(&m, &mut game, Runner, &frame).is_err());
    }
    assert_eq!(game.revision(), revision);
    assert_eq!(board::view(&game, Runner), before);
    submit(&m, &mut game, Runner, &valid).unwrap();
    let g = game.trusted_game();
    assert_eq!(
        (g.rig[0].credits, g.rig[1].credits, g.runner.credits),
        (0, 1, 2)
    );
    assert!(submit(&m, &mut game, Runner, &valid).is_err());
}

#[test]
fn funding_advice_reserves_installed_stealth_after_a_mid_run_search_and_resume() {
    use trace7_live::manual::RunnerChoice;
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"funding","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["afterimage"]},
        "rig":[{"id":"mantle","counters":{"credit":1}},"self_modifying_code",{"id":"methuselah","counters":{"credit":2}}]
    })).unwrap();
    game.set_manual_funding([true; 2]);
    let g = game.trusted_game();
    let code = g.rig[1].uid;
    let found = g.runner.deck[0].uid;
    let step = |game: &mut ManualMatch, action: Action| {
        for _ in 0..8 {
            let seat = game.trusted_game().side;
            let menu = game.menu(seat);
            let i = menu.iter().position(|a| seat == Runner && *a == action);
            let next = i
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap_or_else(|| panic!("missing {action:?}: {menu:?}"));
            game.apply(seat, game.revision(), next).unwrap();
            if i.is_some() {
                return;
            }
        }
        panic!("missing {action:?}");
    };
    step(&mut game, Action::Run("hq".into()));
    step(
        &mut game,
        Action::Ability {
            uid: code,
            index: 0,
        },
    );
    for _ in 0..2 {
        step(&mut game, Action::Funding(0));
    }
    assert_eq!(game.trusted_game().runner.credits, 6);
    step(&mut game, Action::Runner(RunnerChoice::Pick(found)));
    if game
        .menu(Runner)
        .contains(&Action::Runner(RunnerChoice::Keep))
    {
        step(&mut game, Action::Runner(RunnerChoice::Keep));
    }
    for g in [&game, &resume(&game, None).0] {
        let observation = g.observation(Runner).unwrap();
        let i = trace7_ai::choose(&observation, 2).unwrap();
        assert_eq!(g.menu(Runner)[i], Action::Funding(0));
        let funding = &g.view(Runner).unwrap()["funding"];
        assert_eq!(funding["cost"], 4);
        assert_eq!(funding["sources"][0]["suggested"], 0);
        assert!(g.view(Corp).unwrap()["funding"].is_null());
    }
}
