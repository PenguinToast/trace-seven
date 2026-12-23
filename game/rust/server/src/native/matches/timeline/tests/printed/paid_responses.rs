//! tests/engine/paidResponses.test.ts. Both seats use the authenticated
//! response command. Passing and choosing a paid offer must claim the same
//! window, including after a carried pass and cold restoration.

use super::*;
use crate::native::matches::perspective;

fn after_discard(root: Option<&str>) -> Table {
    let mut pos = json!({"clicks":0,"runner":{"hand":vec!["diesel";5],"deck":vec!["sure_gamble";4]},"rig":["stoneship_chart_room"]});
    if let Some(print) = root {
        pos["servers"] = json!([{"id":"remote1","root":[{"id":print,"rezzed":false}]}]);
    }
    let mut t = Table::normal(Runner, pos);
    t.act("end-turn");
    t.pass_to(|t| t.side() == Corp && t.menu().iter().any(|a| a["kind"] == "credit"));
    t
}
fn board_for(t: &Table, mode: &str) -> Value {
    let both = [Corp, Runner].map(|side| board::view(&t.game, side));
    perspective::project(&both, mode).unwrap()
}
fn signature(t: &Table) -> Value {
    json!([
        player(t, Corp),
        player(t, Runner),
        board_for(t, "public"),
        board_for(t, "omni")
    ])
}
fn first(t: &Table) -> Value {
    let v = player(t, Runner);
    assert_eq!(
        v["responses"][0]["card"],
        t.rig_slot(0),
        "responses {} combined {} window {} phase {} can {} request {}",
        v["responses"],
        t.game.trusted_game().combined(),
        v["window"],
        v["phase"],
        t.meta.can_respond(),
        t.timing.can_request(Runner)
    );
    v["responses"][0]["key"].clone()
}

#[test]
fn a_carried_pass_does_not_prevent_a_single_response_between_clicks() {
    let mut t = after_discard(None);
    let old = first(&t);
    t.act("credit");
    let before = signature(&t);
    let previous = t.game.trusted_game().disclosure();
    let size = t.game.trusted_game().runner.hand.len();
    assert_eq!(before[0]["decision"], "corp");
    assert_ne!(before[1]["holding"], true);
    for i in [0usize, 2, 3] {
        assert!(before[i]["responses"].is_null());
    }
    assert!(t.reply(Runner, &old).is_err());
    assert_eq!(signature(&t), before);
    let key = first(&t);
    let restored = t.cold();
    t.reply(Runner, &key).unwrap();
    let after = signature(&t);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.hand.len(), size + 2);
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.corp.clicks, 2);
    assert_eq!(g.side, Corp);
    assert_eq!(after[0]["phase"], "action");
    assert!(after[1]["responses"].is_null());
    assert!(!g.reversible_since(previous));
    let mut cold = after_discard(None);
    cold.act("credit");
    cold.game = restored;
    cold.reply(Runner, &key).unwrap();
    assert_eq!(signature(&cold), after);
}

#[test]
fn claiming_priority_invalidates_the_unused_rez_and_passing_closes_the_window() {
    let mut t = after_discard(Some("nico_campaign"));
    let unused = t.offer(|a| a["kind"] == "rez");
    t.reply(Runner, &json!("respond")).unwrap();
    assert_eq!(t.side(), Runner);
    assert_eq!(t.view(Runner)["phase"], "response");
    let ship = t.rig_slot(0);
    t.offer(|a| a["card"] == ship);
    t.stale(&unused);
    t.act("continue");
    assert_eq!(t.rig_slot(0), ship);
    assert_eq!(t.game.trusted_game().corp.clicks, 3);
    assert_eq!(t.view(Corp)["phase"], "action");
    assert!(!t.menu().iter().any(|a| a["kind"] == "rez"));
    assert!(t.reply(Runner, &json!("respond")).is_err());
}

#[test]
fn the_response_result_cannot_probe_a_facedown_root() {
    let mut asset = after_discard(Some("nico_campaign"));
    let mut agenda = after_discard(Some("offworld_office"));
    let same = |a: &Table, b: &Table| {
        assert_eq!(player(a, Runner), player(b, Runner));
        assert_eq!(board_for(a, "public"), board_for(b, "public"));
    };
    same(&asset, &agenda);
    for t in [&mut asset, &mut agenda] {
        let key = first(t);
        t.reply(Runner, &key).unwrap();
        assert_eq!(t.side(), Corp);
        assert_eq!(t.view(Corp)["phase"], "action");
        assert!(player(t, Runner)["responses"].is_null());
        assert_eq!(t.game.trusted_game().runner.hand.len(), 7);
    }
    same(&asset, &agenda);
    asset.act("rez");
    agenda.act("credit");
    assert_eq!(asset.game.trusted_game().corp.clicks, 3);
    assert_eq!(agenda.game.trusted_game().corp.clicks, 2);
}

