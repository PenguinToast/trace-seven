//! tests/ai/runnerCombos.test.ts. The three-run objective rewards
//! success even when it costs every access.
use super::*;

fn board(deck: Value, position: Value) -> Pilot {
    let mut p = access_position(position);
    p.own = serde_json::from_value(deck).unwrap();
    p.opponent = List::from([(id("ice_wall").unwrap(), 3)]);
    p
}
fn walls(rezzed: bool) -> Vec<Value> {
    ["hq", "rd", "archives"]
        .map(|name| json!({"id":name,"ice":[{"id":"ice_wall","rezzed":rezzed}]}))
        .into()
}
fn finish_turn(p: &mut Pilot) {
    for _ in 0..96 {
        if p.game.winner.is_some() || p.game.active != Runner || p.game.phase == Phase::End {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            p.pass();
        }
    }
}

#[test]
fn removing_the_denial_reserves_all_three_credits_for_the_payoff() {
    let mut p = board(
        json!({"apocalypse":3,"ddos":3}),
        json!({
            "runner":{"credits":3,"hand":["apocalypse","sure_gamble"]},"rig":["ddos"],
            "servers":walls(false)
        }),
    );
    p.game.phase = Phase::Response;
    let denial = p.game.rig[0].uid;
    let event = p.game.runner.hand[0].uid;
    assert_eq!(p.step().id, Some(id("ddos").unwrap()));
    settle(&mut p);
    assert!(p.observe().runner.passage.outer_ice_block);
    finish_turn(&mut p);
    assert!(p.game.runner.discard.iter().any(|card| card.uid == denial));
    assert!(p.game.runner.discard.iter().any(|card| card.uid == event));
    assert_eq!(p.game.corp.discard.len(), 3);
}

#[test]
fn host_the_click_reserve_without_replacing_either_breaker() {
    let mut p = board(
        json!({"hyperdriver":3,"leprechaun":2}),
        json!({
            "runner":{"hand":["hyperdriver"]},"clicks":1,"rig":["mimic","corroder","leprechaun"]
        }),
    );
    let burst = p.game.runner.hand[0].uid;
    let host = p.game.rig[2].uid;
    p.step();
    settle(&mut p);
    assert_eq!(p.game.piece(burst).unwrap().host, Some(host));
    assert_eq!(p.observe().runner.memory, 3);
    p.game.runner.clicks = 4;
    p.game.phase = Phase::Start;
    p.game.side = Runner;
    settle(&mut p);
    assert_eq!(p.game.runner.clicks, 7);
    assert!(p.game.runner.removed.iter().any(|card| card.uid == burst));
}

#[test]
fn success_without_access_still_completes_the_three_run_turn() {
    let mut p = board(
        json!({"apocalypse":3,"eater":2}),
        json!({
            "runner":{"hand":["apocalypse","sure_gamble"]},"rig":["eater"],"servers":walls(true)
        }),
    );
    let event = p.game.runner.hand[0].uid;
    let eater = p.game.rig[0].uid;
    finish_turn(&mut p);
    assert!(p.game.runner.discard.iter().any(|card| card.uid == event));
    assert_eq!(p.game.corp.discard.len(), 3);
    assert!(!p.game.piece(eater).unwrap().faceup);
}

#[test]
fn discard_the_recurring_breaker_instead_of_the_last_payoff() {
    let mut p = board(
        json!({"apocalypse":3,"paperclip":2}),
        json!({
            "runner":{"hand":["apocalypse","paperclip","sure_gamble","legwork","ddos","dirty_laundry"]}
        }),
    );
    let payoff = p.game.runner.hand[0].uid;
    let tool = p.game.runner.hand[1].uid;
    p.game.phase = Phase::Discard;
    p.step();
    assert!(p.game.runner.discard.iter().any(|card| card.uid == tool));
    assert!(p.game.runner.hand.iter().any(|card| card.uid == payoff));
}

#[test]
fn develop_a_run_replacement_and_keep_going_when_breaking_denies_normal_access() {
    let mut p = board(
        json!({"eater":3,"keyhole":3}),
        json!({
          "runner":{"hand":["keyhole","keyhole","eater","eater"],"credits":12},
          "rig":["eater"],
          "corp":{"hand":[],"deck":["hedge_fund","offworld_office","hedge_fund"]},
          "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true},{"id":"ice_wall","rezzed":true}]}]
        }),
    );
    p.opponent.insert(id("offworld_office").unwrap(), 3);
    p.opponent.insert(id("hedge_fund").unwrap(), 3);
    assert_eq!(p.step().id, Some(id("keyhole").unwrap()));
    settle(&mut p);
    assert_eq!(p.step().id, Some(id("keyhole").unwrap()));
    settle(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == id("offworld_office").unwrap())
    );
    assert_eq!(p.game.runner.points, 0);
}

