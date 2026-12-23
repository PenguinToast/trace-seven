use super::drafts::{apply, key, record, starter};
use super::*;

fn picks(board: &Value) -> (usize, usize, Value) {
    let v = &board["view"];
    let cards = v["actions"].as_array().unwrap();
    let ids = cards
        .iter()
        .enumerate()
        .filter_map(|(i, a)| (a["id"] == "hedge_fund" && a["archives"].is_object()).then_some(i))
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 2);
    assert!(v["archivesQuote"].is_string());
    let first = ids[0];
    let second = ids[1];
    (
        first,
        second,
        json!({"archives":{"quote":v["archivesQuote"],"picks":[
            {"key":cards[first]["key"]},
            {"key":cards[second]["key"],"source":v["rig"][0]["uid"]}
        ]}}),
    )
}

fn portable(start: &Value, i: usize, plan: &Value) -> Value {
    let v = &start["view"];
    let mut first = encode::record(v, i).unwrap();
    first["bundle"] = bundle::record(v, i, plan.as_object().unwrap()).unwrap();
    first
}

// tests/server/archivesQuick.test.ts:125
#[test]
fn authored_archives_bind_the_quoted_copies_and_keep_only_executed_solver_answers() {
    let mut p = starter();
    p["corp"]["discard"] = json!(["hedge_fund", "hedge_fund", "ice_wall"]);
    p["runner"]["credits"] = 10.into();
    p["rig"] = json!(["cupellation"]);
    p["moves"] = json!([{"kind":"run","actor":"runner","server":"archives"}]);
    let mut start = record(&p);
    if !start["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["archives"].is_object())
    {
        let go = key(&start, |a| a["kind"] == "continue");
        start = apply(&mut p, json!({"key":go}));
    }
    let (first, second, plan) = picks(&start);
    let reply = portable(&start, first, &plan);
    let rows = &reply["bundle"]["archives"];
    let typed = typed::capture(&p, &start["view"], first, &plan).unwrap();
    assert_eq!(typed["bundle"], reply["bundle"]);
    let mut stale = plan.clone();
    stale["archives"]["quote"] = "old".into();
    assert!(typed::capture(&p, &start["view"], first, &stale).is_none());
    let mut duplicate = plan.clone();
    duplicate["archives"]["picks"][1]["key"] = start["view"]["actions"][first]["key"].clone();
    assert!(typed::capture(&p, &start["view"], first, &duplicate).is_none());
    assert_eq!(
        rows[0]["target"],
        json!({"id":"hedge_fund","slot":"archives.1"})
    );
    assert_eq!(
        rows[1]["target"],
        json!({"id":"hedge_fund","slot":"archives.2"})
    );
    assert_eq!(rows[1]["source"]["id"], "cupellation");
    assert_eq!(rows[1]["tools"][0]["price"], 1);
    assert_eq!(rows[1]["tools"][0]["slot"], rows[1]["source"]["slot"]);

    let mut other = p.clone();
    other["id"] = "other-seed".into();
    let board = record(&other);
    let (a, b, expected) = picks(&board);
    assert_eq!(portable(&board, a, &expected), reply);
    let prefix = p["moves"].as_array().unwrap().len();
    other["moves"].as_array_mut().unwrap().push(reply.clone());
    let accepted = record(&other);
    assert_eq!(accepted["validCount"], prefix + 1, "{}", accepted["error"]);
    assert_eq!(
        accepted["view"]["rig"][0]["hosted"][0]["uid"],
        board["view"]["actions"][b]["card"]
    );
    for reuse in [true, false] {
        let mut bad = other.clone();
        let invalid = &mut bad["moves"][prefix]["bundle"]["archives"];
        if reuse {
            invalid[0]["source"] = rows[1]["source"].clone();
        } else {
            invalid[1]["tools"][0]["price"] = 0.into();
        }
        let rejected = record(&bad);
        assert_eq!(rejected["validCount"], prefix);
        assert!(rejected["error"]["key"].is_string());
        assert_eq!(rejected["view"]["runner"]["credits"], 10);
    }
    let done = apply(
        &mut p,
        json!({"key":start["view"]["actions"][first]["key"],"plan":plan}),
    );
    let moves = done["moves"].as_array().unwrap();
    assert!(moves.len() >= prefix + 3);
    assert!(moves.iter().all(|m| m["bundle"]["archives"].is_null()));
    let resumed = record(&p);
    assert_eq!(resumed["validCount"], moves.len(), "{}", resumed["error"]);
    assert_eq!(resumed["view"]["runner"]["credits"], 9);
    assert_eq!(
        resumed["view"]["rig"][0]["hosted"][0]["uid"],
        start["view"]["actions"][second]["card"]
    );
}
