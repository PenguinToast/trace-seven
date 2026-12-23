//! Author sessions are stateless. Every action re-opens the recorded prefix.
use super::*;

pub(super) fn shipped(id: &str) -> Value {
    [
        include_str!("../../../../../../../../../puzzles/catalog.json"),
        include_str!("../../../../../../../../../puzzles/expansion.json"),
    ]
    .into_iter()
    .flat_map(|s| serde_json::from_str::<Vec<Value>>(s).unwrap())
    .find(|v| v["id"] == id)
    .unwrap()
}

fn sample(side: Side) -> Value {
    let mut p = json!({
        "id":"manual-draft","side":side.name(),"clicks":3,"solutionVersion":CURRENT_TIMING,"solutionPool":CURRENT_CARD_POOL,
        "target":{"kind":if side.is_corp(){"score"}else{"steal"},"card":"offworld_office","server":"remote1"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund","ice_wall"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4,"deck":["sure_gamble","diesel"]},
        "servers":[{"id":"remote1","root":["offworld_office"]}],"moves":[]
    });
    if !side.is_corp() {
        p["runner"]["hand"] = json!(["buzzsaw"]);
        p["rig"] = json!([{"id":"paladin_poemu","counters":{"credit":3}}]);
    }
    p
}

pub(super) fn record(p: &Value) -> Value {
    author_play(&json!({"mode":"record"}), p.clone()).unwrap()
}

#[track_caller]
pub(super) fn key(board: &Value, predicate: impl Fn(&Value) -> bool) -> Value {
    let actions = board["view"]["actions"].as_array().unwrap();
    actions
        .iter()
        .find(|a| predicate(a))
        .unwrap_or_else(|| panic!("expected action among {actions:?}"))["key"]
        .clone()
}

#[track_caller]
pub(super) fn apply(p: &mut Value, action: Value) -> Value {
    let out = author_play(&json!({"mode":"record","action":action}), p.clone()).unwrap();
    assert!(out["error"].is_null(), "{}: {}", action, out["error"]);
    p["moves"] = out["moves"].clone();
    out
}

#[test]
fn editing_permits_both_seats_but_preview_and_record_hide_unseen_cards() {
    let p = sample(Side::Runner);
    for mode in ["edit", "preview", "record"] {
        let out = author_play(&json!({"mode":mode}), p.clone()).unwrap();
        let v = &out["view"];
        let root = &v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == "remote1")
            .unwrap()["root"][0];
        if mode == "edit" {
            assert_eq!(root["id"], "offworld_office");
        } else {
            assert!(root["id"].is_null());
            for seat in ["corp", "runner"] {
                assert!(v[seat]["deckOrder"].is_null());
            }
        }
    }
    assert!(author_play(&json!({"mode":"preview","action":{"key":"hold"}}), p).is_err());
}

#[test]
fn only_the_current_solver_can_change_a_pause_once() {
    let p = sample(Side::Corp);
    for (name, field) in [("windows", "manualWindows"), ("funding", "manualFunding")] {
        let paused = apply(&mut p.clone(), json!({"key":name}));
        assert_eq!(paused["view"][field], true);
        let first = &paused["moves"][0];
        let mut forged = first.clone();
        forged["actor"] = "runner".into();
        for moves in [json!([forged]), json!([first, first])] {
            let mut def = p.clone();
            def["moves"] = moves;
            let out = record(&def);
            assert!(!out["error"].is_null());
            assert_eq!(
                out["validCount"],
                def["moves"].as_array().unwrap().len() - 1
            );
        }
    }
    for action in [
        json!({"key":"stop/response/invalid"}),
        json!({"key":"stop/constructor/pass"}),
        json!({"key":"concede"}),
        json!({"key":"hold","plan":{"trashInstalled":[]}}),
    ] {
        let invalid = author_play(&json!({"mode":"record","action":action}), p.clone());
        assert!(invalid.is_err() || !invalid.unwrap()["error"].is_null());
    }
}