#[test]
fn a_known_agenda_requires_a_breaker_that_preserves_access() {
    let mut p = board(
        json!({"eater":3,"keyhole":3}),
        json!({
            "runner":{"credits":12,"hand":["sure_gamble"]},
            "corp":{"discard":[{"id":"offworld_office","faceup":true}]},
            "rig":["eater","keyhole"],
            "servers":[{"id":"archives","ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
    );
    p.game.runner.points = p.game.goal - 2;
    let a = p.pick();
    assert!(a.kind != "run" || a.server.as_deref() != Some("archives"));
}

#[test]
fn pay_a_stop_to_preserve_the_winning_access() {
    let mut p = board(
        json!({"eater":3,"keyhole":3}),
        json!({
            "runner":{"hand":["sure_gamble"],"credits":6},
            "corp":{"deck":["offworld_office"]},
            "rig":["eater"],
            "servers":[{"id":"rd","ice":[{"id":"pop_up_window","rezzed":true}]}]
        }),
    );
    p.opponent.insert(id("offworld_office").unwrap(), 3);
    p.opponent.insert(id("pop_up_window").unwrap(), 1);
    p.game.runner.points = p.game.goal - 2;
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn directly_steal_the_known_winner_with_a_replacement_installed() {
    let mut p = board(
        json!({"keyhole":2}),
        json!({"corp":{"deck":["offworld_office"]},"rig":["keyhole"]}),
    );
    p.opponent.insert(id("offworld_office").unwrap(), 3);
    p.game.runner.points = p.game.goal - 2;
    p.memory = p.memory.observed(&p.observe());
    p.memory
        .knowledge
        .remember_public(&["offworld_office"], &[]);
    p.step();
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn remove_the_matched_ice_even_if_the_breaker_costs_the_first_access() {
    let mut p = board(
        json!({"eater":3,"knifed":2}),
        json!({
            "runner":{"hand":["knifed","eater","eater"],"credits":8},
            "corp":{"hand":[],"deck":["offworld_office"]},
            "rig":["eater"],
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
    );
    p.opponent.insert(id("offworld_office").unwrap(), 3);
    assert_eq!(p.step().id, Some(id("knifed").unwrap()));
    settle(&mut p);
    assert!(p.game.server("rd").unwrap().ice.is_empty());
    assert_eq!(p.game.runner.points, 0);
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn pay_or_absorb_nonlethal_damage_instead_of_losing_a_known_access() {
    for wall in ["pup", "yagura"] {
        let mut p = board(
            json!({"eater":3}),
            json!({
                "runner":{"credits":4,"hand":vec!["sure_gamble";5]},
                "corp":{"discard":[{"id":"offworld_office","faceup":true}]},
                "rig":["eater"],
                "servers":[{"id":"archives","ice":[{"id":wall,"rezzed":true}]}]
            }),
        );
        p.opponent.insert(id("offworld_office").unwrap(), 1);
        p.game.runner.points = p.game.goal - 2;
        p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("archives"));
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn fund_a_contested_archive_prize_before_retrying() {
    let mut p = board(
        json!({"eater":3}),
        json!({
            "runner":{"credits":0,"hand":["sure_gamble"]},
            "corp":{"credits":6,"discard":[{"id":"the_future_perfect","faceup":true}]}
        }),
    );
    p.opponent.insert(id("the_future_perfect").unwrap(), 1);
    p.game.runner.points = p.game.goal - 3;
    let a = p.pick();
    assert!(a.kind != "run" || a.server.as_deref() != Some("archives"));
    p.game.corp.credits = 0;
    assert_eq!(p.pick().server.as_deref(), Some("archives"));
}

#[test]
fn remote_access_and_trash_cannot_spend_the_same_credit() {
    for (pool, temporary) in [(2, 0), (1, 1)] {
        let mut p = board(
            json!({"sure_gamble":3}),
            json!({
                "runner":{"credits":pool,"hand":vec!["sure_gamble";4]},
                "corp":{"identity":"gagarin_deep_space_expanding_the_horizon"},
                "servers":[{"id":"remote1","root":[{"id":"commercial_bankers_group","rezzed":true}]}]
            }),
        );
        p.game.bad_pub = temporary;
        p.opponent
            .insert(id("commercial_bankers_group").unwrap(), 1);
        let choice = p.pick();
        assert_ne!(choice.server.as_deref(), Some("remote1"));
    }
}
