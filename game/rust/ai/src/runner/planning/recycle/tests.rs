//! tests/ai/recycle.test.ts. Each forecast must survive live spending,
//! retrieval prompts, and exhaustion of the physical income source.
use super::*;
use crate::tests::pilot::Pilot;
use serde_json::{Value, json};
use trace7_rules::{Action, Phase, Side::Runner, id};

fn exhausted(reset: &str, credits: i64, clicks: i64, extra: Value) -> Pilot {
    let mut heap = vec!["sure_gamble"; 12];
    heap.push(reset);
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":clicks,
        "corp":{"identity":"jinteki_potential_unleashed","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":credits,
            "discard":heap,"hand":extra.get("hand").cloned().unwrap_or(json!([])),
            "deck":extra.get("deck").cloned().unwrap_or(json!([]))},
        "rig":extra.get("rig").cloned().unwrap_or(json!([])),
        "servers":extra.get("servers").cloned().unwrap_or(json!([]))
    }));
    p.game.phase = Phase::Action;
    p.game.turn = 1;
    p
}

fn forecast(p: &Pilot) -> Option<Recovery> {
    Seat::new(&p.observe(), &p.memory, p.context()).recover_stack()
}

fn play(p: &mut Pilot) {
    for _ in 0..36 {
        if p.game.active != Runner
            || p.game.winner.is_some()
            || p.game.phase == Phase::Action && p.game.runner.clicks == 0
        {
            return;
        }
        if p.game.phase == Phase::Response && p.game.can_combine() {
            p.game.combine().unwrap();
            continue;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            p.apply(Action::Continue)
        }
    }
    panic!("did not finish runner's action phase")
}

#[test]
fn finance_both_resets_via_return_to_grip_or_a_new_replay_install() {
    for target in ["levy_ar_lab_access", "ashen_epilogue"] {
        for via in ["deja_vu", "same_old_thing"] {
            let replay = via == "same_old_thing";
            let payout = if replay {
                "armitage_codebusting"
            } else {
                "easy_mark"
            };
            let mut p = if replay {
                exhausted(
                    target,
                    2,
                    4,
                    json!({"hand":[via],"rig":[{"id":payout,"counters":{"credit":12}}]}),
                )
            } else {
                exhausted(target, 3, 3, json!({"hand":[payout,via]}))
            };
            assert!(forecast(&p).is_none(), "{target} {via}");
            p.game.runner.credits += 1;
            let path = forecast(&p)
                .unwrap_or_else(|| panic!("{target} {via}"))
                .path;
            assert!(path.contains(&id(payout).unwrap()) && path.contains(&id(via).unwrap()));
            assert_eq!(path.last(), Some(&id(target).unwrap()));
            play(&mut p);
            assert_eq!(p.game.runner.hand.len(), 5, "{target} {via}");
            assert!(!p.game.runner.deck.is_empty());
            assert_eq!(p.game.runner.credits, 0);
        }
    }
}

#[test]
fn a_blocked_heap_or_exhausted_draw_cap_preserves_the_last_replay() {
    for block in ["blacklist", "genetics_pavilion"] {
        let mut p = exhausted(
            "levy_ar_lab_access",
            5,
            2,
            json!({
                "rig":["same_old_thing"],
                "deck":if block=="blacklist"{vec![]}else{vec!["sure_gamble";2]},
                "servers":[{"id":"remote1","root":[{"id":block,"rezzed":true}]}]
            }),
        );
        let source = p.game.rig[0].uid;
        if block == "genetics_pavilion" {
            p.game.draw(Runner, 2).unwrap();
            assert_eq!(p.observe().runner.draw_limit, Some(0));
        }
        assert!(forecast(&p).is_none());
        play(&mut p);
        assert!(p.game.rig.iter().any(|p| p.uid == source), "{block}");
    }
}

#[test]
fn two_almost_empty_accounts_pay_once_each_before_a_replay() {
    let payout = json!({"id":"armitage_codebusting","counters":{"credit":2}});
    let mut p = exhausted(
        "levy_ar_lab_access",
        1,
        4,
        json!({"rig":["same_old_thing",payout,payout]}),
    );
    let last = p.game.rig.pop().unwrap();
    assert!(forecast(&p).is_none());
    p.game.rig.push(last);
    assert_eq!(
        forecast(&p).unwrap().path,
        [
            "armitage_codebusting",
            "armitage_codebusting",
            "same_old_thing",
            "levy_ar_lab_access"
        ]
        .map(|s| id(s).unwrap())
    );
    play(&mut p);
    assert_eq!(p.game.runner.hand.len(), 5);
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn the_last_multi_draw_supplies_both_the_missed_funding_and_the_reset_tool() {
    let mut p = exhausted(
        "levy_ar_lab_access",
        4,
        4,
        json!({
            "hand":["diesel"],"deck":["sure_gamble","easy_mark","deja_vu"]
        }),
    );
    p.own = [
        ("levy_ar_lab_access", 1),
        ("diesel", 1),
        ("sure_gamble", 13),
        ("easy_mark", 1),
        ("deja_vu", 1),
    ]
    .map(|(name, n)| (id(name).unwrap(), n))
    .into();
    let found = forecast(&p).unwrap();
    assert_eq!(p.observe().offers[found.action].id, id("diesel").ok());
    assert_eq!(found.probability, 1.);
    assert!(
        found
            .sets
            .iter()
            .any(|s| s.contains(&id("easy_mark").unwrap()) && s.contains(&id("deja_vu").unwrap()))
    );
    play(&mut p);
    assert_eq!(p.game.runner.hand.len(), 5);
    assert!(p.game.runner.deck.len() > 3);
}
