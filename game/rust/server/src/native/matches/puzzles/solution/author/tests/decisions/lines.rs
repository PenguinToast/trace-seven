//! Alternatives can share equivalent decisions. Only a legal, fully
//! reached line is a valid demonstration, and a defense cannot be a win.
use super::*;
use crate::native::matches::puzzles::check_scripts;

fn advertised(v: &Value) -> bool {
    check_scripts(v, true).is_ok()
}
fn no_remote_disclosure(p: &Value) {
    let replay = tape(p, Side::Runner, 1, &json!({})).unwrap();
    let views = replay["views"].as_array().unwrap();
    assert_eq!(views.last().unwrap()["winner"], "runner");
    for v in views {
        assert!(v["puzzleApproach"].is_null());
        let remote = v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "remote1")
            .unwrap();
        assert!(remote["ice"][0]["id"].is_null());
    }
    let portable = tape(p, Side::Runner, 1, &json!({"formatVersion":3})).unwrap();
    for s in portable["steps"].as_array().unwrap() {
        if s["move"]["actor"] == "corp" {
            assert_eq!(s["move"]["kind"], "private");
        }
    }
}

#[test]
fn a_defense_only_displaces_the_common_winning_response_when_its_condition_matches() {
    let (mut p, at) = opening();
    let first = json!({"at":at,"move":cmd("leave")});
    let mut next = at.clone();
    next["occurrence"] = 2.into();
    p["moves"] = moves("run jack-out credit run approach steal");
    p["decisions"] = json!([first,{"at":next,"move":cmd("leave")}]);
    p["alternatives"] = json!([{"defense":true,"moves":moves("run jack-out run"),"decisions":[first,{"at":next,"move":cmd("rez")}]}]);
    assert!(!advertised(&p));
    p["alternatives"][0]["decisions"][1]["when"] =
        json!({"side":"runner","resource":"credits","equals":5});
    assert!(advertised(&p));
    let actual = tape(&p, Side::Runner, 1, &json!({"formatVersion":3})).unwrap();
    let expected = tape(&p, Side::Runner, 0, &json!({"formatVersion":3})).unwrap();
    assert_eq!(actual["steps"], expected["steps"]);
    let mut editor = Editor::open(&p, &p["alternatives"][0], Side::Runner).unwrap();
    editor.plan = Plan::load(&p).unwrap().unwrap();
    editor
        .play(&Input::deserialize(&json!({"mode":"record"})).unwrap())
        .unwrap();
    assert_eq!(editor.plan.selected(), 1);
    assert!(editor.game.trusted_game().server("remote1").unwrap().ice[0].rezzed);
    p["alternatives"][0]["moves"] = moves("run jack-out run break approach steal");
    assert!(!advertised(&p));
}

#[test]
fn a_legacy_defense_needs_a_matching_preference() {
    let mut p = shipped("match-point");
    let advance = p["moves"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["kind"] == "advance")
        .unwrap()
        .clone();
    p["alternatives"][0]["defense"] = true.into();
    p["alternatives"][0]["moves"] = json!([advance,{"kind":"end-turn","actor":"corp"}]);
    assert_eq!(line(&p, 1)["verified"], true);
    assert!(advertised(&p));
    p["alternatives"][0]
        .as_object_mut()
        .unwrap()
        .remove("preferWhen");
    assert!(!advertised(&p));
}

#[test]
fn a_hosted_card_changing_ice_redirects_the_same_recorded_response() {
    let (mut p, _) = opening();
    p["servers"][0]["ice"] = json!([{"id":"kessleroid","hosted":["hush"]}]);
    let at = capture(&p)["offer"]["step"]["at"].clone();
    p["moves"] = moves("run break approach steal");
    p["decisions"] = json!([{"at":at,"move":cmd("rez")}]);
    let mut second = moves("run approach steal");
    second.as_array_mut().unwrap().insert(
        0,
        json!({"kind":"ability","actor":"runner","source":{"id":"hush"}}),
    );
    p["alternatives"] = json!([{"moves":second,"decisions":[{"at":at,"move":cmd("leave"),"when":{"zone":"ice","server":"remote1","hosts":[{"id":"maskirovka","position":1}],"card":"hush","equals":1}}]}]);
    assert!(
        advertised(&p),
        "{} {} {} {}",
        line(&p, 0)["error"],
        line(&p, 1)["error"],
        line(&p, 1)["view"]["actions"],
        line(&p, 1)["validCount"]
    );
    no_remote_disclosure(&p);
}

