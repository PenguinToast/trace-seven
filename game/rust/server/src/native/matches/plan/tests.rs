use super::*;
use serde_json::json;

#[test]
fn funding_requires_one_exact_pair_and_cannot_stand_in_for_an_ordinary_move() {
    let key = format!("0.{}", "a".repeat(43));
    let run = json!({"source":"run","amount":0});
    let pool = json!({"source":"pool","amount":5});
    let mut frame = json!({"key":format!("fund/{key}"),"fundingPlan":[pool,run]});
    let request = Request::parse(Side::Runner, &frame).unwrap();
    assert_eq!(request.key, key);
    let Submission::Direct(plan @ Plan::Funding(_)) = request.submission else {
        panic!("expected a funding split");
    };
    assert!(matches!(&plan, Plan::Funding(parts) if parts.len()==2));
    let mut game = super::super::fixed_game("unrelated", "starter");
    let before = game.view(Side::Corp);
    let choice = Choice { index: 0, plan };
    assert!(choice.apply(&mut game, Side::Corp, &Value::Null).is_err());
    assert_eq!(game.view(Side::Corp), before);
    for invalid in [
        json!([pool]),
        json!([pool, run, run]),
        json!([pool,{"source":"run","amount":-1}]),
        json!([pool,{"source":"run","amount":65536}]),
    ] {
        frame["fundingPlan"] = invalid;
        assert!(Request::parse(Side::Runner, &frame).is_err());
    }
    for key in ["concede", "windows", "funding"] {
        assert!(Request::parse(Side::Corp, &json!({"key":key,"trashInstalled":[]})).is_err());
    }
}

#[test]
fn discard_batch_uses_original_slots_and_rejects_repeat_before_end_turn() {
    let mut game = super::super::fixed_game("discard-batch", "starter");
    let side = Side::Corp;
    for _ in 0..30 {
        let actor = game.trusted_game().side;
        let menu = game.menu(actor);
        if let Some(index) = menu.iter().position(|a| *a == Action::EndTurn) {
            let offer = &game.acting_view(actor).unwrap()["actions"][index];
            let count = offer["discardCount"].as_u64().unwrap() as usize;
            assert!(count > 1);
            let before = game.revision();
            let hand = |game: &ManualMatch| {
                game.trusted_game()
                    .player(side)
                    .hand
                    .iter()
                    .map(|p| p.uid)
                    .collect::<Vec<_>>()
            };
            let uids = hand(&game);
            assert!(
                Choice {
                    index,
                    plan: Plan::Discards(vec![game.trusted_game().uid(uids[0]); count])
                }
                .apply(&mut game, side, offer)
                .is_err()
            );
            assert_eq!(game.revision(), before);
            let keep = uids[count..].to_vec();
            Choice {
                index,
                plan: Plan::Discards(
                    uids[..count]
                        .iter()
                        .rev()
                        .map(|slot| game.trusted_game().uid(*slot))
                        .collect(),
                ),
            }
            .apply(&mut game, side, offer)
            .unwrap();
            assert_eq!(hand(&game), keep);
            return;
        }
        let i = menu
            .iter()
            .position(|a| matches!(a, Action::Keep | Action::Continue | Action::Draw))
            .unwrap();
        game.apply(actor, game.revision(), i).unwrap();
    }
    panic!("missing end turn");
}

#[test]
fn trigger_plans_authenticate_the_whole_offer_for_one_seat_and_branch() {
    use Side::{Corp, Runner};
    use trace7_live::manual::Binding;
    crate::native::KEY.get_or_init(|| [42; 32]);
    let mut m: Match = serde_json::from_value(json!({
        "id":"order", "title":"Order", "seed":"seed", "at":10,
        "revision":5,"branch":0,"head":5,"score":null,"seats":{}
    }))
    .unwrap();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"income","target":{"kind":"points"},"side":"corp","active":"runner","clicks":0,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[
            {"id":"remote1","root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":9}}]},
            {"id":"remote2","root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":6}}]},
            {"id":"remote3","root":[{"id":"clearinghouse","rezzed":true,"counters":{"advancement":1}}]}
        ]
    })).unwrap();
    let opening = Binding {
        key: &[42; 32],
        id: "order",
        seed: "puzzle/income",
        formats: ["puzzle"; 2],
        step: 0,
    };
    let (_, parent) = opening.save_step(&game, &(), None).unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..12 {
        let side = game.trusted_game().side;
        let Some(i) = game
            .menu(side)
            .iter()
            .position(|a| matches!(a, Action::EndTurn | Action::Continue))
        else {
            break;
        };
        game.apply(side, game.revision(), i).unwrap();
    }
    let prior = board::menu(&m, &game, Corp);
    assert_eq!(prior.len(), 3);
    assert_eq!(prior[0]["triggerIncome"], 3);
    m.branch += 1;
    let menu = board::menu(&m, &game, Corp);
    let [a, b, trap] = [0, 1, 2].map(|i| menu[i]["key"].as_str().unwrap());
    let pick = |keys: Value| json!({"key":format!("pick/{b}"),"pickKeys":keys});
    let order = |keys: Value| json!({"key":format!("order/{trap}"),"orderKeys":keys});
    let submit = |side, game: &mut ManualMatch, frame: &Value| -> Result<()> {
        let choice = Request::parse(side, frame)?.resolve(&m, game, side)?;
        choice.apply(game, side, &Value::Null)
    };
    let before = game.revision();
    for invalid in [
        pick(json!([a, b])),
        pick(json!([b, prior[0]["key"]])),
        pick(json!([b, b])),
        pick(json!([b, trap])),
        order(json!([trap, b])),
        order(json!([trap, a, prior[1]["key"]])),
        json!({"key":a,"pickKeys":[a,b]}),
        json!({"key":format!("order/{trap}")}),
    ] {
        assert!(submit(Corp, &mut game, &invalid).is_err());
        assert_eq!(game.revision(), before);
        assert_eq!(board::menu(&m, &game, Corp), menu);
    }
    let valid = order(json!([trap, b, a]));
    assert!(submit(Runner, &mut game, &valid).is_err());
    let mut collected = game.clone();
    submit(Corp, &mut collected, &pick(json!([b, a]))).unwrap();
    assert_eq!(collected.revision(), before + 1);
    assert_eq!(collected.trusted_game().corp.credits, 11);
    submit(Corp, &mut game, &valid).unwrap();
    assert_eq!(game.revision(), before + 1);
    assert_eq!(game.trusted_game().corp.credits, 5);
    // Persist while the first source is asking a separate question.
    // Reopening the signed checkpoint must yield the same private order.
    let checkpoint = Binding { step: 6, ..opening };
    let (bytes, _) = checkpoint.save_step(&game, &(), Some(&parent)).unwrap();
    let frame = checkpoint.open_step(&bytes, Some(&parent)).unwrap();
    let (mut restored, ()) = checkpoint.resume_step(&frame).unwrap();
    for seat in [Corp, Runner] {
        assert_eq!(board::view(&restored, seat), board::view(&game, seat));
        assert_eq!(
            board::menu(&m, &restored, seat),
            board::menu(&m, &game, seat)
        );
    }
    assert_eq!(
        board::view(&game, Corp)["reaction"]["queued"][0]["uid"],
        menu[1]["card"]
    );
    assert!(
        board::view(&game, Runner)["reaction"]
            .get("queued")
            .is_none()
    );
    assert!(restored.cancel_order(Runner).is_err());
    restored.cancel_order(Corp).unwrap();
    assert!(!restored.trusted_game().has_schedule());
}
