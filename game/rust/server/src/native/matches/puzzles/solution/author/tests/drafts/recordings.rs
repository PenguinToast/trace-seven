//! Authored lines are revalidated with the current rules. Old timing
//! numbers remain metadata, never an instruction to run an old rule.
use super::super::super::super::verify as verify_line;
use super::{copies::replay, *};

#[test]
fn recording_timing_controls_opens_the_same_boost_window_after_seeking() {
    let mut p = starter();
    let mut b = apply(&mut p, json!({"key":"stop/initiation/always"}));
    assert_eq!(b["view"]["stops"]["initiation"], "always");
    for (key, field) in [("windows", "manualWindows"), ("hold", "holding")] {
        b = apply(&mut p, json!({"key":key}));
        assert_eq!(b["view"][field], true);
        b = apply(&mut p, json!({"key":key}));
        assert_ne!(b["view"][field], true);
    }
    let advance = |p: &mut Value, b: &Value, kind: &str| {
        let k = key(b, |a| match kind {
            "pass" | "approach" => a["kind"] == "continue",
            "run" => a["kind"] == "run" && a["server"] == "remote1",
            "ability" => a["dynamic"] == "pump" || a["kind"] == "ability",
            "break" => a["dynamic"] == "auto-pump-and-break",
            "steal" => a["access"] == "steal",
            _ => false,
        });
        apply(p, json!({"key":k}))
    };
    b = advance(&mut p, &b, "pass");
    b = advance(&mut p, &b, "run");
    assert_eq!(b["view"]["window"], "initiation");
    let paused = p.clone();
    let at = b["view"].clone();
    b = advance(&mut p, &b, "ability");
    assert!(
        b["view"]["runner"]["credits"].as_i64().unwrap()
            < at["runner"]["credits"].as_i64().unwrap()
    );
    for kind in ["pass", "break", "approach", "steal"] {
        b = advance(&mut p, &b, kind);
    }
    assert_eq!(b["verified"], true);
    assert_eq!(record(&paused)["view"], at);
    let movie = replay(&p, Side::Runner);
    assert_eq!(
        movie["moves"][1],
        json!({"kind":"timing","window":"initiation","policy":"always","actor":"runner"})
    );
    assert_eq!(
        movie["moves"][2],
        json!({"kind":"pause","when":"all","enabled":true,"actor":"runner"})
    );
    assert_eq!(
        movie["moves"][5],
        json!({"kind":"pause","when":"next","enabled":false,"actor":"runner"})
    );
    let preview = author_play(&json!({"mode":"preview"}), p).unwrap();
    assert_eq!(preview["view"]["stops"], json!({}));
}

#[test]
fn an_install_after_an_old_recording_quotes_the_same_live_split_on_reopen() {
    let mut p = starter();
    p["solutionVersion"] = 7.into();
    p["clicks"] = 3.into();
    p["runner"]["hand"] = json!(["the_twinning"]);
    p["runner"]["credits"] = 3.into();
    p["rig"] = json!([{"id":"paladin_poemu","counters":{"credit":3}}]);
    p["moves"] = json!([{"kind":"credit","actor":"runner"}]);
    let prefix = record(&p);
    let split = apply(
        &mut p,
        json!({"key":key(&prefix,|a|a["id"]=="the_twinning")}),
    );
    assert_eq!(split["moves"][0], prefix["moves"][0]);
    assert_eq!(split["view"]["funding"]["cost"], 3);
    assert_eq!(record(&p)["view"], split["view"]);
    p["moves"][1]["resumeTiming"] = 9.into();
    let old = record(&p);
    assert!(old.get("error").is_none());
    assert_eq!(old["view"]["funding"], split["view"]["funding"]);
    assert_eq!(old["view"]["rig"][0]["counters"]["credit"], 3);
    assert_eq!(old["view"]["runner"]["credits"], 4);
    p["moves"][1]["resumeTiming"] = (CURRENT_TIMING + 1).into();
    assert!(Step::deserialize(&p["moves"][1]).is_err());
}

