use super::{positions::*, *};
use serde_json::json;

#[test]
fn facedown_archives_discard_survives_reordering_and_resume_until_the_breach() {
    let mut p = blank(Runner);
    p["corp"]["discard"] = json!([{"id":"hedge_fund","faceup":false},"hedge_fund","palisade"]);
    let mut g = Attempt::position(&p);
    for restored in [false, true] {
        if restored {
            g.resume();
        }
        let archives = &g.game.view(Corp).unwrap()["corp"]["discard"];
        assert_eq!(archives[0]["id"], archives[1]["id"]);
        assert_eq!(archives[0]["facedown"], true);
        let seen = &g.view()["corp"]["discard"];
        assert!(seen[0]["id"].is_null());
        assert_eq!(seen[1]["id"], "hedge_fund");
        assert_eq!(seen[2]["id"], "palisade");
    }
    g.play([Run("archives")]);
    assert!(g.view()["corp"]["discard"][0]["id"].is_null());
    g.play([Pass]);
    assert_eq!(g.archives_revealed().len(), 1);
    assert_eq!(g.view()["corp"]["discard"][0]["id"], "hedge_fund");
}

#[test]
fn named_actions_resolve_against_the_edited_host_path_and_reject_a_deleted_copy() {
    let mut p = blank(Runner);
    p["rig"] = json!([{"id":"muse","hosted":["stargate"]},"stargate"]);
    p["abilitiesUsed"] = json!([{"copy":"rig.1.hosted.1","count":1}]);
    p["flags"] = json!({"acted":1,"actions":2,"distinct":2,"action:credit":1});
    let mut g = Attempt::position(&p);
    g.resume();
    let view = g.view();
    for copy in g.rig.iter().filter(|p| p.id.name() == "stargate") {
        let slot = solution::slot_of(&view, &json!(g.handle(copy))).unwrap();
        assert_eq!(copy.host.is_some(), slot == p["abilitiesUsed"][0]["copy"]);
    }
    p["rig"] = json!(["stargate"]);
    assert!(validate_draft(&p).is_err());
    p.as_object_mut().unwrap().remove("abilitiesUsed");
    p["flags"] = json!({"acted":1,"actions":1,"distinct":1,"action:credit":1});
    assert!(validate_draft(&p).is_ok());
}

#[test]
fn moved_program_keeps_both_held_copies_on_the_later_sibling() {
    let mut p = blank(Runner);
    let program =
        json!({"id":"matryoshka","hosted":["matryoshka",{"id":"matryoshka","faceup":false}]});
    p["rig"] = json!(["muse",{"id":"muse","hosted":[program]}]);
    let v = &author(&p, "edit")["view"];
    assert!(v["rig"][0]["hosted"].is_null());
    let children = &v["rig"][1]["hosted"][0]["hosted"];
    assert_eq!(children.as_array().unwrap().len(), 2);
    assert_eq!(children[1]["facedown"], true);
    let path = "rig.2.hosted.1.hosted.2";
    assert_eq!(
        solution::slot_of(v, &children[1]["uid"]).as_deref(),
        Some(path)
    );
    assert_eq!(solution::location(v, path), Some(&children[1]));
    p["runner"]["hand"] = json!([program]);
    assert!(validate_draft(&p).is_err());
}
