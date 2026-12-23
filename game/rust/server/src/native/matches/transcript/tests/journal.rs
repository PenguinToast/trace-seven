//! Check causal receipts after a real save/resume, including player-specific
//! offsets. A board total alone cannot establish which payment paid for what.
use super::{ManualMatch, Value, json, outcome, perspective, submit, submit_as};
use trace7_live::manual::{
    Action, Side,
    Side::{Corp, Runner},
};

pub(super) fn seats(views: &[Value; 2]) -> [Value; 4] {
    ["corp", "runner", "public", "omni"].map(|seat| perspective::project(views, seat).unwrap())
}

fn event<'a>(view: &'a Value, kind: &str) -> &'a Value {
    view["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == kind)
        .unwrap_or_else(|| panic!("missing {kind} in {}", view["events"]))
}

#[test]
fn private_caption_offsets_cannot_change_the_winning_play_or_its_parent() {
    let finish = |captions| {
        let views = outcome::finish_after("backroom_machinations", false, captions, [5; 2]);
        assert_eq!(views[0]["winCondition"], "points");
        seats(&views).map(|view| {
            assert_eq!(view["winner"], "corp");
            assert!(view.get("agendaWin").is_none());
            let play = event(&view, "play");
            let added = event(&view, "addToScore");
            assert_eq!(play["action"]["uid"], play["uid"]);
            assert_eq!(added["action"], play["action"]);
            assert_eq!(view["resultAction"], play["action"]);
            assert_eq!(
                view["resultCause"],
                json!({"kind":"event","event":added["eventId"]})
            );
            assert_eq!(
                added["cause"],
                json!({"kind":"card","id":"backroom_machinations",
                "uid": play["uid"],"playEvent":play["eventId"]})
            );
            json!([view["resultAction"], view["resultCause"], added["cause"]])
        })
    };
    assert_eq!(finish(0), finish(2));
}

#[test]
fn a_failed_draw_keeps_the_attempted_quantity_and_source_in_all_perspectives() {
    let views = outcome::finish_after("sprint", false, 1, [8; 2]);
    assert_eq!(views[0]["winCondition"], "exhaustion");
    for view in seats(&views) {
        let play = event(&view, "play");
        assert_eq!(view["failedDraw"], 3);
        assert_eq!(
            view["resultCause"],
            json!({"kind":"card","id":"sprint",
            "uid":play["uid"],"playEvent":play["eventId"]})
        );
    }
}

#[test]
fn the_final_counter_owns_the_result_for_delayed_points_and_a_reduced_goal() {
    for winner in [Runner, Corp] {
        let (print, position) = if winner == Runner {
            (
                "project_vacheron",
                json!({
                    "id":"quoted","side":"runner","active":"corp","clicks":0,"target":{"kind":"points"},
                    "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
                    "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                        "scored":["offworld_office","offworld_office",{"id":"project_vacheron","counters":{"agenda":1}}]}
                }),
            )
        } else {
            (
                "issuaq_adaptics_sustaining_diversity",
                json!({
                    "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
                    "corp":{"identity":"issuaq_adaptics_sustaining_diversity","credits":5,
                        "scored":["offworld_office","offworld_office"],"deck":["hedge_fund"]},
                    "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
                    "servers":[{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}]}]
                }),
            )
        };
        let mut game = ManualMatch::from_puzzle(&position).unwrap();
        let g = game.trusted_game();
        let source = if winner == Runner {
            &g.runner.scored[2]
        } else {
            &g.corp.identity
        };
        let uid = g.handle(source);
        let mut result = None;
        for _ in 0..12 {
            let options = game.menu(game.trusted_game().side);
            let action = options
                .iter()
                .find(|a| matches!(a, Action::Score(_)))
                // Offworld Office and the identity have simultaneous
                // reactions. Like the TS exercise, choose the first offer.
                .or_else(|| {
                    options
                        .iter()
                        .find(|a| game.trusted_game().ordered_event(a).is_some())
                })
                .or_else(|| {
                    options
                        .iter()
                        .find(|a| matches!(a, Action::Continue | Action::EndTurn))
                })
                .unwrap_or_else(|| panic!("{print} stalled in {options:?}"))
                .clone();
            let rows = submit(&mut game, action);
            if game.trusted_game().winner.is_some() {
                result = Some(rows);
                break;
            }
        }
        let result = result.expect("counter should decide the match");
        for v in seats(&result) {
            assert_eq!(v["winner"], winner.name());
            assert!(v.get("agendaWin").is_none());
            let counter = v["boardReceipts"]
                .as_array()
                .unwrap()
                .iter()
                .rfind(|r| r["kind"] == "counter" && r["uid"] == uid)
                .unwrap();
            assert_eq!(
                v["resultCause"],
                json!({"kind":"event","event":counter["event"]})
            );
            let parent = v["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["eventId"] == counter["event"])
                .unwrap();
            assert_eq!(parent["cause"], json!({"kind":"card","id":print,"uid":uid}));
            assert_eq!(counter["action"]["uid"], uid);
            assert_eq!(v["resultAction"], counter["action"]);
        }
    }
}