#[test]
fn an_active_play_or_explicit_stop_protects_first_priority() {
    for action in ["rez", "hold", "stop/response/always", "windows"] {
        let mut t = after_discard(Some("nico_campaign"));
        let key = first(&t);
        let ship = t.rig_slot(0);
        if action == "rez" {
            t.act("rez");
        } else {
            t.timing.update(Corp, action).unwrap();
            t.timing.reconfigure(&mut t.game, Corp, action).unwrap();
            assert_eq!(t.side(), Corp);
            assert_eq!(t.view(Corp)["phase"], "response", "{action}");
            assert!(player(&t, Runner)["responses"].is_null());
            assert!(t.reply(Runner, &json!("respond")).is_err());
        }
        assert!(t.reply(Runner, &key).is_err());
        assert_eq!(t.rig_slot(0), ship);
        assert_eq!(t.game.trusted_game().corp.clicks, 3);
    }
}

#[test]
fn the_private_response_preserves_modes_then_stops_for_the_owners_search() {
    // A stop set before priority opens cannot undo a pass already made.
    let mut timing = Timing::smart();
    timing.update(Runner, "stop/response/pass").unwrap();
    let mut t = Table::with_timing(
        Corp,
        json!({"rig":["no_free_lunch","self_modifying_code"],"runner":{"tags":1,"deck":["corroder","cleaver"]}}),
        timing,
    );
    t.meta.settings.insert("room".into(), "test".into());
    let lunch = t.rig_slot(0);
    let smc = t.rig_slot(1);
    let before = t.game.trusted_game().runner.credits;
    let v = player(&t, Runner);
    let modes = rows(&v["responses"])
        .iter()
        .filter(|a| a["card"] == lunch)
        .collect::<Vec<_>>();
    assert_eq!(
        modes.len(),
        2,
        "{} combined {} window {} phase {}",
        v["responses"],
        t.game.trusted_game().combined(),
        v["window"],
        v["phase"]
    );
    assert_ne!(modes[0]["key"], modes[1]["key"]);
    let removal = modes
        .iter()
        .find(|a| a["abilityMode"] == "remove-tag")
        .unwrap();
    t.reply(Runner, &removal["key"]).unwrap();
    assert_eq!(t.game.trusted_game().runner.tags, 0);
    assert_eq!(t.game.trusted_game().runner.credits, before);
    t.act("credit");
    let v = player(&t, Runner);
    let search = rows(&v["responses"])
        .iter()
        .find(|a| a["card"] == smc)
        .unwrap();
    t.reply(Runner, &search["key"]).unwrap();
    t.resume();
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, before - 2);
    assert!(
        g.runner
            .discard
            .iter()
            .any(|p| p.id == trace7_rules::id("self_modifying_code").unwrap())
    );
    assert_eq!(t.side(), Runner);
    let v = player(&t, Runner);
    assert_eq!(v["phase"], "choice");
    assert_eq!(v["stops"]["response"], "pass");
    assert!(player(&t, Corp)["responses"].is_null());
    assert!(t.reply(Corp, &json!("respond")).is_err());
}

#[test]
fn an_off_turn_recycle_cannot_score_rez_ordinary_ice_or_spend_a_click() {
    let mut t = Table::normal(
        Runner,
        json!({"corp":{"discard":["hedge_fund"]},"servers":[
            {"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]},
            {"id":"remote2","root":[{"id":"offworld_office","counters":{"advancement":4}}]},
            {"id":"rd","ice":[{"id":"palisade","rezzed":false}]}
        ]}),
    );
    let v = player(&t, Corp);
    let offers = rows(&v["responses"]);
    assert_eq!(offers.len(), 1, "{offers:?}");
    assert_eq!(offers[0]["card"], t.root_slot("remote1"));
    let g = t.game.trusted_game();
    let hedge = g.corp.discard[0].uid;
    let slot = g.handle(&g.corp.discard[0]);
    t.reply(Corp, &offers[0]["key"]).unwrap();
    assert_eq!(t.side(), Corp);
    assert_eq!(t.game.trusted_game().runner.clicks, 4);
    t.take(|a| a["card"] == slot);
    assert!(
        t.game
            .trusted_game()
            .corp
            .deck
            .iter()
            .any(|p| p.uid == hedge)
    );
}
