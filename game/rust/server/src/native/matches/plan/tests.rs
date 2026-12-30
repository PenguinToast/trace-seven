use super::*;
use serde_json::json;

#[test]
fn a_signed_destination_has_the_same_stops_as_two_timed_choices() {
    use super::super::{Timing, selective::restore};
    use Side::{Corp, Runner};
    use trace7_live::manual::RunnerChoice;
    crate::native::KEY.get_or_init(|| [42; 32]);
    let m: Match = serde_json::from_value(json!({
        "id":"quoted", "title":"Route", "seed":"seed", "at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":crate::native::matches::test_seats()
    }))
    .unwrap();
    for manual in [false, true] {
        for taxed in [false, true] {
            let identity = if taxed {
                "earth_station_sea_headquarters"
            } else {
                "the_syndicate_profit_over_principle"
            };
            let mut game = ManualMatch::from_puzzle(&json!({
                "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
                "corp":{"identity":identity,"credits":5,"deck":["hedge_fund"]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["jailbreak"]},
                "servers":[{"id":"hq","ice":["palisade"]}]
            })).unwrap();
            let mut timing = if manual {
                Timing::manual()
            } else {
                Timing::smart()
            };
            timing.update(Runner, "stop/initiation/always").unwrap();
            timing.configure(&mut game);
            timing.settle(&mut game).unwrap();
            while !game
                .menu(Runner)
                .iter()
                .any(|a| matches!(a, Action::Play { .. }))
            {
                let side = game.trusted_game().side;
                let pass = game
                    .menu(side)
                    .iter()
                    .position(|a| *a == Action::Continue)
                    .unwrap();
                game.apply(side, game.revision(), pass).unwrap();
                timing.settle(&mut game).unwrap();
            }
            let menu = board::menu(&m, &game, Runner);
            let i = menu.iter().position(|a| a["id"] == "jailbreak").unwrap();
            let key = menu[i]["key"].as_str().unwrap();
            let frame = json!({"key":format!("run/{key}"),"runServer":"hq"});
            let mut ordinary = restore(&game);
            let mut direct = timing.clone();
            ordinary.apply(Runner, ordinary.revision(), i).unwrap();
            direct.settle_move(&mut ordinary, Some(Runner)).unwrap();
            let hq = ordinary
                .menu(Runner)
                .iter()
                .position(|a| matches!(a, Action::Runner(RunnerChoice::Run(name)) if name == "hq"))
                .unwrap();
            ordinary.apply(Runner, ordinary.revision(), hq).unwrap();
            direct.settle_move(&mut ordinary, Some(Runner)).unwrap();

            let choice = Request::parse(Runner, &frame)
                .unwrap()
                .resolve(&m, &game, Runner)
                .unwrap();
            choice
                .apply_scripted(&mut game, Runner, &mut timing)
                .unwrap();
            assert_eq!(game.revision(), ordinary.revision());
            for side in [Runner, Corp] {
                assert_eq!(game.menu(side), ordinary.menu(side));
                assert_eq!(game.view(side), ordinary.view(side));
            }
            let state = game.trusted_game();
            assert_eq!(state.runner.credits, 5);
            assert_eq!(state.runner.clicks, 3);
            if taxed {
                assert!(state.run.is_none());
                for yes in [true, false] {
                    let mut branch = restore(&game);
                    let answer = branch
                        .menu(Runner)
                        .iter()
                        .position(|a| *a == Action::Runner(RunnerChoice::Confirm(yes)))
                        .unwrap();
                    branch.apply(Runner, branch.revision(), answer).unwrap();
                    assert_eq!(
                        branch.trusted_game().runner.credits,
                        if yes { 4 } else { 5 }
                    );
                    assert_eq!(branch.trusted_game().run.is_some(), yes);
                }
            } else {
                assert_eq!(state.run.as_ref().unwrap().server, "hq");
            }
        }
    }
}

#[test]
fn grouped_rez_authenticates_every_key_against_one_private_menu() {
    use Side::{Corp, Runner};
    crate::native::KEY.get_or_init(|| [42; 32]);
    let mut m: Match = serde_json::from_value(json!({
        "id":"priority", "title":"Priority", "seed":"seed", "at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":crate::native::matches::test_seats()
    }))
    .unwrap();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"priority", "target":{"kind":"points"}, "side":"corp", "clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","ice":[{"id":"ice_wall","rezzed":false},
            {"id":"ice_wall","rezzed":false},{"id":"enigma","rezzed":false}],
            "root":[{"id":"reboot_priority_requisition","counters":{"advancement":5}}]}]
    }))
    .unwrap();
    let score = game
        .menu(Corp)
        .iter()
        .position(|a| matches!(a, Action::Score(_)))
        .unwrap();
    game.apply(Corp, game.revision(), score).unwrap();
    let stale = board::menu(&m, &game, Corp);
    m.branch += 1;
    let menu = board::menu(&m, &game, Corp);
    let [a, b, c, pass] = [0, 1, 2, 3].map(|i| menu[i]["key"].as_str().unwrap());
    let submit = |side, game: &mut ManualMatch, keys: Value| -> Result<()> {
        let frame = json!({"key":format!("pick/{a}"),"pickKeys":keys});
        let choice = Request::parse(side, &frame)?.resolve(&m, game, side)?;
        choice.apply(game, side)
    };
    let before = game.revision();
    for invalid in [
        json!([a, a]),
        json!([a, b, c]),
        json!([a, pass]),
        json!([a, stale[1]["key"]]),
    ] {
        assert!(submit(Corp, &mut game, invalid).is_err());
    }
    assert!(submit(Runner, &mut game, json!([a, b])).is_err());
    assert_eq!(game.revision(), before);
    submit(Corp, &mut game, json!([a, b])).unwrap();
    assert_eq!(game.revision(), before + 1);
    let state = game.trusted_game();
    let ice = &state.server("remote1").unwrap().ice;
    assert_eq!(ice.iter().filter(|p| p.rezzed).count(), 2);
}

