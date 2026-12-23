//! Predicates choose a defense. Ignoring a malformed selector would silently
//! replace an authored reply with a different one.
use super::{positions::test, *};
use serde_json::json;

#[test]
fn malformed_preferences_do_not_become_runnable_opponent_plans() {
    let mut p = puzzle("match-point").clone();
    assert!(Plan::load(&p).unwrap().is_some());
    for invalid in [
        json!({"all":[]}),
        json!({"any":[{"zone":"rig","atMost":-1}]}),
        json!({"zone":"rig","equals":0,"atLeast":1}),
        json!({"zone":"ice","equals":2}),
        json!({"zone":"ice","server":"remote1","id":"akhet","equals":0}),
        json!({"zone":"ice","server":"remote1","position":1,"equals":0}),
        json!({"zone":"rig","uid":"rig.1","equals":1}),
        json!({"zone":"stack","counter":"virus","equals":0}),
        json!({"side":"corp","resource":"tags","equals":0}),
        json!({"side":"runner","resource":"credits","zone":"grip","atMost":1}),
        json!({"zone":"rig","hosts":[],"equals":0}),
        json!({"zone":"rig","hosts":[{"position":0}],"equals":0}),
        json!({"zone":"grip","start":0,"count":1,"equals":1}),
        json!({"zone":"ice","server":"remote0","equals":2}),
        json!({"zone":"rig","equals":10000}),
    ] {
        p["preferWhen"] = invalid;
        assert!(Plan::load(&p).is_err(), "accepted {}", p["preferWhen"]);
    }
}

#[test]
fn preferences_slice_each_pile_before_filtering_prints_and_counting_counters() {
    let mut p = puzzle("last-word").clone();
    p["corp"]["deck"] = json!(["hedge_fund", "ping", "hedge_fund"]);
    let game = ManualMatch::from_puzzle(&p).unwrap();
    let g = game.trusted_game();
    let all = json!({"all":[
        {"zone":"rd","card":"hedge_fund","equals":2},
        {"zone":"rd","card":"hedge_fund","count":2,"equals":1},
        {"zone":"rd","card":"hedge_fund","start":3,"equals":1},
        {"zone":"rig","counter":"power","atLeast":3},
        {"zone":"rig","card":"endurance","counter":"power","equals":0},
        {"any":[{"side":"runner","resource":"credits","atLeast":2},{"side":"corp","resource":"credits","atMost":0}]}
    ]});
    assert!(test(g, all));
    assert!(!test(
        g,
        json!({"zone":"rig","card":"cataloguer","counter":"power","atLeast":3})
    ));
    assert!(test(g, json!({"zone":"ice","server":"hq","equals":0})));
    assert!(!test(
        g,
        json!({"zone":"ice","server":"remote1","equals":0})
    ));
}
