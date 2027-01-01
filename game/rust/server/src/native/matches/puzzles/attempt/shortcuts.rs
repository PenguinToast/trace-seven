//! tests/server/puzzleShortcuts.test.ts. Each recording reopens exactly
//! the authored prefix, then appends a move addressed to its offered moment.
use super::{
    positions::{sample, validate_draft},
    *,
};
use serde_json::json;

fn opening() -> Value {
    let mut p = sample(Corp);
    p["active"] = "runner".into();
    p["decisions"] = json!([]);
    p
}

fn inspect(p: &Value, options: Value) -> Value {
    let mut req = json!({"mode":"record"});
    req.as_object_mut()
        .unwrap()
        .extend(options.as_object().unwrap().clone());
    let r = solution::author_play(&req, p.clone()).unwrap();
    assert!(r["error"].is_null(), "{}", r["error"]);
    r
}

fn capture(p: &Value) -> Value {
    inspect(p, json!({"capture":true}))
}

fn find(v: &Value, check: impl Fn(&Value) -> bool) -> &Value {
    v["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| check(a))
        .unwrap_or_else(|| panic!("missing selection in {}: {}", v["phase"], v["actions"]))
}

fn record(p: &mut Value, a: &Value, plan: Value) -> Value {
    let now = capture(p);
    let v = &now["view"];
    let offer = &now["offer"];
    let mut movement = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["key"] == a["key"])
        .unwrap_or_else(|| panic!("editor did not offer {a}: {}", offer["options"]))["move"]
        .clone();
    if let Some(fields) = plan.as_object() {
        let index = v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|row| row["key"] == a["key"])
            .unwrap();
        movement["bundle"] = solution::record_bundle(v, index, fields)
            .unwrap_or_else(|| panic!("cannot record {a} with {plan}"));
        if fields.contains_key("breakPlan") || fields.contains_key("gripBreak") {
            // These positional scripts predate row selectors. A new menu's
            // base variant identifies the activation before choosing rows.
            // The live preview below binds the complete plan separately.
            assert!(
                movement
                    .as_object_mut()
                    .unwrap()
                    .remove("variant")
                    .is_some()
            );
        }
    }
    p["decisions"]
        .as_array_mut()
        .unwrap()
        .push(json!({"at":offer["step"]["at"],"move":movement}));
    movement
}

fn choose(p: &mut Value, check: impl Fn(&Value) -> bool) {
    let r = capture(p);
    record(p, find(&r["view"], check), Value::Null);
}

fn hq(v: &Value) -> &Value {
    v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hq")
        .unwrap()
}

