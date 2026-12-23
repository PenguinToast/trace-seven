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