#[test]
fn a_common_pass_keeps_both_branches_until_the_later_approach() {
    let (mut p, at) = opening();
    let first = json!({"at":at,"move":cmd("leave")});
    let mut next = at.clone();
    next["occurrence"] = 2.into();
    p["moves"] = moves("run jack-out credit run break approach steal");
    p["decisions"] = json!([first,{"at":next,"move":cmd("rez"),"when":{"side":"runner","resource":"credits","atLeast":6}}]);
    let mut common = first.clone();
    common["when"] = json!({"zone":"hq","card":"hedge_fund","equals":1});
    p["alternatives"] = json!([{"moves":moves("run jack-out run approach steal"),"decisions":[common,{"at":next,"move":cmd("leave")}]}]);
    assert!(advertised(&p));
    no_remote_disclosure(&p);
    p["alternatives"][0]["moves"]
        .as_array_mut()
        .unwrap()
        .insert(2, cmd("credit"));
    verify(&p, Side::Runner, 0).unwrap();
    assert!(!advertised(&p));
}

#[test]
fn legacy_action_windows_are_unique_and_all_replies_must_be_reached() {
    let p = shipped("match-point");
    assert!(advertised(&p));
    let a = &p["alternatives"][0];
    let test = |replies: Value, moves: &Value| {
        let mut p = p.clone();
        p["alternatives"] = json!([{"replies":replies,"moves":moves}]);
        assert!(!advertised(&p), "{replies}");
    };
    let first = &a["replies"][0];
    let second = &a["replies"][1];
    let mut reverse = p["replies"].clone();
    reverse.as_array_mut().unwrap().reverse();
    test(json!([first, first]), &a["moves"]);
    test(reverse, &a["moves"]);
    let mut wrong = first.clone();
    wrong["move"] = p["moves"][0].clone();
    test(json!([wrong]), &a["moves"]);
    let mut bad = second.clone();
    bad["move"]["server"] = "remote9".into();
    test(json!([first, bad]), &a["moves"]);
    let mut extra = first.clone();
    extra["clicks"] = 6.into();
    test(json!([first, second, extra]), &a["moves"]);
    test(json!([first, second]), &p["moves"]);
    test(json!([second]), &a["moves"]);
    let mut forced = p.clone();
    forced["preferWhen"] = json!({"zone":"ice","server":"remote1","equals":2});
    assert!(!advertised(&forced));
}