fn broken(card: &Value) -> Vec<bool> {
    card["subs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["broken"].as_bool().unwrap_or(false))
        .collect()
}

#[test]
fn targeted_run_leaves_the_earth_station_surcharge_for_the_next_reply() {
    let mut p = opening();
    p["corp"]["identity"] = "earth_station_sea_headquarters".into();
    p["runner"]["hand"] = json!(["jailbreak"]);
    p["servers"][0]["ice"] = json!(["maskirovka"]);
    let v = &capture(&p)["view"];
    record(
        &mut p,
        find(v, |a| a["id"] == "jailbreak"),
        json!({"runServer":"hq"}),
    );
    let pay = &capture(&p)["view"];
    assert!(pay["run"].is_null());
    assert_eq!(pay["runner"]["credits"], v["runner"]["credits"]);
    record(&mut p, find(pay, |a| a["answer"] == true), Value::Null);
    let after = &capture(&p)["view"];
    assert_eq!(after["run"]["server"], "hq");
    assert_eq!(after["runner"]["credits"], 4);
}

#[test]
fn a_hidden_ice_target_uses_only_its_slot_and_a_stale_host_skips_the_script() {
    let mut p = opening();
    p["clicks"] = 2.into();
    p["runner"]["hand"] = json!(["tranquilizer"]);
    p["servers"][0]["ice"] =
        json!([{"id":"palisade","rezzed":false},{"id":"palisade","rezzed":false}]);
    let v = &capture(&p)["view"];
    let install = find(v, |a| a["id"] == "tranquilizer");
    let m = record(&mut p, install, json!({"iceHost":hq(v)["ice"][1]["uid"]}));
    assert_eq!(m["bundle"], json!({"iceHost":{"slot":"hq.ice.2"}}));
    let after = &capture(&p)["view"];
    let ice = &hq(after)["ice"];
    assert!(ice.as_array().unwrap().iter().all(|i| i["id"].is_null()));
    assert!(ice[0]["hosted"].as_array().is_none_or(Vec::is_empty));
    assert_eq!(ice[1]["hosted"][0]["uid"], install["card"]);
    p["servers"][0]["ice"].as_array_mut().unwrap().pop();
    let changed = capture(&p);
    find(&changed["view"], |a| a["id"] == "tranquilizer");
    assert_eq!(changed["view"]["runner"]["clicks"], 2);
    assert!(changed["offer"]["step"]["rule"].is_null());
    assert_eq!(changed["steps"], json!([]));
}

#[test]
fn hackerspace_install_replays_its_rig_host_and_discount() {
    let mut p = opening();
    p["clicks"] = 2.into();
    p["rig"] = json!(["hackerspace"]);
    p["runner"]["hand"] = json!(["dr_nuka_vrolyck"]);
    let v = &capture(&p)["view"];
    let install = find(v, |a| a["id"] == "dr_nuka_vrolyck");
    let plan = json!({"rigHost":v["rig"][0]["uid"]});
    let proposal = inspect(
        &p,
        json!({"mode":"record","stop":0,"reply":{"key":install["key"],"plan":plan}}),
    );
    let movement = &proposal["offer"]["preview"]["move"];
    assert_eq!(
        movement["bundle"],
        json!({"rigHost":{"slot":"rig.1","id":"hackerspace"}})
    );
    // The base action only proposed 1. The host selector binds the
    // discounted price and the resulting install spends no credits.
    assert!(movement.get("credits").is_none());
    assert!(movement["variant"].is_string());
    let base = record(&mut p, install, plan);
    assert_eq!(base["bundle"], movement["bundle"]);
    assert_ne!(base["variant"], movement["variant"]);
    // A historical positional bundle recorded the initial estimate and
    // predated exact selectors. Exercise that reader independently.
    let legacy = &mut p["decisions"][0]["move"];
    legacy.as_object_mut().unwrap().remove("variant");
    legacy["credits"] = 1.into();
    assert_eq!(
        capture(&p)["view"]["runner"]["credits"],
        v["runner"]["credits"]
    );
    p["decisions"][0]["move"] = movement.clone();
    let after = &capture(&p)["view"];
    assert_eq!(after["rig"][0]["hosted"][0]["uid"], install["card"]);
    assert_eq!(after["runner"]["credits"], v["runner"]["credits"]);
    assert_eq!(after["runner"]["clicks"], 1);
}

#[test]
fn selective_break_names_the_encounter_without_a_hidden_rd_copy() {
    let mut p = opening();
    p["corp"]["deck"] = json!(["herald", "hedge_fund"]);
    p["servers"] = json!([]);
    p["rig"] = json!(["gordian_blade"]);
    p["runner"]["credits"] = 10.into();
    choose(&mut p, |a| a["kind"] == "run" && a["server"] == "rd");
    choose(&mut p, |a| a["kind"] == "continue");
    let r = capture(&p);
    assert_eq!(r["offer"]["step"]["at"]["ice"], "herald");
    assert!(r["offer"]["step"]["at"]["copy"].is_null());
    let v = &r["view"];
    let a = find(v, |a| a["breakQuote"].is_object());
    let m = record(
        &mut p,
        a,
        json!({"breakPlan":{"ice":a["breakQuote"]["ice"],"subs":[v["run"]["temporaryIce"]["subs"][1]["rowId"]]}}),
    );
    assert_eq!(
        m["bundle"],
        json!({"breakPlan":{"ice":{"slot":"encounter.1","id":"herald"},"subs":[1]}})
    );
    let after = &capture(&p)["view"];
    assert_eq!(
        after["runner"]["credits"],
        v["runner"]["credits"].as_i64().unwrap() - 1
    );
    assert_eq!(broken(&after["run"]["temporaryIce"]), [false, true]);
}

fn ids(cards: &Value) -> Vec<Value> {
    cards
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["uid"].clone())
        .collect()
}