#[test]
fn a_portable_archive_slot_excludes_the_same_title_in_hq_after_renaming() {
    let mut p = shipped("pocket-change");
    p["id"] = "another-pocket".into();
    let first = p["moves"][0].clone();
    replay(&p, Side::Corp);
    p["moves"] = json!([]);
    let mut v = record(&p)["view"].take();
    let menu = v["actions"].as_array_mut().unwrap();
    menu.reverse();
    for a in menu.iter_mut() {
        a.as_object_mut().unwrap().remove("labelMessage");
    }
    let choice = Step::deserialize(&first).unwrap();
    let i = choice.resolve(&v).unwrap();
    let a = v["actions"][i].clone();
    assert_eq!(a["card"], v["corp"]["discard"][0]["uid"]);
    assert_ne!(a["card"], v["corp"]["hand"][0]["uid"]);
    let mut loose = first.clone();
    loose["card"].as_object_mut().unwrap().remove("uid");
    assert!(Step::deserialize(&loose).unwrap().resolve(&v).is_none());
    v["actions"].as_array_mut().unwrap().push(a);
    assert!(choice.resolve(&v).is_none());
}

#[test]
fn a_split_must_name_the_exact_accounts_and_pay_the_full_price() {
    let mut p = shipped("service-entrance");
    let i = p["moves"]
        .as_array()
        .unwrap()
        .iter()
        .position(|m| m["kind"] == "pay")
        .unwrap();
    let remaining = json!([{"account":"pool","credits":1}]);
    p["moves"][i]["credits"] = 2.into();
    p["moves"][i]["remaining"] = remaining.clone();
    let saved = replay(&p, Side::Runner);
    let paid = saved["moves"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["kind"] == "pay")
        .unwrap();
    assert_eq!(paid["remaining"], remaining);
    for invalid in [
        json!({"account":"run","credits":1}),
        json!({"account":"pool","credits":0}),
    ] {
        p["moves"][i]["remaining"][0] = invalid;
        assert!(verify_line(&p, Side::Runner, 0).is_err());
    }
}

#[test]
fn an_uncommitted_payment_never_spends_stealth_automatically_on_an_old_line() {
    let mut p = shipped("cover-charge");
    p["solutionVersion"] = 6.into();
    p["rig"] = json!([{"id":"touchstone","counters":{"credit":3}}]);
    p["runner"]["credits"] = 12.into();
    p["runner"]["deck"] = json!(["afterimage"]);
    let pending = record(&p);
    assert_eq!(pending["view"]["funding"]["cost"], 5);
    assert_eq!(pending["view"]["rig"][0]["counters"]["credit"], 4);
    assert!(pending["error"].is_object());
    for (spent, total, left) in [(0, 10, 4), (3, 13, 1)] {
        let mut part = p.clone();
        part["moves"].as_array_mut().unwrap().insert(6,json!({
            "kind":"pay","actor":"runner","account":"card","source":{"id":"touchstone"},"credits":spent,
            "remaining":[{"account":"pool","credits":5-spent}]
        }));
        for version in [6, CURRENT_TIMING] {
            part["solutionVersion"] = version.into();
            let movie = replay(&part, Side::Runner);
            let end = movie["views"].as_array().unwrap().last().unwrap();
            assert_eq!(end["runner"]["credits"], total);
            assert_eq!(end["rig"][0]["counters"]["credit"], left);
        }
    }
}

#[test]
fn the_same_turn_start_choice_is_available_under_old_timing_metadata() {
    let mut p = shipped("eviction-notice");
    p["servers"] = json!([{"id":"remote1","ice":["kessleroid"],"root":[{"id":"clearinghouse","rezzed":true,"counters":{"advancement":5}}]}]);
    let moves = p["moves"].as_array().unwrap();
    let final_move = moves.last().unwrap().clone();
    p["moves"] = json!([moves[0], moves[2]]);
    for version in [2, CURRENT_TIMING] {
        p["solutionVersion"] = version.into();
        let preview = record(&p);
        assert_eq!(preview["view"]["earlyChoice"]["id"], "clearinghouse");
        assert_eq!(preview["view"]["window"], "start-window");
        assert_eq!(preview["solutionVersion"], version);
        let mut full = p.clone();
        full["moves"]
            .as_array_mut()
            .unwrap()
            .push(final_move.clone());
        replay(&full, Side::Corp);
    }
}

