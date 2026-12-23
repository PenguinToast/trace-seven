//! The menu identifies modes and physical sources independently of captions.
use super::{pilot::Pilot, *};
use serde_json::json;
use trace7_rules::{Action, id};

fn activate(p: &mut Pilot, source: &str) {
    let legal = p.game.actions();
    let view = p.game.observe(p.game.side, &legal).unwrap();
    let menu = legal
        .into_iter()
        .zip(view.offers)
        .filter_map(|(a, o)| (o.id == id(source).ok() && o.kind == "ability").then_some(a))
        .collect::<Vec<_>>();
    assert_eq!(menu.len(), 2, "{menu:?}");
    let choose = |menu: &[Action]| {
        let v = p.game.observe(p.game.side, menu).unwrap();
        let decision = decide(&v, &Memory::default(), p.context()).unwrap();
        menu[decision.index].clone()
    };
    let action = choose(&menu);
    let reordered = [menu[1].clone(), menu[0].clone()];
    assert_eq!(action, choose(&reordered));
    p.apply(action);
    for _ in 0..5 {
        if p.game.phase == trace7_rules::Phase::Action {
            break;
        }
        if p.game.actions().contains(&Action::Continue) {
            p.pass();
        } else {
            p.apply(p.game.actions()[0].clone());
        }
    }
}

#[test]
fn a_tag_deck_accepts_a_tag_for_the_larger_cash_out() {
    let mut p = Pilot::open(
        json!({"side":"runner","clicks":4,"rig":["friend_of_a_friend","manuel_lattes_de_moura"],
      "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
      "runner":{"identity":"the_catalyst_convention_breaker","credits":1,"deck":vec!["sure_gamble";8]}}),
    );
    p.until_action();
    let uid = p.game.rig[0].uid;
    activate(&mut p, "friend_of_a_friend");
    assert_eq!(p.game.runner.credits, 10);
    assert_eq!(p.game.runner.tags, 1);
    assert!(p.game.runner.discard.iter().any(|c| c.uid == uid));
}

#[test]
fn five_power_counters_buy_the_return_and_the_larger_payout() {
    let mut p = Pilot::open(json!({"side":"corp","clicks":4,"rig":["daily_casts"],
      "corp":{"identity":"the_syndicate_profit_over_principle","credits":1,"deck":vec!["hedge_fund";8]},
      "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
      "servers":[{"id":"remote1","root":[{"id":"working_prototype","rezzed":true,"counters":{"power":5}}]}]}));
    p.until_action();
    let uid = p.game.rig[0].uid;
    activate(&mut p, "working_prototype");
    assert_eq!(p.game.corp.credits, 7);
    let source = p
        .game
        .servers
        .iter()
        .flat_map(|s| &s.root)
        .find(|c| c.id == id("working_prototype").unwrap())
        .unwrap();
    assert_eq!(source.power, 0);
    assert_eq!(p.game.runner.deck[0].uid, uid);
}

#[test]
fn the_large_operation_payout_outweighs_the_publicity() {
    let mut p = Pilot::open(json!({"side":"corp","clicks":4,
      "corp":{"identity":"the_syndicate_profit_over_principle","credits":7,"hand":["vulture_fund"],"deck":vec!["hedge_fund";8]},
      "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]}}));
    p.until_action();
    let source = p.game.corp.hand[0].uid;
    p.step();
    assert!(p.game.corp.discard.iter().any(|c| c.uid == source));
    assert_eq!(p.game.corp.credits, 14);
    assert_eq!(p.game.bad_pub, 1);
}
