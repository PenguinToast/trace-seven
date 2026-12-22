use super::*;
use crate::{
    Side::{Corp, Runner},
    test_support::{install, restore, table},
};

#[test]
fn opponent_never_sees_a_private_menu_or_an_unrezzed_ice_print() {
    let mut g = table();
    let ice = install(&mut g, "palisade");
    let p = g.piece_mut(ice).unwrap();
    p.rezzed = false;
    p.advancement = 1;
    let host = install(&mut g, "botulus");
    g.piece_mut(host).unwrap().host = Some(ice);
    g.side = Corp;
    let menu = [Action::Rez { uid: ice, cost: 3 }];
    let own = view(&g, Corp, &menu);
    let other = view(&g, Runner, &menu);
    let f = &other["servers"][0]["ice"][0];
    assert_eq!(other["actions"], json!([]));
    assert_eq!(other["corp"]["hand"][0], json!({"uid":"hidden-0"}));
    assert!(other["rig"].as_array().unwrap().is_empty());
    assert_eq!(f["hosted"][0]["id"], "botulus");
    assert_eq!(f["counters"]["advancement"], 1);
    assert!(f.get("id").is_none() && f.get("strength").is_none() && f.get("subs").is_none());
    let p = &own["servers"][0]["ice"][0];
    assert_eq!(f["uid"], p["uid"]);
    assert_eq!(p["uid"], own["actions"][0]["card"]);
    assert_eq!(p["facedown"], true);
    assert_eq!(p["subs"][0]["subEffect"], json!({"end":"run"}));
    assert_eq!(own["actions"][0]["label"], "Rez Palisade · 3₡");
    assert_eq!(view(&restore(&g), Corp, &menu), own);
}

#[test]
fn a_private_rd_access_discloses_no_target_to_the_corp() {
    let mut g = table();
    run::start(&mut g, "rd", None, trace7_cards::Run::ANY).unwrap();
    let r = g.run.as_mut().unwrap();
    r.phase = run::Window::Access;
    r.index = 1;
    r.total = 1;
    r.access = Some(g.corp.deck[0].uid);
    g.side = Runner;
    let menu = [Action::Encounter(run::Choice::Leave)];
    let hidden = view(&g, Corp, &menu);
    let visible = view(&g, Runner, &menu);
    for field in ["accessing", "focus", "prompt", "promptMessage"] {
        assert!(hidden.get(field).is_none());
    }
    assert_eq!(visible["accessing"]["id"], g.corp.deck[0].id.name());
    assert_eq!(visible["focus"]["id"], visible["accessing"]["id"]);
    assert_eq!(visible["actions"][0]["access"], "leave");
    assert_eq!(hidden["actions"], json!([]));
}

#[test]
fn search_offers_are_private_and_hidden_grip_handles_are_not_physical_ids() {
    let mut g = table();
    let uid = g.runner.hand[0].uid;
    let card = g.runner.deck.first_mut().unwrap();
    card.id = crate::id("unity").unwrap();
    let pick = card.uid;
    g.runner_pending = Some(runner::Pending::Search { source: uid });
    g.phase = Phase::Runner;
    let menu = [Action::Runner(runner::Choice::Reveal(pick))];
    let v = view(&g, Runner, &menu);
    assert_eq!(v["actions"][0]["id"], "unity");
    assert_eq!(v["actions"][0]["pickVerbMessage"], json!({"key":"Reveal"}));
    assert!(v["runner"].get("deckOrder").is_none());
    let hidden = view(&g, Corp, &menu);
    assert!(!hidden.to_string().contains("unity"));
    assert!(hidden.get("focus").is_none());
    assert!(hidden.get("pickHint").is_none());
    assert_ne!(
        v["runner"]["hand"][0]["uid"],
        hidden["runner"]["hand"][0]["uid"]
    );
}
