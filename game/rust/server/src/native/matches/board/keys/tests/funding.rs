use super::*;
use crate::native::matches::{board, plan::Request};
use serde_json::Value;
use trace7_live::manual::{Binding, Frame};

fn activate() -> ManualMatch {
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
            game.apply(side, game.revision(), i).unwrap();
            assert_eq!(game.trusted_game().funding.as_ref().unwrap().cost, 2);
            return game;
        }
        let i = menu.iter().position(|a| *a == Action::Continue).unwrap();
        game.apply(side, game.revision(), i).unwrap();
    }
    panic!("No search window")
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
        let mut reversed = game.clone();
        let split = |parts: &[Value]| json!({"key":format!("fund/{key}"),"fundingPlan":parts});
        submit(&m, &mut game, Runner, &split(&parts)).unwrap();
        parts.reverse();
        submit(&m, &mut reversed, Runner, &split(&parts)).unwrap();
        assert_eq!(game.view(Runner), reversed.view(Runner));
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