#[test]
fn keeping_a_turn_pass_authenticates_the_exact_smart_offer_and_cancels_privately() {
    use super::super::Timing;
    use Side::{Corp, Runner};
    crate::native::KEY.get_or_init(|| [42; 32]);
    let mut m: Match = serde_json::from_value(json!({
        "id":"pass", "title":"Pass", "seed":"seed", "at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":crate::native::matches::test_seats()
    }))
    .unwrap();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"pass","target":{"kind":"points"},"side":"corp","active":"runner","clicks":0,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":["nico_campaign"]}]
    }))
    .unwrap();
    let mut timing = Timing::smart();
    timing.configure(&mut game);
    timing.settle(&mut game).unwrap();
    let index = game
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::EndTurn)
        .unwrap();
    game.apply(Runner, game.revision(), index).unwrap();
    timing.settle(&mut game).unwrap();
    let menu = board::menu(&m, &game, Corp);
    let pass = menu.iter().find(|a| a["keepTurnPass"] == true).unwrap();
    let rez = menu.iter().find(|a| a["kind"] == "rez").unwrap();
    let plan = |action: &Value| {
        json!({
            "key":format!("keep-turn/{}",action["key"].as_str().unwrap()),"keepTurnPass":true
        })
    };
    let frame = plan(pass);
    let request = || Request::parse(Corp, &frame).unwrap();
    assert!(Request::parse(Corp, &json!({"key":frame["key"]})).is_err());
    assert!(Request::parse(Corp, &json!({"key":pass["key"],"keepTurnPass":true})).is_err());
    assert!(
        Request::parse(Corp, &plan(rez))
            .unwrap()
            .resolve(&m, &game, Corp)
            .is_err()
    );
    assert!(request().resolve(&m, &game, Runner).is_err());
    m.branch += 1;
    assert!(request().resolve(&m, &game, Corp).is_err());
    m.branch -= 1;
    for key in ["puzzle", "lesson"] {
        m.settings.insert(key.into(), "restricted".into());
        assert!(request().resolve(&m, &game, Corp).is_err());
        assert!(
            board::menu(&m, &game, Corp)
                .iter()
                .all(|a| a.get("keepTurnPass").is_none())
        );
        m.settings.remove(key);
    }
    game.set_start_smart([false; 2]);
    assert!(request().resolve(&m, &game, Corp).is_err());
    game.set_start_smart([true; 2]);
    let choice = request().resolve(&m, &game, Corp).unwrap();
    choice.apply(&mut game, Corp).unwrap();
    assert_eq!(game.trusted_game().kept_turns(Corp), ["corp"]);
    assert!(game.trusted_game().kept_turns(Runner).is_empty());
    assert!(board::view(&game, Corp).get("turnPasses").is_none());
    let mut restored = game.clone();
    let before = game.revision();
    assert!(timing.forget(&mut game, Runner, Corp).is_err());
    timing.forget(&mut game, Corp, Corp).unwrap();
    assert!(timing.forget(&mut game, Corp, Corp).is_err());
    let pending: Timing = serde_json::from_value(json!(timing)).unwrap();
    pending.resume_pending(&mut restored).unwrap();
    assert_eq!(restored.revision(), before);
    assert!(restored.trusted_game().kept_turns(Corp).is_empty());
    assert_eq!(
        board::menu(&m, &game, Runner),
        board::menu(&m, &restored, Runner)
    );
    assert_eq!(json!(pending.committed()), json!(Timing::smart()));
}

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
    let choice = Choice::planned(&game, Side::Corp, 0, plan).unwrap();
    assert!(choice.apply(&mut game, Side::Corp).is_err());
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
                Choice::planned(
                    &game,
                    side,
                    index,
                    Plan::Discards(vec![game.trusted_game().uid(uids[0]); count])
                )
                .unwrap()
                .apply(&mut game, side)
                .is_err()
            );
            assert_eq!(game.revision(), before);
            let keep = uids[count..].to_vec();
            Choice::planned(
                &game,
                side,
                index,
                Plan::Discards(
                    uids[..count]
                        .iter()
                        .rev()
                        .map(|slot| game.trusted_game().uid(*slot))
                        .collect(),
                ),
            )
            .unwrap()
            .apply(&mut game, side)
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
        "revision":5,"branch":0,"head":5,"score":{},"seats":crate::native::matches::test_seats()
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
        choice.apply(game, side)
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
    assert!(!restored.trusted_game().requires_schedule_reader());
}