#[test]
fn the_same_source_can_decline_two_different_batch_instructions() {
    let mut p = sample(Side::Corp);
    p["corp"]["hand"] = json!(["ice_wall"]);
    p["corp"]["discard"] = json!([{"id":"hedge_fund","faceup":false}]);
    p["servers"].as_array_mut().unwrap().push(json!({
        "id":"remote2","root":[{"id":"moon_pool","rezzed":true}]
    }));
    let k = key(&record(&p), |a| {
        a["kind"] == "ability" && a["id"] == "moon_pool"
    });
    let mut b = apply(&mut p, json!({"key":k}));
    for purpose in ["trash", "recycle"] {
        let k = key(&b, |a| {
            a["pickPurpose"] == purpose && a["mode"] == "decline"
        });
        b = apply(&mut p, json!({"key":k}));
        let step = p["moves"].as_array().unwrap().last().unwrap();
        assert_eq!(step["purpose"], purpose);
        assert_eq!(step["mode"], "decline");
        assert_eq!(step["source"]["id"], "moon_pool");
    }
    assert_eq!(record(&p)["validCount"], 3);
    p["moves"][1]["purpose"] = "recycle".into();
    assert_eq!(record(&p)["validCount"], 1);
}

#[test]
fn solver_can_record_a_zero_split_seek_back_and_finish_on_default_funding() {
    let mut p = sample(Side::Runner);
    let mut b = apply(&mut p, json!({"key":"funding"}));
    assert_eq!(b["view"]["manualFunding"], true);
    b = apply(&mut p, json!({"key":key(&b,|a|a["id"]=="buzzsaw")}));
    let split = p.clone();
    let before = b["view"].clone();
    let source = &before["funding"]["sources"][0]["uid"];
    assert!(source.is_string(), "{:?}", before["funding"]);
    let pay = key(&b, |a| a["mode"] == 0);
    let plan = json!([{"source":source,"amount":0},{"source":"pool","amount":4}]);
    b = apply(&mut p, json!({"key":pay,"plan":{"fundingPlan":plan}}));
    assert_eq!(b["view"]["runner"]["credits"], 0);
    assert!(
        b["view"]["rig"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q["uid"] == *source && q["counters"]["credit"] == 3)
    );
    b = apply(&mut p, json!({"key":"funding"}));
    assert_ne!(b["view"]["manualFunding"], true);
    for kind in ["run", "approach", "steal"] {
        let k = key(&b, |a| match kind {
            "run" => a["kind"] == "run" && a["server"] == "remote1",
            "approach" => a["kind"] == "continue",
            _ => a["access"] == "steal",
        });
        b = apply(&mut p, json!({"key":k}));
    }
    assert_eq!(b["verified"], true);
    assert_eq!(record(&split)["view"], before);
    let roundtrip = record(&p);
    assert_eq!(roundtrip["view"]["winner"], "runner");
    assert_ne!(roundtrip["view"]["manualFunding"], true);
    assert_ne!(record(&sample(Side::Runner))["view"]["manualFunding"], true);
}

#[test]
fn long_editor_logs_are_the_solver_journal_across_all_intervening_turns() {
    for id in ["incubation", "after-hours"] {
        let p = shipped(id);
        let seat = Side::deserialize(&p["side"]).unwrap();
        let out = author_play(&json!({"mode":"record","includeLog":true}), p.clone()).unwrap();
        assert_eq!(out["verified"], true, "{id} {}", out["error"]);
        let log = out["log"].as_array().unwrap();
        assert!(log.len() > out["view"]["logMessages"].as_array().unwrap().len());
        assert_eq!(out["view"]["logCount"], log.len());
        let movie = super::super::super::tape(&p, seat, 0, &json!({})).unwrap();
        let shown: Vec<_> = movie["views"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|v| v["logMessages"].as_array().unwrap())
            .collect();
        assert_eq!(shown.len(), log.len(), "{id}");
        for (i, (display, expected)) in shown.into_iter().zip(log).enumerate() {
            assert_eq!(display["message"], expected["message"], "{id} {i}");
            assert_eq!(display["kind"], expected["kind"], "{id} {i}");
            assert_eq!(display["cause"], expected["cause"], "{id} {i}");
        }
        let ordinary = record(&p);
        assert!(ordinary.get("log").is_none());
        assert_eq!(ordinary["view"], out["view"]);
    }
}

pub(super) fn starter() -> Value {
    crate::native::matches::sample_position(Side::Runner)
}

fn remote(v: &Value) -> &Value {
    v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "remote1")
        .unwrap()
}

fn run(p: &mut Value) -> Value {
    let k = key(&record(p), |a| {
        a["kind"] == "run" && a["server"] == "remote1"
    });
    apply(p, json!({"key":k}))
}

fn verify(p: &Value) {
    let movie = super::super::super::tape(p, Side::Runner, 0, &json!({})).unwrap();
    assert_eq!(
        movie["views"].as_array().unwrap().last().unwrap()["winner"],
        "runner"
    );
}