fn ready(game: &mut ManualMatch) {
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        if !game.menu(actor).contains(&Action::Continue) {
            break;
        }
        submit(game, Action::Continue);
    }
}

fn fixture(side: Side, hand: &[&str], rig: Value, servers: Value) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","side":side,"clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"hand":hand,
            "discard":["seamless_launch"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,
            "deck":["sure_gamble","diesel","carmen","diesel","unity","jailbreak"]},
        "rig":rig,"servers":servers
    }))
    .unwrap();
    ready(&mut game);
    game
}

fn play(game: &mut ManualMatch) -> [Value; 2] {
    let action = game
        .menu(Corp)
        .iter()
        .find(|a| matches!(a, Action::Play { .. }))
        .unwrap()
        .clone();
    submit_as(game, action, "play")
}

fn caption<'a>(view: &'a Value, receipt: &Value) -> &'a str {
    let at = receipt["owner"].as_u64().unwrap() as usize;
    view["log"][at - 1].as_str().unwrap()
}

fn ledger(view: &Value) -> &[Value] {
    let entries = view["resources"].as_array().unwrap();
    for row in entries {
        assert_eq!(row["cause"]["kind"], "event");
        let owner = view["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["eventId"] == row["cause"]["event"])
            .unwrap();
        assert_eq!(row["owner"], owner["at"]);
        assert_eq!(row["action"], owner["action"]);
    }
    entries
}

#[test]
fn the_operation_cost_and_payout_share_the_play_then_a_basic_credit_starts_a_new_ledger() {
    let mut game = fixture(Corp, &["hedge_fund"], json!([]), json!([]));
    let payout = play(&mut game);
    assert_eq!(payout[0]["resources"], payout[1]["resources"]);
    for v in &payout {
        let play = event(v, "play");
        assert_eq!(play["action"]["uid"], play["uid"]);
        let [paid, gain] = ledger(v) else {
            panic!("wrong ledger")
        };
        for row in [paid, gain] {
            assert_eq!(row["side"], "corp");
            assert_eq!(row["kind"], "credits");
            assert_eq!(row["sourceId"], "hedge_fund");
            assert_eq!(row["source"], "Hedge Fund");
            assert_eq!(
                row["sourceMessage"],
                json!({"key":"@card","args":{"0":"Hedge Fund"}})
            );
            assert_eq!(row["action"], play["action"]);
        }
        assert_eq!(paid["amount"], -5);
        assert_eq!(paid["reason"], "paid");
        assert_eq!(paid["owner"], play["at"]);
        assert_eq!(caption(v, paid), "corp plays Hedge Fund");
        assert_eq!(caption(v, gain), "corp gains 9 credits · Hedge Fund");
        assert_eq!(gain["amount"], 9);
        assert_ne!(paid["owner"], gain["owner"]);
        assert_eq!(
            v["log"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|l| **l == "corp gains 9 credits · Hedge Fund")
                .count(),
            1
        );
    }
    ready(&mut game);
    let views = submit_as(&mut game, Action::Credit, "credit");
    for view in views {
        let [credit] = ledger(&view) else {
            panic!("one credit expected")
        };
        assert_eq!(credit["side"], "corp");
        assert_eq!(credit["amount"], 1);
        assert_eq!(credit["kind"], "credits");
        assert_eq!(credit["activation"], "credit");
        assert_eq!(credit["source"], "Gain credit");
        assert_eq!(credit["sourceMessage"], json!({"key":"Gain credit"}));
        assert_eq!(credit["owner"], view["logCount"]);
        assert_eq!(caption(&view, credit), "corp gains 1 credit");
    }
}

#[test]
fn the_final_withdrawal_retains_the_bank_and_the_pool_after_the_bank_leaves_play() {
    let mut game = fixture(
        Runner,
        &[],
        json!([{"id":"telework_contract","counters":{"credit":3}}]),
        json!([]),
    );
    let g = game.trusted_game();
    let uid = g.rig[0].uid;
    let handle = g.handle(&g.rig[0]);
    let views = submit_as(&mut game, Action::Ability { uid, index: 0 }, "ability");
    assert!(
        game.trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.uid == uid)
    );
    for v in &views {
        let [stored, credits] = ledger(v) else {
            panic!("missing a leg of the withdrawal")
        };
        assert_eq!(stored["kind"], "storedCredits");
        assert_eq!(stored["amount"], -3);
        assert_eq!(
            caption(v, stored),
            "runner gains 3 credits · Telework Contract"
        );
        assert_eq!(stored["bankUid"], handle);
        assert_eq!(stored["bank"], "Telework Contract");
        assert_eq!(stored["bankMessage"], stored["sourceMessage"]);
        assert_eq!(credits["kind"], "credits");
        assert_eq!(credits["amount"], 3);
        assert_eq!(credits["sourceUid"], handle);
        assert_eq!(credits["owner"], stored["owner"]);
        for r in [stored, credits] {
            assert_eq!(r["sourceId"], "telework_contract");
            assert_eq!(r["side"], "runner");
            assert_eq!(r["source"], "Telework Contract");
        }
    }
}