#[test]
fn an_explicit_start_pass_keeps_the_holo_man_move_and_destination() {
    let mut p = shipped("eviction-notice");
    p["target"] = json!({"kind":"score"});
    p["servers"] = json!([{"id":"remote1","ice":["kessleroid"],"root":[
        {"id":"offworld_office","counters":{"advancement":3}},{"id":"the_holo_man","rezzed":true}
    ]}]);
    p["moves"] = json!([
        {"kind":"credit","actor":"corp"},{"kind":"end-turn","actor":"corp"},{"kind":"pass","actor":"corp"},
        {"kind":"choice","actor":"corp","purpose":"moveUpgrade","server":"hq","source":{"id":"the_holo_man"}},
        {"kind":"advance","actor":"corp","card":{"id":"offworld_office"},"credits":1},
        {"kind":"score","actor":"corp","card":{"id":"offworld_office"}}
    ]);
    for version in [3, CURRENT_TIMING] {
        p["solutionVersion"] = version.into();
        let mut prefix = p.clone();
        prefix["moves"].as_array_mut().unwrap().truncate(2);
        assert_eq!(record(&prefix)["view"]["earlyChoice"]["id"], "the_holo_man");
        for after_pass in [false, true] {
            let mut draft = prefix.clone();
            if after_pass {
                draft["moves"]
                    .as_array_mut()
                    .unwrap()
                    .push(p["moves"][2].clone());
            }
            let decline = key(&record(&draft), |a| {
                a["pickPurpose"] == "moveUpgrade" && a["mode"] == "decline"
            });
            apply(&mut draft, json!({"key":decline}));
            let moves = draft["moves"].as_array_mut().unwrap();
            let mut answer = moves.last().unwrap().clone();
            assert!(answer.as_object_mut().unwrap().remove("variant").is_some());
            assert_eq!(
                &answer,
                &json!({
                    "kind":"choice","actor":"corp","purpose":"moveUpgrade","mode":"decline",
                    "source":{"id":"the_holo_man"}
                })
            );
            moves.extend_from_slice(&p["moves"].as_array().unwrap()[4..]);
            assert_eq!(record(&draft)["verified"], true);
            replay(&draft, Side::Corp);
        }
        let out = record(&p);
        assert_eq!(out["moves"], p["moves"]);
        assert_eq!(out["verified"], true, "{}", out["error"]);
        replay(&p, Side::Corp);
    }
}

#[test]
fn an_approach_answer_is_linked_to_its_offer_only_if_both_players_pass() {
    let mut p = shipped("cover-charge");
    let tape = replay(&p, Side::Runner);
    let paid = &tape["moves"][6];
    assert_eq!(paid["kind"], "choice");
    assert_eq!(paid["mode"], "pay");
    assert_eq!(paid["credits"], 5);
    assert_eq!(tape["moves"][7], json!({"kind":"private","actor":"corp"}));
    let credits = |i: usize| tape["views"][i]["runner"]["credits"].as_i64().unwrap();
    assert_eq!(credits(6), credits(5));
    assert_eq!(credits(7), credits(6) - 5);

    p["servers"][0]["root"]
        .as_array_mut()
        .unwrap()
        .push(json!("mavirus"));
    p["corp"]["credits"] = json!(3);
    p["moves"].as_array_mut().unwrap().insert(5,json!({"kind":"choice","actor":"runner","source":{"id":"manegarm_skunkworks"},"purpose":"mode","mode":"end"}));
    let interrupted = replay(&p, Side::Runner);
    assert_eq!(
        interrupted["moves"][6],
        json!({"kind":"pass","actor":"runner"})
    );
    assert!(
        interrupted["moves"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["kind"] == "choice" && m["mode"] == "pay")
    );
}

#[test]
fn authored_commands_missing_implicit_payments_are_never_repaired_by_title_or_id() {
    use super::super::super::super::catalog;
    for name in ["service-entrance", "leapfrog"] {
        let original = shipped(name);
        let mut p = original.clone();
        p.as_object_mut().unwrap().remove("solutionVersion");
        p["moves"].as_array_mut().unwrap().retain(|m| {
            m["kind"] != "pay"
                && !(name == "leapfrog"
                    && m["kind"] == "install"
                    && m["card"]["id"] == "flux_capacitor")
        });
        assert!(verify_line(&p, Side::Runner, 0).is_err());
        let upgraded = catalog(&p);
        assert_eq!(*upgraded, original);
        let movie = replay(upgraded, Side::Runner);
        assert!(
            movie["moves"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["kind"] == "pay")
        );
        p["title"] = "Edited".into();
        assert_eq!(catalog(&p), &p);
        assert!(verify_line(catalog(&p), Side::Runner, 0).is_err());
    }
}