#[test]
fn a_paid_movement_pass_is_distinct_from_the_later_approach() {
    let mut p = sample(Side::Runner);
    p["timing"] = json!({"runner":{"manualWindows":true}});
    let mut b = record(&p);
    let mut paid = false;
    let mut committed = false;
    for _ in 0..16 {
        if b["verified"] == true {
            break;
        }
        let v = &b["view"];
        let movement = v["phase"] == "movement";
        let k = key(&b, |a| {
            a["kind"] == "continue"
                || a["kind"] == "run" && a["server"] == "remote1"
                || a["access"] == "steal"
        });
        let next = apply(&mut p, json!({"key":k}));
        if movement {
            let n = p["moves"].as_array().unwrap().len() - 1;
            if v["window"] == "movement" {
                assert_eq!(p["moves"][n]["kind"], "pass");
                paid = true;
            } else if v["window"].is_null() {
                assert!(paid);
                assert_eq!(
                    p["moves"][n],
                    json!({"actor":"runner","kind":"approach","server":"remote1"})
                );
                for stale in [
                    json!({"actor":"runner","kind":"pass"}),
                    json!({"actor":"runner","kind":"approach","server":"rd"}),
                ] {
                    let mut wrong = p.clone();
                    wrong["moves"][n] = stale;
                    assert_eq!(record(&wrong)["validCount"], n);
                }
                committed = true;
            }
        }
        b = next;
    }
    assert!(committed);
    assert_eq!(b["verified"], true);
    verify(&p);
}