fn encounter(order: [usize; 2]) -> (Value, Vec<Value>, Value) {
    let mut p = opening();
    p["rig"] = json!([{"id":"audrey_v2","counters":{"virus":1}}]);
    p["runner"]["hand"] = json!([
        "jailbreak",
        "sure_gamble",
        "sure_gamble",
        "creative_commission",
        "steelskin_scarring"
    ]);
    p["servers"][0]["ice"] = json!(["pharos"]);
    let v = &capture(&p)["view"];
    record(
        &mut p,
        find(v, |a| a["id"] == "jailbreak"),
        json!({"runServer":"hq"}),
    );
    let r = capture(&p);
    let v = &r["view"];
    assert_eq!(v["run"]["server"], "hq");
    assert_eq!(
        v["side"], "runner",
        "{:?} {:?} {:?}",
        v["phase"], v["window"], r["steps"]
    );
    let pump = find(v, |a| a["gripBreak"].is_object());
    let cards = ids(&v["runner"]["hand"]);
    let subs = &hq(v)["ice"][0]["subs"];
    let plan = json!({"gripBreak":{"ice":pump["gripBreak"]["ice"],"subs":[subs[0]["rowId"],subs[2]["rowId"]],"cards":[cards[order[0]],cards[order[1]]]}});
    let preview = inspect(
        &p,
        json!({"stop":1, "reply":{"key":pump["key"],"plan":plan}}),
    );
    let m = preview["offer"]["preview"]["move"].clone();
    let positional = record(&mut p, pump, plan);
    let mut legacy = m.clone();
    assert!(legacy.as_object_mut().unwrap().remove("variant").is_some());
    assert_eq!(legacy, positional);
    p["decisions"][1]["move"] = m.clone();
    (p, cards, m)
}

#[test]
fn a_changed_grip_break_target_stops_before_spending_cards_or_counters() {
    let (mut p, cards, _) = encounter([1, 2]);
    p["decisions"][1]["move"]["bundle"]["gripBreak"]["subs"] = json!([0, 1]);
    let stopped = capture(&p);
    assert!(stopped["offer"]["step"]["rule"].is_null());
    let view = &stopped["view"];
    assert_eq!(ids(&view["runner"]["hand"]), cards);
    assert_eq!(view["rig"][0]["counters"]["virus"], 1);
    assert_eq!(broken(&hq(view)["ice"][0]), [false; 3]);
    p["decisions"][1]["move"]
        .as_object_mut()
        .unwrap()
        .remove("variant");
    assert_eq!(
        broken(&hq(&capture(&p)["view"])["ice"][0]),
        [true, true, false]
    );
}

#[test]
fn exhausted_virus_cannot_downgrade_a_break_to_a_paid_pump() {
    let (mut p, cards, _) = encounter([1, 2]);
    p["rig"][0]["counters"]["virus"] = 0.into();
    let r = capture(&p);
    let v = &r["view"];
    find(v, |a| {
        a.get("gripPump").is_some() && a.get("gripBreak").is_none()
    });
    assert!(r["offer"]["step"]["rule"].is_null());
    assert_eq!(ids(&v["runner"]["hand"]), cards);
}

#[test]
fn steelskin_interrupts_the_combo_before_the_second_card_or_virus_is_spent() {
    let (mut p, cards, _) = encounter([3, 1]);
    let prompt = &capture(&p)["view"];
    assert!(
        prompt["promptMessage"].to_string().contains("Steelskin"),
        "{}",
        prompt["promptMessage"]
    );
    record(&mut p, find(prompt, |a| a["answer"] == true), Value::Null);
    let after = &capture(&p)["view"];
    assert!(ids(&after["runner"]["hand"]).contains(&cards[1]));
    assert_eq!(after["rig"][0]["counters"]["virus"], 1);
    assert_eq!(broken(&hq(after)["ice"][0]), [false, false, false]);
    assert_eq!(
        find(after, |a| a["gripBreak"].is_object())["gripBreak"]["cards"],
        1
    );
}