#[test]
fn draft_timing_metadata_keeps_the_open_offer_and_the_exact_recorded_prefix() {
    let mut original = shipped("cover-charge");
    original.as_object_mut().unwrap().remove("solutionVersion");
    let mut partial = original.clone();
    partial["moves"].as_array_mut().unwrap().truncate(5);
    let prior = record(&partial);
    assert_eq!(prior["validCount"], 5);
    assert_eq!(prior["moves"], partial["moves"]);
    assert_eq!(prior["view"]["earlyChoice"]["id"], "manegarm_skunkworks");
    let mut fresh = partial.clone();
    fresh["solutionVersion"] = CURRENT_TIMING.into();
    assert_eq!(record(&fresh)["view"], prior["view"]);
    let mut first = original.clone();
    first["moves"] = json!([]);
    let opening = record(&first);
    let next = apply(
        &mut first,
        json!({"key":key(&opening,|a| a["id"]=="clean_getaway" && a["kind"]=="play")}),
    );
    assert_eq!(next["solutionVersion"], CURRENT_TIMING);
    let mut exact = original["moves"][0].clone();
    exact["clicks"] = 1.into();
    assert_eq!(next["moves"][0], exact);
    assert_eq!(record(&first)["view"], next["view"]);
    assert_eq!(
        super::super::super::super::catalog(&original),
        &shipped("cover-charge")
    );
}

#[test]
fn a_rez_interrupts_old_and_new_approach_answers_without_replaying_the_previous_decision() {
    let mut p = shipped("cover-charge");
    p.as_object_mut().unwrap().remove("solutionVersion");
    p["servers"][0]["root"]
        .as_array_mut()
        .unwrap()
        .push(json!("mavirus"));
    p["corp"]["credits"] = json!(3);
    p["clicks"] = json!(4);
    let next = p["moves"].as_array().unwrap()[3..].to_vec();
    p["moves"].as_array_mut().unwrap().truncate(5);
    let old = record(&p);
    assert_eq!(old["view"]["corp"]["credits"], 3);
    let mut current = p.clone();
    current["solutionVersion"] = CURRENT_TIMING.into();
    assert_eq!(record(&current)["view"], old["view"]);
    let end = json!({"kind":"choice","actor":"runner","source":{"id":"manegarm_skunkworks"},"purpose":"mode","mode":"end"});
    p["moves"].as_array_mut().unwrap().push(end.clone());
    let after_rez = record(&p);
    assert_eq!(
        after_rez["view"]["corp"]["credits"], 0,
        "{} {} {} {}",
        after_rez["error"], after_rez["validCount"], after_rez["steps"], after_rez["view"]["phase"]
    );
    assert_ne!(after_rez["view"]["phase"], "action");
    // The first answer was canceled. Today's explicit second decline ends it.
    p["moves"].as_array_mut().unwrap().push(end);
    let mut b = record(&p);
    assert_eq!(b["view"]["phase"], "action");
    for m in next {
        let i = Step::deserialize(&m).unwrap().index(&b["view"]).unwrap();
        let k = b["view"]["actions"][i]["key"].clone();
        b = apply(&mut p, json!({"key":k}));
        if m["kind"] == "approach" {
            assert_eq!(b["view"]["earlyChoice"]["id"], "manegarm_skunkworks");
        }
    }
    assert_eq!(b["verified"], true);
    replay(&p, Side::Runner);
    p["moves"][7]["resumeTiming"] = (CURRENT_TIMING + 1).into();
    assert!(Step::deserialize(&p["moves"][7]).is_err());
}