#[test]
fn early_approach_can_fund_a_previously_unaffordable_toll_before_stealing() {
    let mut p = starter();
    p["runner"]["credits"] = 2.into();
    p["clicks"] = 1.into();
    p["rig"] = json!(["no_free_lunch"]);
    p["servers"] = json!([{"id":"remote1","root":[{"id":"manegarm_skunkworks","rezzed":true},"offworld_office"]}]);
    let mut b = run(&mut p);
    b = apply(&mut p, json!({"key":key(&b,|a|a["kind"]=="continue")}));
    assert_eq!(b["view"]["earlyChoice"]["id"], "manegarm_skunkworks");
    assert!(
        !b["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["mode"] == "pay")
    );
    b = apply(
        &mut p,
        json!({"key":key(&b,|a|a["abilityMode"]=="gain"||a["mode"]=="gain")}),
    );
    assert_eq!(b["view"]["runner"]["credits"], 5);
    b = apply(&mut p, json!({"key":key(&b,|a|a["mode"]=="pay")}));
    assert_eq!(b["view"]["runner"]["credits"], 0);
    let hidden = &remote(&b["view"])["root"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"].is_null())
        .unwrap()["uid"];
    b = apply(&mut p, json!({"key":key(&b,|a|a["card"]==*hidden)}));
    b = apply(&mut p, json!({"key":key(&b,|a|a["access"]=="steal")}));
    assert_eq!(b["verified"], true);
    verify(&p);
}

#[test]
fn recorded_program_review_trashes_the_selected_copies_and_stays_out_of_preview() {
    let mut p = starter();
    p["rig"] = json!(["cleaver", "unity", "unity"]);
    p["runner"]["hand"] = json!(["rezeki"]);
    let initial = record(&p);
    let install = initial["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "rezeki")
        .unwrap();
    let target = &install["programTargets"][2];
    assert!(target.is_string(), "{install}");
    let review = apply(
        &mut p,
        json!({"key":install["key"],"plan":{"reviewPrograms":target}}),
    );
    assert_eq!(review["view"]["programInstall"]["target"], *target);
    let rows = &review["view"]["actions"];
    let completed = apply(
        &mut p,
        json!({"key":rows[0]["key"],"plan":{"trashInstalled":[rows[0]["card"],rows[2]["card"]]}}),
    );
    let v = &completed["view"];
    assert_eq!(v["runner"]["memory"], 2);
    let rig = v["rig"].as_array().unwrap();
    assert_eq!(
        rig.iter()
            .map(|p| p["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["unity", "rezeki"]
    );
    assert_eq!(rig[0]["uid"], rows[1]["card"]);
    assert_eq!(record(&p)["view"], *v);

    // TypeScript wrote the same plan as a single select/trash command.
    // Every location belongs to the original rig. A duplicate choice,
    // ambiguous copy or changed incoming program must leave it untouched.
    p["moves"][1] = json!({
        "actor":"runner", "kind":"select", "purpose":"trash", "source":{"id":"rezeki"},
        "targets":[{"id":"cleaver"}, {"id":"unity","uid":"rig.3"}]
    });
    assert_eq!(record(&p)["view"], *v);
    for target in [
        json!({"id":"unity"}),
        json!({"id":"cleaver"}),
        json!({"id":"unity","uid":"rig.1"}),
    ] {
        let mut invalid = p.clone();
        invalid["moves"][1]["targets"][1] = target;
        let failed = record(&invalid);
        assert_eq!(failed["validCount"], 1);
        assert_eq!(failed["view"]["rig"], review["view"]["rig"]);
    }
    p["moves"][1]["source"]["id"] = "cleaver".into();
    assert_eq!(record(&p)["validCount"], 1);

    let mut p = starter();
    p["rig"] = json!(["cleaver"]);
    p["runner"]["hand"] = json!(["rezeki"]);
    let start = apply(&mut p, json!({"key":"stop/program-install/always"}));
    assert_eq!(
        p["moves"],
        json!([{"actor":"runner","kind":"timing","window":"program-install","policy":"always"}])
    );
    let review = apply(&mut p, json!({"key":key(&start,|a|a["id"]=="rezeki")}));
    assert!(review["view"]["programInstall"].is_object());
    assert_eq!(record(&p)["view"], review["view"]);
    let preview = author_play(&json!({"mode":"preview"}), p).unwrap();
    assert!(preview["view"]["stops"]["program-install"].is_null());
}

fn break_one(p: &mut Value, b: &Value, a: &Value, index: usize) -> Value {
    let ice = &remote(&b["view"])["ice"][0];
    let row = &ice["subs"][index]["rowId"];
    assert!(row.is_string(), "{ice}");
    let plan = json!({"breakPlan":{"ice":ice["uid"],"subs":[row]}});
    let i = b["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .position(|m| m["key"] == a["key"])
        .unwrap();
    let expected = super::typed::capture(p, &b["view"], i, &plan).unwrap();
    let result = apply(p, json!({"key":a["key"],"plan":plan}));
    assert_eq!(p["moves"].as_array().unwrap().last(), Some(&expected));
    result
}

fn broken(b: &Value) -> Vec<usize> {
    remote(&b["view"])["ice"][0]["subs"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter_map(|(i, s)| (s["broken"] == true).then_some(i))
        .collect()
}

#[test]
fn partial_breaks_preserve_the_last_copy_price_and_selected_rows_after_replay() {
    let mut p = starter();
    p["rig"] = json!(["cleaver", "unity", "cleaver"]);
    let b = run(&mut p);
    let a = b["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|a| a["breakQuote"].is_object())
        .unwrap();
    let mut b = break_one(&mut p, &b, a, 1);
    let req = &p["moves"][1];
    assert_eq!(req["kind"], "break", "{req} {a}");
    assert_eq!(req["breaker"], json!({"id":"cleaver","uid":"rig.3"}));
    assert_eq!(broken(&b), [1]);
    assert_eq!(b["view"], record(&p)["view"]);
    assert_eq!(req["subroutines"], json!([1]));
    for (k, v) in [
        ("credits", json!(0)),
        ("subs", json!([1, 1])),
        ("subs", json!([2])),
    ] {
        let mut bad = p.clone();
        let q = &mut bad["moves"][1];
        if k == "credits" {
            q[k] = v;
        } else {
            q["subroutines"] = v;
        }
        let result = record(&bad);
        assert_eq!(result["validCount"], 1, "{bad}");
        assert!(!result["error"].is_null());
    }
    for kind in ["auto-pump-and-break", "continue", "steal"] {
        b = apply(
            &mut p,
            json!({"key":key(&b,|a|a["kind"]==kind||a["dynamic"]==kind||a["access"]==kind)}),
        );
    }
    assert_eq!(b["verified"], true);
    p["id"] = "another-seed".into();
    verify(&p);
}

#[test]
fn paid_subroutine_continuation_breaks_only_the_requested_fifth_row() {
    let mut p = starter();
    p["runner"]["credits"] = 20.into();
    p["rig"] = json!(["corroder", "e3_feedback_implants"]);
    p["servers"][1]["ice"] = json!(["endless_eula"]);
    let mut b = run(&mut p);
    for index in [0, 4] {
        let a = b["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| {
                if index == 0 {
                    a["breakQuote"].is_object() && a["id"] == "corroder"
                } else {
                    !a["paidSub"].is_null()
                }
            })
            .unwrap();
        b = break_one(&mut p, &b, a, index);
    }
    let replay = record(&p);
    assert_eq!(replay["validCount"], 3);
    assert_eq!(replay["view"]["runner"]["credits"], 18);
    assert_eq!(broken(&replay), [0, 4]);
}

mod copies;
mod recordings;