#[test]
fn failure_to_install_prevents_a_followup_run_even_if_the_run_would_be_legal() {
    for hand in [json!(["cleaver"]), json!([])] {
        let mut p = shipped("match-point");
        p["runner"]["hand"] = hand.clone();
        let mut e = Editor::open(&p, &p, Side::Corp).unwrap();
        let mut plan = Plan::load(&p).unwrap().unwrap();
        plan.tie_break = 1;
        for kind in ["advance", "end-turn"] {
            let a = e.game.acting_view(Side::Corp).unwrap();
            let i = a["actions"]
                .as_array()
                .unwrap()
                .iter()
                .position(|a| a["kind"] == kind)
                .unwrap();
            e.apply(
                Side::Corp,
                BoardChoice::single(&e.game, Side::Corp, i).unwrap(),
            )
            .unwrap();
        }
        let reply = |e: &Editor, plan: &mut Plan, rev| {
            let seat = e.game.acting_view(Side::Runner).unwrap();
            plan.choose(&e.game, rev)
                .unwrap()
                .map(|c| seat["actions"][c.into_move().index(&e.game).unwrap()].clone())
        };
        let selected = reply(&e, &mut plan, 3);
        if hand.as_array().unwrap().is_empty() {
            assert!(selected.is_none());
            let menu = e.game.acting_view(Side::Runner).unwrap();
            let i = menu["actions"]
                .as_array()
                .unwrap()
                .iter()
                .position(|a| a["kind"] == "credit")
                .unwrap();
            e.apply(
                Side::Runner,
                BoardChoice::single(&e.game, Side::Runner, i).unwrap(),
            )
            .unwrap();
            let next = e.game.acting_view(Side::Runner).unwrap();
            assert!(
                next["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["kind"] == "run" && a["server"] == "remote1")
            );
            assert!(reply(&e, &mut plan, 4).is_none());
        } else {
            assert_eq!(selected.unwrap()["id"], "cleaver");
        }
    }
}

#[test]
fn an_order_stays_queued_across_a_draw_prompt_and_can_be_canceled() {
    let mut p = crate::native::matches::sample_position(Side::Corp);
    p["active"] = "runner".into();
    p["servers"].as_array_mut().unwrap().extend([
        json!({"id":"remote2","root":[{"id":"csr_campaign","rezzed":true,"counters":{"credit":6}}]}),
        json!({"id":"remote3","root":[{"id":"public_health_portal","rezzed":true}]}),
    ]);
    let opening = capture(&p);
    p["decisions"] = json!([{"at":opening["offer"]["step"]["at"],"move":cmd("credit")}]);
    p["moves"] = json!([cmd("leave")]);
    let start = record(&p);
    let keys = ["csr_campaign", "public_health_portal"].map(|id| key(&start, |a| a["id"] == id));
    let ordered = apply(&mut p, json!({"key":keys[0],"plan":{"orderKeys":keys}}));
    assert_eq!(
        ordered["view"]["reaction"]["queued"][0]["id"],
        "public_health_portal"
    );
    let canceled = apply(&mut p.clone(), json!({"key":"cancel-order"}));
    assert_eq!(
        canceled["moves"].as_array().unwrap().last().unwrap()["kind"],
        "cancel-order"
    );
    assert!(canceled["view"]["reaction"]["queued"].is_null());
    assert_eq!(
        canceled["view"]["promptMessage"],
        ordered["view"]["promptMessage"]
    );
    let mut b = ordered;
    for kind in ["yes", "advance", "score"] {
        let k = key(&b, |a| {
            if kind == "yes" {
                a["answer"] == true
            } else {
                a["kind"] == kind && a["id"] == "offworld_office"
            }
        });
        b = apply(&mut p, json!({"key":k}));
    }
    assert_eq!(b["verified"], true);
    let movie = tape(&p, Side::Corp, 0, &json!({"formatVersion":3})).unwrap();
    let steps = movie["steps"].as_array().unwrap();
    assert!(steps.iter().any(|s| s["move"]["kind"] == "order"));
    assert!(
        steps
            .iter()
            .all(|s| s["move"].get("variant").is_none() && s["move"].get("bundle").is_none())
    );
}

#[test]
fn a_legacy_action_plan_can_be_recaptured_with_all_its_alternate_lines() {
    let mut p = shipped("match-point");
    assert!(advertised(&p));
    for i in 0..2 {
        let script = if i == 0 { &p } else { &p["alternatives"][0] };
        let mut single = p.clone();
        for k in ["replies", "preferWhen", "alternatives"] {
            single.as_object_mut().unwrap().remove(k);
        }
        let moves = script["moves"].as_array().unwrap();
        let end = moves.iter().position(|m| m["kind"] == "end-turn").unwrap();
        single["moves"] = json!(&moves[..=end]);
        single["decisions"] = json!([]);
        for reply in script["replies"].as_array().unwrap() {
            let before = capture(&single);
            assert_eq!(before["view"]["side"], "runner");
            let at = &before["offer"]["step"]["at"];
            assert_eq!(at["clicks"], reply["clicks"]);
            let action = Step::deserialize(&reply["move"])
                .unwrap()
                .resolve(&before["view"])
                .unwrap();
            let key = &before["view"]["actions"][action]["key"];
            let selected = before["offer"]["options"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["key"] == *key)
                .unwrap();
            single["decisions"]
                .as_array_mut()
                .unwrap()
                .push(json!({"at":at,"move":selected["move"]}));
        }
        let target = if i == 0 {
            &mut p
        } else {
            &mut p["alternatives"][0]
        };
        target["decisions"] = single["decisions"].take();
        for k in ["replies", "preferWhen"] {
            target.as_object_mut().unwrap().remove(k);
        }
    }
    for i in 0..2 {
        assert_eq!(line(&p, i)["verified"], true);
    }
    assert!(advertised(&p));
    p["alternatives"][0]["moves"] = json!([]);
    verify(&p, Side::Corp, 0).unwrap();
    assert!(!advertised(&p));
    p["alternatives"][0]["moves"] = p["moves"].clone();
    p["alternatives"][0]["decisions"] = p["decisions"].clone();
    verify(&p, Side::Corp, 0).unwrap();
    assert!(!advertised(&p));
}

#[test]
fn simultaneous_legacy_replies_are_distinct_stops_before_a_fork() {
    let mut p = shipped("branch-office");
    p["moves"].as_array_mut().unwrap().truncate(6);
    let result = author_play(&json!({"mode":"record","stop":2}), p).unwrap();
    let earlier = result["steps"].as_array().unwrap();
    assert_eq!(earlier.len(), 2);
    for (stop, s) in earlier.iter().enumerate() {
        assert_eq!(s["after"], 6);
        assert_eq!(s["rule"], stop);
    }
    let next = &result["offer"]["step"];
    assert_eq!(next["after"], 6);
    assert_eq!(next["state"]["corp"], 1);
}