#[test]
fn an_edited_start_preserves_the_commands_and_allows_the_same_override_after_reopen() {
    let mut p = shipped("eviction-notice");
    let card = json!({"id":"offworld_office"});
    p["solutionVersion"] = 4.into();
    p["target"] = json!({"kind":"score"});
    p["servers"].as_array_mut().unwrap().truncate(1);
    p["servers"][0]["root"] = json!([
        {"id":"offworld_office","counters":{"advancement":3}},
        {"id":"la_costa_grid","rezzed":true}
    ]);
    p["moves"] = json!([
        {"kind":"credit","actor":"corp"},
        {"kind":"end-turn","actor":"corp"},
        {"kind":"pass","actor":"corp"},
        {"kind":"select","actor":"corp","purpose":"advance","targets":[card]},
        {"kind":"score","actor":"corp","card":card}
    ]);
    let mut prefix = p.clone();
    prefix["moves"].as_array_mut().unwrap().truncate(2);
    assert_eq!(super::super::super::super::catalog(&prefix), &prefix);
    let record = |definition: &Value| {
        crate::native::puzzles::author_recording(&json!({
            "mode":"record", "puzzle":definition, "moves":prefix["moves"],
        }))
        .unwrap()
    };
    let start = record(&prefix);
    assert_eq!(start["solutionVersion"], 4);
    assert_eq!(start["moves"], prefix["moves"]);
    assert_eq!(
        start["view"]["earlyChoice"]["id"], "la_costa_grid",
        "{:?} {:?}",
        start["view"]["actions"], start["error"]
    );
    let recorded = p["moves"].clone();
    for version in [4, CURRENT_TIMING] {
        p["solutionVersion"] = version.into();
        let latest = super::super::super::super::catalog(&p);
        assert_eq!(latest["moves"], recorded);
        let resumed = record(latest);
        assert_eq!(resumed["view"], start["view"]);
        replay(latest, Side::Corp);
    }
}

#[test]
fn an_untouched_credit_split_preserves_the_hold_and_the_explicit_spend_wins_on_both_versions() {
    let mut p = shipped("cover-charge");
    p["solutionVersion"] = 7.into();
    p["rig"] = json!([{"id":"paladin_poemu","counters":{"credit":1}}]);
    p["runner"]["hand"]
        .as_array_mut()
        .unwrap()
        .push("the_twinning".into());
    p["runner"]["credits"] = 6.into();
    p["clicks"] = 3.into();
    let install =
        json!({"kind":"install","actor":"runner","card":{"id":"the_twinning"},"credits":3});
    p["moves"].as_array_mut().unwrap().insert(0, install);
    assert_eq!(super::super::super::super::catalog(&p), &p);
    let mut prefix = p.clone();
    prefix["moves"].as_array_mut().unwrap().truncate(1);
    assert_eq!(record(&prefix)["view"]["runner"]["credits"], 6);
    p["moves"].as_array_mut().unwrap().insert(
        1,
        json!({
            "kind":"pay","actor":"runner","account":"card","source":{"id":"paladin_poemu"},
            "credits":0,"remaining":[{"account":"pool","credits":3}]
        }),
    );
    for version in [7, CURRENT_TIMING] {
        p["solutionVersion"] = version.into();
        let movie = replay(&p, Side::Runner);
        assert_eq!(movie["moves"][2]["kind"], "pay");
        assert_eq!(movie["views"][2]["runner"]["credits"], 3);
    }
}

#[test]
fn capturing_an_opponent_install_leaves_a_version_eight_draft_intact_at_payment() {
    let mut p = sample(Side::Corp);
    p["active"] = "runner".into();
    p["runner"]["hand"] = json!(["the_twinning"]);
    p["rig"] = json!([{"id":"paladin_poemu","counters":{"credit":3}}]);
    let capture =
        |def: &Value| author_play(&json!({"mode":"record","capture":true}), def.clone()).unwrap();
    let opening = capture(&p);
    let offer = &opening["offer"];
    let install = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["move"]["kind"] == "install")
        .unwrap();
    p["decisions"] = json!([{"at":offer["step"]["at"],"move":install["move"]}]);
    p["solutionVersion"] = 8.into();
    assert_eq!(super::super::super::super::catalog(&p), &p);
    let resumed = capture(&p);
    assert_eq!(resumed["solutionVersion"], 8);
    assert_eq!(resumed["view"]["funding"]["sources"][0]["suggested"], 3);
}