#[test]
fn two_advancements_appear_only_after_selecting_and_identify_the_played_copy() {
    let mut game = fixture(
        Corp,
        &["seamless_launch"],
        json!([]),
        json!([
            {"id":"remote1","root":["urtica_cipher"]},{"id":"remote2","root":["offworld_office"]}
        ]),
    );
    let g = game.trusted_game();
    let target = &g.server("remote1").unwrap().root[0];
    let uid = target.uid;
    let played = g.corp.hand[0].uid;
    let expected = json!([{"uid":g.handle(target),"amount":2,"source":{"uid":g.handle(&g.corp.hand[0]),"id":"seamless_launch"}}]);
    let before = play(&mut game);
    assert!(before[Runner as usize].get("advancements").is_none());
    let after = submit(&mut game, Action::Select(uid));
    let g = game.trusted_game();
    assert_eq!(g.piece(uid).unwrap().advancement, 2);
    assert!(g.corp.discard.iter().any(|p| p.uid == played));
    for v in after {
        assert_eq!(v["advancements"], expected);
    }
    ready(&mut game);
    assert!(
        submit_as(&mut game, Action::Credit, "credit")[Runner as usize]
            .get("advancements")
            .is_none()
    );
}

fn installed_resource(print: &str, clicks: u8) -> ManualMatch {
    // Pay the printed install cost first, so both activations begin with
    // the requested number of available clicks and a 30-credit pool.
    let price = trace7_live::manual::id(print).unwrap().card().cost.unwrap();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","side":"runner","clicks":clicks + 1,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
            "deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30 + price,
            "hand":[print],"deck":vec!["sure_gamble";8]}
    }))
    .unwrap();
    ready(&mut game);
    let install = game
        .menu(Runner)
        .iter()
        .find(|a| matches!(a, Action::Install { .. }))
        .unwrap()
        .clone();
    submit_as(&mut game, install, "install");
    ready(&mut game);
    let g = game.trusted_game();
    assert_eq!(g.runner.clicks, clicks);
    assert_eq!(g.runner.credits, 30);
    assert_eq!(g.rig[0].id.name(), print);
    game
}

#[test]
fn both_power_spends_draw_three_and_the_last_spend_trashes_the_copy() {
    let mut game = installed_resource("dr_nuka_vrolyck", 4);
    let uid = game.trusted_game().rig[0].uid;
    assert_eq!(game.trusted_game().rig[0].power, 2);
    for n in 1..=2 {
        ready(&mut game);
        let views = submit_as(&mut game, Action::Ability { uid, index: 0 }, "ability");
        let g = game.trusted_game();
        assert_eq!(g.runner.hand.len(), 3 * n);
        if n == 1 {
            assert_eq!(g.rig[0].power, 1);
        } else {
            assert!(g.runner.discard.iter().any(|p| p.uid == uid));
        }
        for view in views {
            let power = view["boardReceipts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["counter"] == "power")
                .unwrap();
            assert_eq!(power["amount"], -1);
            assert_eq!(power["action"]["id"], "dr_nuka_vrolyck");
        }
    }
    assert_eq!(game.trusted_game().runner.clicks, 2);
}

#[test]
fn three_click_resource_payment_and_self_trash_are_indivisible() {
    for clicks in [2, 3] {
        let mut game = installed_resource("rent_rioters", clicks);
        let uid = game.trusted_game().rig[0].uid;
        let activation = Action::Ability { uid, index: 0 };
        if clicks == 2 {
            assert!(
                !game
                    .menu(Runner)
                    .iter()
                    .any(|a| matches!(a,Action::Ability{uid:u,..} if *u==uid))
            );
            continue;
        }
        let views = submit_as(&mut game, activation, "ability");
        let g = game.trusted_game();
        assert_eq!(g.runner.clicks, 0);
        assert_eq!(g.runner.credits, 39);
        assert!(g.runner.discard.iter().any(|p| p.uid == uid));
        for v in views {
            let [payout] = ledger(&v) else {
                panic!("one payout expected")
            };
            assert_eq!(payout["sourceId"], "rent_rioters");
            assert_eq!(payout["amount"], 9);
        }
    }
}