pub(in crate::native) fn solved_shortcut() -> Value {
    let (mut p, cards, m) = encounter([1, 2]);
    let edit = &inspect(&p, json!({"stop":1}))["offer"];
    let selected = edit["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["key"] == edit["selected"])
        .unwrap();
    assert_eq!(selected["move"], m);
    let after = &capture(&p)["view"];
    assert_eq!(
        ids(&after["runner"]["discard"]),
        [cards[1].clone(), cards[2].clone()]
    );
    assert_eq!(broken(&hq(after)["ice"][0]), [true, false, true]);
    assert_eq!(after["rig"][0]["counters"]["virus"], 0);
    choose(&mut p, |a| a["kind"] == "continue");
    choose(&mut p, |a| a["kind"] == "end-turn");
    let mut r = inspect(&p, json!({}));
    for kind in ["continue", "advance", "score"] {
        let a = find(&r["view"], |a| {
            a["kind"] == kind && (kind != "advance" || a["id"] == "offworld_office")
        });
        r = inspect(&p, json!({"action":{"key":a["key"]}}));
        p["moves"] = r["moves"].clone();
    }
    assert_eq!(r["verified"], true);
    p
}

#[test]
fn the_authored_line_inspects_both_sources_and_the_tape_omits_private_plans() {
    let p = validate_draft(&solved_shortcut()).unwrap();
    let tape = solution::tape(&p, Corp, 0, &json!({"formatVersion":1})).unwrap();
    let views = tape["views"].as_array().unwrap();
    assert_eq!(views.last().unwrap()["winner"], "corp");
    assert!(
        views
            .iter()
            .any(|v| v["run"]["server"] == "hq" && hq(v)["ice"][0]["subs"][2]["broken"] == true)
    );
    assert!(!tape["moves"].to_string().contains("gripBreak"));
    assert!(!tape["moves"].to_string().contains("variant"));
}

#[test]
fn cupellation_declines_one_copy_hosts_the_other_and_rechecks_its_price() {
    let mut p = opening();
    p["clicks"] = 2.into();
    p["rig"] = json!(["cupellation", "cupellation"]);
    p["corp"]["discard"] = json!(["ice_wall", "ice_wall", "hedge_fund"]);
    choose(&mut p, |a| a["kind"] == "run" && a["server"] == "archives");
    if !capture(&p)["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["archives"].is_object())
    {
        choose(&mut p, |a| a["kind"] == "continue");
    }
    let v = &capture(&p)["view"];
    let copies: Vec<_> = v["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["id"] == "ice_wall" && a["archives"].is_object())
        .collect();
    assert_eq!(copies.len(), 2);
    record(
        &mut p,
        copies[0],
        json!({"archives":{"quote":v["archivesQuote"],"picks":[{"key":copies[0]["key"]},{"key":copies[1]["key"],"source":v["rig"][1]["uid"]}]}}),
    );
    let picks = &mut p["decisions"].as_array_mut().unwrap().last_mut().unwrap()["move"]["bundle"]["archives"];
    for pick in picks.as_array_mut().unwrap() {
        let tools = pick["tools"].as_array_mut().unwrap();
        assert_eq!(tools.len(), 2);
        tools.reverse();
    }
    let draft = validate_draft(&p).unwrap();
    let after = &capture(&draft)["view"];
    assert_eq!(
        after["runner"]["credits"],
        v["runner"]["credits"].as_i64().unwrap() - 1
    );
    assert_eq!(after["rig"][1]["hosted"][0]["uid"], copies[1]["card"]);
    assert!(after["rig"][0]["hosted"][0].is_null());
    assert!(ids(&after["corp"]["discard"]).contains(&copies[0]["card"]));
    let last = p["decisions"].as_array_mut().unwrap().last_mut().unwrap();
    last["move"]["bundle"]["archives"][1]["tools"][0]["price"] = 0.into();
    let changed = capture(&p);
    assert!(changed["offer"]["step"]["rule"].is_null());
    assert_eq!(changed["view"]["runner"]["credits"], v["runner"]["credits"]);
    assert_eq!(changed["view"]["corp"]["discard"], v["corp"]["discard"]);
}