#[test]
fn next_click_is_private_until_both_passes_and_dies_on_cancellation_or_a_response() {
    use Side::{Corp, Runner};
    crate::native::KEY.get_or_init(|| [42; 32]);
    let mut m: Match = serde_json::from_value(json!({
        "id":"queue", "title":"Queue", "seed":"seed", "at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":crate::native::matches::test_seats()
    }))
    .unwrap();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"queue","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble"]},
        "servers":[{"id":"remote1","root":["nico_campaign"]}]
    }))
    .unwrap();
    let options = |m: &Match, g: &ManualMatch, side| {
        let mut out = json!({});
        m.expose_clicks(g, side, &mut out);
        out
    };
    let active = options(&m, &game, Runner);
    assert_eq!(options(&m, &game, Corp), json!({}));
    let gain = active["nextActions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["kind"] == "credit")
        .unwrap();
    let frame = json!({"key":gain["key"]});
    let request = || Request::parse(Runner, &frame).unwrap();
    assert!(request().start(&mut m, &game, Corp).is_err());
    m.branch += 1;
    assert!(request().start(&mut m, &game, Runner).is_err());
    m.branch -= 1;
    m.head += 1;
    assert!(request().start(&mut m, &game, Runner).is_err());
    m.head -= 1;
    let invalid = json!({"key":format!("host/{}",gain["key"].as_str().unwrap()), "rigHost":"no"});
    assert!(
        Request::parse(Runner, &invalid)
            .unwrap()
            .start(&mut m, &game, Runner)
            .is_err()
    );
    let pass = request().start(&mut m, &game, Runner).unwrap();
    assert_eq!(*pass.action(), Action::Continue);
    pass.apply(&mut game, Runner).unwrap();
    m.head += 1;
    assert!(m.after_pass(&game, true).is_none());
    assert_eq!(game.trusted_game().runner.credits, 5);
    assert_eq!(options(&m, &game, Corp), json!({}));
    assert_eq!(options(&m, &game, Runner)["nextAction"], *gain);
    let saved = serde_json::to_value(&m).unwrap();
    let restore = || serde_json::from_value::<Match>(saved.clone()).unwrap();

    let mut corrupt = saved.clone();
    corrupt["nextAction"]["plan"] = json!("PassOnApproach");
    assert!(serde_json::from_value::<Match>(corrupt).is_err());
    let mut cancelled = restore();
    assert!(cancelled.cancel_click(Corp).is_err());
    cancelled.cancel_click(Runner).unwrap();
    assert_eq!(options(&cancelled, &game, Runner), json!({}));
    // Only a genuine change to the expected response invalidates this
    // free click. Setting an explicit default can still update the account.
    for (key, remains) in [
        ("stop/response/smart", true),
        ("stop/payment/always", true),
        ("stop/movement/always", true),
        ("hold", false),
        ("windows", false),
        ("stop/response/always", false),
    ] {
        let mut table = restore();
        let mut waiting = game.clone();
        let mut timing = super::super::Timing::smart();
        let setting = timing.preference(Runner, key).unwrap().unwrap();
        timing
            .apply_private(&mut table, &mut waiting, Runner, setting)
            .unwrap();
        if key == "stop/response/smart" {
            assert_eq!(setting.account_patch(), Some(json!({"response":"smart"})));
        }
        assert_eq!(table.queued_for(Runner), remains, "{key}");
        assert_eq!(waiting.trusted_game().side, Corp);
        assert_eq!(waiting.revision(), game.revision());
        assert_eq!(waiting.trusted_game().runner.credits, 5);
        assert_eq!(options(&table, &waiting, Corp), json!({}));
    }
    let mut reply = restore();
    let mut changed = game.clone();
    let rez = changed
        .menu(Corp)
        .iter()
        .position(|a| matches!(a, Action::Rez { .. }))
        .unwrap();
    changed.apply(Corp, changed.revision(), rez).unwrap();
    assert!(reply.after_pass(&changed, false).is_none());
    let pass = game
        .menu(Corp)
        .iter()
        .position(|a| *a == Action::Continue)
        .unwrap();
    game.apply(Corp, game.revision(), pass).unwrap();
    assert!(cancelled.after_pass(&game, true).is_none());
    assert!(reply.after_pass(&game, true).is_none());
    let mut recovered = restore();
    let (side, click) = recovered.after_pass(&game, true).unwrap();
    assert_eq!(side, Runner);
    assert_eq!(*click.action(), Action::Credit);
    assert!(recovered.after_pass(&game, true).is_none());
    click.apply(&mut game, Runner).unwrap();
    assert_eq!(game.trusted_game().runner.credits, 6);
}
mod parity;
