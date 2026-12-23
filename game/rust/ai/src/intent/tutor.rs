//! tests/ai/tutorDiscovery.test.ts:97
use super::*;
use crate::{List, tests::pilot::Pilot};
use serde_json::json;
use trace7_rules::{Action, Phase, Side::Runner, id};

#[test]
fn search_for_the_missing_tool_and_buy_a_click_to_pay_for_the_winning_prize() {
    let mut deck = vec!["sure_gamble"; 8];
    deck.extend(["corroder", "mimic"]);
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":deck,"hand":["special_order","gordian_blade"]},
        "servers":[{"id":"remote1","ice":["ice_wall","enigma"],"root":["ikawah_project"]}],
        "rig":["all_nighter"]
    }));
    p.game.turn = 1;
    p.game.serial = 2;
    p.game.goal = 6;
    p.game.phase = Phase::Action;
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    p.game.runner.points = 3;
    p.own = List::from(
        [
            ("sure_gamble", 8),
            ("all_nighter", 1),
            ("special_order", 1),
            ("gordian_blade", 1),
            ("corroder", 1),
            ("mimic", 1),
        ]
        .map(|(n, m)| (id(n).unwrap(), m)),
    );
    let mut search = None;
    let mut actions = vec![];
    for _ in 0..128 {
        if p.game.winner.is_some() || p.game.active != Runner {
            break;
        }
        if p.game.side == Runner {
            let a = p.step();
            if let Some(Goal {
                want: Want::Tutor(target),
                ..
            }) = &p.memory.intent.goal
            {
                search = Some(*target);
            }
            actions.push((a.kind, a.id.map(|i| i.name())));
        } else {
            let menu = p.game.actions();
            p.apply(if menu.contains(&Action::Continue) {
                Action::Continue
            } else {
                menu[0].clone()
            });
        }
    }
    assert!(!matches!(
        p.memory.intent.goal,
        Some(Goal {
            want: Want::Tutor(_),
            ..
        })
    ));
    assert_eq!(search, Some(id("corroder").unwrap()), "{actions:?}");
    assert_eq!(p.game.winner, Some(Runner), "{actions:?}");
}
