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
fn an_implicit_install_has_a_separate_step_when_seeking_an_older_recording() {
    let mut draft = shipped("leapfrog");
    draft["title"] = "An edited recording".into();
    draft["solutionVersion"] = 5.into();
    let expected = draft["moves"].clone();
    let implicit = draft["moves"].as_array_mut().unwrap().remove(3);
    assert_eq!(implicit["card"]["id"], "flux_capacitor");
    let review = record(&draft);
    assert_eq!(review["moves"], expected);
    for cursor in [0usize, 3, 4, 5] {
        let prefix =
            author_play(&json!({"mode":"record", "cursor":cursor}), draft.clone()).unwrap();
        assert_eq!(prefix["validCount"], cursor, "{:?}", prefix["error"]);
        assert_eq!(prefix["solutionVersion"], 5);
        assert_eq!(
            prefix["moves"],
            json!(&expected.as_array().unwrap()[..cursor])
        );
        let mut explicit = draft.clone();
        explicit["moves"] = expected.clone();
        let same = author_play(&json!({"mode":"record", "cursor":cursor}), explicit).unwrap();
        assert_eq!(prefix["view"], same["view"]);
    }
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
fn recorded_stops_require_a_change_to_the_current_seats_effective_policy() {
    for (side, window) in [
        (Side::Corp, "response"),
        (Side::Runner, "response"),
        (Side::Corp, "payment"),
        (Side::Runner, "program-install"),
    ] {
        let mut draft = sample(side);
        let action = |mode: &str| json!({"key":format!("stop/{window}/{mode}")});
        let first = apply(&mut draft, action("always"));
        assert_eq!(first["view"]["stops"][window], "always");
        let step = &first["moves"][0];
        assert_eq!(
            step,
            &json!({"kind":"timing","actor":side,"window":window,"policy":"always"})
        );

        // A duplicate, or an opening edited to match the first stop, must
        // break the line precisely at the now ineffective instruction.
        let mut duplicate = draft.clone();
        duplicate["moves"] = json!([step, step]);
        let mut edited = draft.clone();
        edited["timing"][side.name()]["stops"][window] = "always".into();
        let mut redundant = sample(side);
        redundant["moves"] =
            json!([{"kind":"timing","actor":side,"window":window,"policy":"smart"}]);
        for (position, valid) in [(duplicate, 1), (edited, 0), (redundant, 0)] {
            let result = record(&position);
            assert!(result["error"]["key"].is_string(), "{position}");
            assert_eq!(result["validCount"], valid);
        }
        let reset = apply(&mut draft, action("smart"));
        assert_eq!(reset["validCount"], 2);
        assert!(reset["view"]["stops"].get(window).is_none());
        assert_eq!(record(&draft)["view"], reset["view"]);
    }
    // A checkbox and a per-window stop can represent the same effective
    // payment policy, even though their storage fields differ.
    let mut draft = sample(Side::Runner);
    apply(&mut draft, json!({"key":"funding"}));
    draft["moves"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"timing","actor":"runner","window":"payment","policy":"always"}));
    let result = record(&draft);
    assert!(result["error"]["key"].is_string());
    assert_eq!(result["validCount"], 1);
    assert_eq!(result["view"]["manualFunding"], true);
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
    assert!(p["moves"][1]["variant"].is_string());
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

