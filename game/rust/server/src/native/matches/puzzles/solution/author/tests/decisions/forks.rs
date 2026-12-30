//! Server-side facts used by the recorder when comparing alternate lines.
use super::*;
use crate::native::{matches::puzzles::check_scripts, puzzles::validate_draft};

fn appears(p: &Value, n: usize, kind: &str) -> bool {
    let replay = tape(p, Side::Runner, n, &json!({"formatVersion":3})).unwrap();
    replay["steps"]
        .as_array()
        .unwrap()
        .iter()
        .any(|step| step["move"]["kind"] == kind)
}

#[test]
fn alternate_openings_report_the_same_ice_at_their_own_turn_and_credit_boundaries() {
    let (mut p, at) = opening();
    p["runner"]["credits"] = 4.into();
    p["moves"] = moves("credit run break approach steal");
    p["decisions"] = json!([{"at":at,"move":cmd("rez")}]);
    p["alternatives"] = json!([{"moves":moves("credit credit run approach steal"),"decisions":[{"at":at,"move":cmd("leave"),"when":{"side":"runner","resource":"credits","atLeast":6}}]}]);
    let a = line(&p, 0);
    let b = line(&p, 1);
    assert_eq!(a["verified"], true, "{}", a["error"]);
    assert_eq!(b["verified"], true, "{}", b["error"]);
    assert_eq!(a["steps"][0]["after"], 2);
    assert_eq!(b["steps"][0]["after"], 3);
    assert_eq!(
        a["steps"][0]["state"],
        json!({"turn":1,"active":"runner","runner":5,"corp":5,"card":"maskirovka"})
    );
    assert_eq!(b["steps"][0]["state"]["runner"], 6);
    assert_eq!(a["states"][2]["corp"], 2);
    assert_eq!(a["states"][2]["card"], "cleaver");
}

#[test]
fn the_same_repeated_reply_can_support_wins_with_and_without_a_second_run() {
    let (mut p, at) = opening();
    p["moves"] = moves("run approach steal");
    p["decisions"] = json!([{"at":at,"move":cmd("leave"),"repeat":true}]);
    p["alternatives"] = json!([{"moves":moves("run"),"decisions":p["decisions"]}]);
    verify(&p, Side::Runner, 0).unwrap();
    p["alternatives"][0]["moves"] = moves("run jack-out run approach steal");
    let saved = validate_draft(&p).unwrap();
    check_scripts(&saved, true).unwrap();
    assert_eq!(saved["moves"], moves("run approach steal"));
    assert!(appears(&saved, 1, "jack-out"));
    assert!(!appears(&saved, 0, "jack-out"));
}

#[test]
fn a_solver_only_branch_must_differ_even_when_both_paths_use_architect() {
    let mut p = starter();
    p["moves"] = moves("run break approach steal");
    p["decisions"] = json!([]);
    p["alternatives"] = json!([{"moves":p["moves"],"decisions":[]}]);
    verify(&p, Side::Runner, 0).unwrap();
    assert!(check_scripts(&p, true).is_err());
    p["alternatives"][0]["moves"] = moves("credit run break approach steal");
    let saved = validate_draft(&p).unwrap();
    check_scripts(&saved, true).unwrap();
    assert!(appears(&saved, 1, "credit"));
}

#[test]
fn a_later_reply_can_delegate_the_first_approach_or_restrict_it_by_credits() {
    let (mut p, at) = opening();
    p["moves"] = moves("run break approach steal");
    p["decisions"] = json!([]);
    p["alternatives"] = json!([{"moves":moves("credit run"),"decisions":[]}]);
    assert_eq!(line(&p, 0)["verified"], true);
    let paused = author_play(&json!({"mode":"record","line":1,"capture":true}), p.clone()).unwrap();
    assert_eq!(paused["offer"]["step"]["at"], at);
    for conditional in [true, false] {
        let mut fork = p.clone();
        let mut reply = json!({"at":at,"move":cmd("leave")});
        if conditional {
            reply["when"] = json!({"side":"runner","resource":"credits","atLeast":6});
        } else {
            fork["decisions"] = json!([{"at":at}]);
        }
        fork["alternatives"][0]["decisions"] = json!([reply]);
        fork["alternatives"][0]["moves"] = moves("credit run approach steal");
        let saved = validate_draft(&fork).unwrap();
        check_scripts(&saved, true).unwrap();
        assert!(appears(&saved, 0, "break"));
        assert!(!appears(&saved, 1, "break"));
    }
}

#[test]
fn adding_an_earlier_reply_does_not_claim_a_later_approach_or_change_saved_candidates() {
    let (mut p, at) = opening();
    let mut later = at.clone();
    later["occurrence"] = 2.into();
    p["decisions"] = json!([{"at":at},{"at":later,"move":cmd("leave")}]);
    p["alternatives"] = json!([{"moves":[],"decisions":[{"at":later,"move":cmd("rez")}]},{"moves":[],"decisions":[{"at":at,"move":cmd("rez")}]}]);
    let mut editor = Editor::open(&p, &p, Side::Runner).unwrap();
    let apply = |e: &mut Editor, side, kind| {
        let action = Step::deserialize(&cmd(kind))
            .unwrap()
            .selection(&e.game)
            .unwrap();
        e.apply(side, action).unwrap();
    };
    apply(&mut editor, Side::Runner, "run");
    let mut plan = Plan::load(&p).unwrap().unwrap();
    plan.tie_break = 1;
    assert!(plan.choose(&editor.game, 2).unwrap().is_none());
    let image = json!(plan);
    assert_eq!(image["visits"][0]["candidates"], json!([[1, 0], [0, 1]]));
    let mut restored = Plan::deserialize(&image).unwrap();
    apply(&mut editor, Side::Corp, "leave");
    apply(&mut editor, Side::Runner, "jack-out");
    apply(&mut editor, Side::Runner, "run");
    let next = editor.game.acting_view(Side::Corp).unwrap();
    let choice = restored
        .choose(&editor.game, 5)
        .unwrap()
        .unwrap()
        .into_move();
    assert_eq!(
        next["actions"][choice.index(&editor.game).unwrap()]["kind"],
        "rez"
    );
    assert_eq!(restored.selected(), 1);
}