#[test]
fn solver_and_reply_preserve_the_same_split_across_duplicate_accounts() {
    let opening = |side| {
        let mut p = sample(side);
        p["active"] = "runner".into();
        p["timing"] = json!({"runner":{"stops":{"payment":"always"}}});
        p["runner"]["hand"] = json!(["buzzsaw"]);
        p["rig"] = json!([
            {"id":"sahasrara","counters":{"credit":2}},
            {"id":"sahasrara","counters":{"credit":2}}
        ]);
        p
    };
    let capture =
        |p: &Value| author_play(&json!({"mode":"record","capture":true}), p.clone()).unwrap();
    let mut p = opening(Side::Corp);
    let install = capture(&p);
    let offer = &install["offer"];
    let movement = &offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["move"]["kind"] == "install")
        .unwrap()["move"];
    p["decisions"] = json!([{"at":offer["step"]["at"],"move":movement}]);
    let pay = capture(&p);
    let split = |board: &Value, first| {
        let sources = &board["view"]["funding"]["sources"];
        assert_eq!(sources.as_array().map(Vec::len), Some(3), "{sources}");
        let key = key(board, |o| o["mode"] == first);
        // UI order can differ from the rules' account order.
        json!({"key":key,"plan":{"fundingPlan":[
            {"source":"pool","amount":2},
            {"source":sources[1]["uid"],"amount":2-first},
            {"source":sources[0]["uid"],"amount":first}
        ]}})
    };
    let inspect = |p: &Value, action: Value| {
        author_play(&json!({"mode":"record","stop":1,"reply":action}), p.clone()).unwrap()
    };
    for first in [0, 2] {
        let preview = inspect(&p, split(&pay, first));
        assert_eq!(preview["view"], pay["view"]);
        assert_eq!(preview["moves"], json!([]));
        let staged = &preview["offer"]["preview"];
        let recorded = &staged["move"];
        assert_eq!(recorded["source"]["uid"], "rig.1");
        assert_eq!(recorded["credits"], first);
        assert_eq!(recorded["remaining"][0]["source"]["uid"], "rig.2");
        assert_eq!(recorded["remaining"][0]["credits"], 2 - first);
        assert!(staged["caption"].is_object());

        let mut solver = opening(Side::Runner);
        let before = record(&solver);
        let button = key(&before, |a| a["id"] == "buzzsaw");
        let payment = apply(&mut solver, json!({"key":button}));
        let played = apply(&mut solver, split(&payment, first));
        assert_eq!(&solver["moves"][1], recorded);
        assert_eq!(played["states"][1]["caption"], staged["caption"]);
        assert_eq!(record(&solver)["states"][1]["caption"], staged["caption"]);

        let mut saved = p.clone();
        saved["decisions"].as_array_mut().unwrap().push(json!({
            "at":pay["offer"]["step"]["at"],"move":recorded
        }));
        let reopened = author_play(&json!({"mode":"record","stop":1}), saved.clone()).unwrap();
        let option = reopened["offer"]["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["key"] == reopened["offer"]["selected"])
            .unwrap();
        assert_eq!(&option["move"], recorded);
        assert_eq!(option["caption"], staged["caption"]);
        let spent = capture(&saved);
        assert_eq!(spent["view"]["runner"]["credits"], 2);
        assert_eq!(spent["steps"][1]["rule"], 1);
        for (i, credits) in [2 - first, first].into_iter().enumerate() {
            let balance = &spent["view"]["rig"][i]["counters"]["credit"];
            assert_eq!(balance.as_i64().unwrap_or_default(), credits);
        }
        saved["decisions"][1]["move"]["remaining"][0]["source"]["uid"] = "rig.1".into();
        let rejected = capture(&saved);
        assert_eq!(rejected["view"]["funding"], pay["view"]["funding"]);
        assert_eq!(rejected["view"]["runner"]["credits"], 4);
        // Old scripts recorded only the print. Do not retroactively
        // require them to identify an account by slot.
        let old = &mut saved["decisions"][1]["move"];
        old["source"].as_object_mut().unwrap().remove("uid");
        old["remaining"][0]["source"]
            .as_object_mut()
            .unwrap()
            .remove("uid");
        assert_eq!(capture(&saved)["view"]["runner"]["credits"], 2);
    }
    let mut stale = split(&pay, 0);
    stale["key"] = "stale".into();
    let rejected = inspect(&p, stale);
    assert!(rejected["offer"].is_null() && rejected["error"].is_object());
    assert_eq!(rejected["view"]["side"], "corp");
    assert_eq!(rejected["moves"], json!([]));
}