fn every_row(b: &Value, key: &Value) -> Value {
    let ice = &remote(&b["view"])["ice"][0];
    let rows = ice["subs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| &row["rowId"])
        .collect::<Vec<_>>();
    json!({"key":key, "plan":{"breakPlan":{"ice":ice["uid"],"subs":rows}}})
}

#[test]
fn recording_every_row_and_the_full_button_agree_for_solver_and_opponent() {
    let mut p = starter();
    let mut opponent = p.clone();
    let encounter = run(&mut p);
    let direct = |b: &Value| every_row(b, &key(b, |a| a["breakQuote"].is_object()));
    let full = |b: &Value| json!({"key":key(b, |a| a["dynamic"] == "auto-pump-and-break")});
    assert_ne!(direct(&encounter)["key"], full(&encounter)["key"]);
    let mut shortcut = p.clone();
    let quick = apply(&mut shortcut, full(&encounter));
    let mut b = apply(&mut p, direct(&encounter));
    assert_eq!(p["moves"], shortcut["moves"]);
    let recorded = &p["moves"][1];
    assert_eq!(recorded["subroutines"], json!([0, 1]));
    assert_eq!(recorded["credits"], 1);
    assert!(recorded["variant"].is_string());
    assert_eq!(b["view"]["runner"]["credits"], 4);
    assert_eq!(broken(&b), [0, 1]);
    assert_eq!(b["view"], quick["view"]);
    assert_eq!(b["view"], record(&p)["view"]);

    opponent["side"] = "corp".into();
    opponent["active"] = "runner".into();
    opponent["target"]["kind"] = "score".into();
    let capture =
        |p: &Value| author_play(&json!({"mode":"record","capture":true}), p.clone()).unwrap();
    let opening = capture(&opponent);
    opponent["decisions"] = json!([{"at":opening["offer"]["step"]["at"],"move":p["moves"][0]}]);
    let mut pause = capture(&opponent);
    // The Corp owns the pass before this Runner encounter. Record it
    // explicitly so a reopened reply starts from the same decision.
    if pause["view"]["side"] == "corp" {
        assert_eq!(pause["view"]["actions"].as_array().unwrap().len(), 1);
        let pass = key(&pause, |a| a["kind"] == "continue");
        pause = author_play(
            &json!({"mode":"record","capture":true,"action":{"key":pass}}),
            opponent.clone(),
        )
        .unwrap();
        opponent["moves"] = pause["moves"].clone();
    }
    assert_eq!(pause["view"]["side"], "runner");
    assert_eq!(pause["steps"][0]["rule"], 0);
    for action in [direct(&pause), full(&pause)] {
        let preview = author_play(
            &json!({"mode":"record","stop":1,"reply":action}),
            opponent.clone(),
        )
        .unwrap();
        assert_eq!(&preview["offer"]["preview"]["move"], recorded);
        assert_eq!(preview["view"], pause["view"]);
    }
    opponent["decisions"]
        .as_array_mut()
        .unwrap()
        .push(json!({"at":pause["offer"]["step"]["at"],"move":recorded}));
    let resumed = capture(&opponent);
    assert_eq!(resumed["steps"][1]["rule"], 1);
    assert_eq!(resumed["view"]["runner"]["credits"], 4);
    assert_eq!(broken(&resumed), [0, 1]);

    for _ in 0..4 {
        let next = key(&b, |a| a["kind"] == "continue" || a["access"] == "steal");
        b = apply(&mut p, json!({"key":next}));
        if b["verified"] == true {
            break;
        }
    }
    assert_eq!(b["verified"], true);
    verify(&p);
}

#[test]
fn appending_to_an_unversioned_copy_line_keeps_both_explicit_passes() {
    let mut p = starter();
    p.as_object_mut().unwrap().remove("solutionVersion");
    p["rig"] = json!([{"id":"baba_yaga","hosted":["corroder"]},"cybersolutions_mem_chip"]);
    p["servers"][1]["ice"] = json!(["ice_wall"]);
    p["moves"] = json!([
        {"actor":"runner","kind":"run","server":"remote1"},
        {"actor":"runner","kind":"pass"},
        {"actor":"runner","kind":"pass"}
    ]);
    let before = record(&p);
    assert_eq!(before["validCount"], 3);
    let button = key(&before, |a| {
        a["dynamic"] == "pump" && a["id"] == "baba_yaga"
    });
    let appended = apply(&mut p, json!({"key":button}));
    assert_eq!(appended["validCount"], 4);
    assert_eq!(appended["view"]["runner"]["credits"], 4);
    assert!(appended.get("solutionVersion").is_none());
    assert_eq!(record(&p)["view"], appended["view"]);
}

#[test]
fn copied_pumps_with_identical_legacy_modes_bind_the_selected_grant_in_each_edition() {
    let mut recorded: Option<Value> = None;
    for version in [12, CURRENT_TIMING] {
        let mut p = starter();
        p["solutionVersion"] = version.into();
        p["runner"]["credits"] = json!(10);
        p["rig"] =
            json!([{"id":"baba_yaga","hosted":["corroder","paperclip"]},"cybersolutions_mem_chip"]);
        p["servers"][1]["ice"] = json!(["wall_of_static"]);
        let mut b = run(&mut p);
        if version == 12 {
            for _ in 0..2 {
                let pass = key(&b, |a| a["kind"] == "continue");
                b = apply(&mut p, json!({"key":pass}));
            }
        }
        let corroder = |a: &Value| {
            a["id"] == "baba_yaga" && a["dynamic"] == "pump" && a["encounterBreak"].is_null()
        };
        for _ in 0..3 {
            let boost = key(&b, corroder);
            b = apply(&mut p, json!({"key":boost}));
        }
        // At strength 3, Baba Yaga matches the ice and Paperclip does
        // not. An old "pump" opens Paperclip's X choice. A new "pump"
        // immediately spends one credit on Corroder.
        assert_eq!(b["view"]["runner"]["credits"], 7);
        let button = if version == 12 {
            key(&b, |a| {
                a["id"] == "baba_yaga" && a["encounterBreak"].is_string()
            })
        } else {
            key(&b, corroder)
        };
        let after = apply(&mut p, json!({"key":button}));
        let step = p["moves"].as_array().unwrap().last().unwrap();
        assert_eq!(step["mode"], "pump");
        assert!(step["variant"].is_string());
        if let Some(mut other) = recorded.replace(step.clone()) {
            assert_ne!(other["variant"], step["variant"]);
            let mut swapped = p.clone();
            let steps = swapped["moves"].as_array_mut().unwrap();
            *steps.last_mut().unwrap() = other.clone();
            let valid = steps.len() - 1;
            assert_eq!(record(&swapped)["validCount"], valid);
            other["variant"] = step["variant"].clone();
            assert_eq!(&other, step);
        }
        assert_eq!(
            after["view"]["runner"]["credits"],
            if version == 12 { 7 } else { 6 }
        );
        assert_eq!(record(&p)["view"], after["view"]);
    }
}

#[test]
fn copied_boost_records_the_recipient_mode_and_reopens_old_scripts() {
    for print in ["corroder", "paperclip"] {
        let mut p = starter();
        p["rig"] = json!([{"id":"baba_yaga","hosted":[print]},"cybersolutions_mem_chip"]);
        p["servers"][1]["ice"] = json!(["ice_wall"]);
        let encounter = run(&mut p);
        let button = key(&encounter, |a| {
            a["dynamic"] == "pump" && a["id"] == "baba_yaga"
        });
        let after = apply(&mut p, json!({"key":button}));
        assert_eq!(p["moves"][1]["mode"], "pump");
        assert_eq!(record(&p)["view"], after["view"]);
        // A pre-13 script had no grant selector and also recorded
        // explicit passes for Corroder.
        p["solutionVersion"] = json!(12);
        assert!(
            p["moves"][1]
                .as_object_mut()
                .unwrap()
                .remove("variant")
                .is_some()
        );
        let offset = if print == "corroder" { 2 } else { 0 };
        if print == "corroder" {
            p["moves"][1].as_object_mut().unwrap().remove("mode");
            for _ in 0..offset {
                p["moves"]
                    .as_array_mut()
                    .unwrap()
                    .insert(1, json!({"actor":"runner","kind":"pass"}));
            }
        } else {
            p["moves"][1]["mode"] = json!("break");
        }
        let reopened = record(&p);
        assert_eq!(reopened["validCount"], 2 + offset);
        assert_eq!(
            reopened["view"]["runner"]["credits"],
            after["view"]["runner"]["credits"]
        );
        assert_eq!(reopened["view"]["phase"], after["view"]["phase"]);
        assert_eq!(reopened["view"]["rig"], after["view"]["rig"]);
        p["moves"][1 + offset]["mode"] = json!("unrelated");
        assert_eq!(record(&p)["validCount"], 1 + offset);
    }
}

#[test]
fn two_equal_prices_on_one_breaker_preserve_the_printed_activation() {
    use trace7_live::manual::{Action as Offered, RunChoice};
    // Rainbow is both a code gate and a sentry with a single row. Savant's
    // fixed pair can break that last row and costs as much as the single.
    let mut p = starter();
    p["rig"] = json!(["savant", "cybersolutions_mem_chip"]);
    p["servers"][1]["ice"] = json!(["rainbow"]);
    let b = run(&mut p);
    let mut editor = Editor::open(&p, &p, Side::Runner).unwrap();
    editor
        .play(&Input::deserialize(&json!({"mode":"record"})).unwrap())
        .unwrap();
    let game = &editor.game;
    let menu = Menu::new(game, Side::Runner).unwrap();
    let actions = game.menu(Side::Runner);
    let button = key(&b, |a| a["dynamic"] == "auto-pump-and-break");
    let full = &actions[menu.key_index(button.as_str().unwrap()).unwrap()];
    let terms = game.trusted_game().action_terms(full).full_break.unwrap();
    let mut quick = p.clone();
    apply(&mut quick, json!({"key":button}));
    let mut shifted = p.clone();
    shifted["id"] = json!("another-id");
    shifted["corp"]["deck"]
        .as_array_mut()
        .unwrap()
        .push(json!("ice_wall"));
    let next = self::record(&shifted);
    let shifted_button = key(&next, |a| a["dynamic"] == "auto-pump-and-break");
    assert_ne!(button, shifted_button);
    let mut repeated = shifted.clone();
    apply(&mut repeated, json!({"key":shifted_button}));
    assert_eq!(quick["moves"], repeated["moves"]);
    let mut distinct = 0;
    for (action, signed) in actions.iter().zip(menu.offer_keys()) {
        if !matches!(
            action,
            Offered::Encounter(RunChoice::Break { .. } | RunChoice::Alternate { .. })
        ) {
            continue;
        }
        let projected = b["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|offer| offer["key"] == signed.as_str())
            .unwrap();
        assert_eq!(
            projected["fullBreakActivation"] == true,
            terms.activation() == action
        );
        let mut chosen = p.clone();
        let result = apply(&mut chosen, every_row(&b, &json!(signed)));
        let record = &chosen["moves"][1];
        assert_eq!(record["credits"], 2);
        assert!(record["variant"].is_string());
        assert_eq!(result["view"]["runner"]["credits"], 3);
        assert_eq!(broken(&result), [0]);
        assert_eq!(result["view"], self::record(&chosen)["view"]);
        shifted["moves"] = chosen["moves"].clone();
        let replayed = self::record(&shifted);
        assert_eq!(replayed["validCount"], 2);
        assert_eq!(broken(&replayed), [0]);
        let mut legacy = Step::deserialize(record).unwrap();
        let restored = legacy.offered(&menu).unwrap();
        // Before row selectors, an activation variant also matched its
        // full shortcut. Both must rebind to the same exact offer today.
        let old = menu
            .offer_variant(&legacy, menu.key_index(signed).unwrap())
            .unwrap();
        assert_ne!(legacy.variant.as_ref(), Some(&old));
        legacy.variant = Some(old);
        assert_eq!(legacy.offered(&menu).unwrap().action(), restored.action());
        if terms.activation() == action {
            assert_eq!(record, &quick["moves"][1]);
            assert_eq!(restored.action(), full);
        } else {
            assert_ne!(record, &quick["moves"][1]);
            assert_eq!(restored.action(), action);
        }
        distinct += 1;
    }
    assert_eq!(distinct, 2);
    quick["moves"][1].as_object_mut().unwrap().remove("variant");
    assert_eq!(record(&quick)["validCount"], 1);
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
