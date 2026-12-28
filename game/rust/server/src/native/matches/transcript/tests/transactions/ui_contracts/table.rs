use super::*;

#[test]
fn only_the_activated_conduit_appears_during_all_three_accesses() {
    let mut data = setup(Runner);
    data["rig"] = json!([{"id":"conduit","counters":{"virus":4}},"conduit",{"id":"hivemind","counters":{"virus":2}}]);
    let mut t = Table::position(data);
    let g = t.game.trusted_game();
    let source = g.rig[1].uid;
    let id = g.uid(source);
    t.choose(|a| matches!(a,Action::Ability{uid,..} if *uid==source));
    let mut accessed = 0;
    for _ in 0..48 {
        let g = t.game.trusted_game();
        if g.run.is_none() {
            break;
        }
        let menu = t.game.menu(g.side);
        let leave = Action::Encounter(RunChoice::Leave);
        if menu.contains(&leave) {
            accessed += 1;
            for board in t.last() {
                assert_eq!(board["runSource"]["uid"], id);
                let source = cards(&board["rig"])
                    .iter()
                    .find(|p| p["uid"] == id)
                    .unwrap();
                assert!(source["counters"]["virus"].as_u64().unwrap_or_default() == 0);
                assert_eq!(board["runSource"]["virusAccess"], 2);
            }
            t.apply(leave);
        } else {
            let answer = if let Some(choice) = menu
                .iter()
                .find(|a| matches!(a, Action::Encounter(RunChoice::Order(_))))
            {
                choice.clone()
            } else if menu.contains(&Action::Answer(false)) {
                Action::Answer(false)
            } else {
                Action::Continue
            };
            t.apply(answer);
        }
    }
    assert_eq!(accessed, 3);
    assert!(t.last()[1].get("runSource").is_none());
}

#[test]
fn a_last_click_advance_or_discount_produces_a_corp_only_score_offer() {
    for grid in [false, true] {
        let mut data = setup(Corp);
        let mut root = json!([{"id":OFFICE,"counters":{"advancement":3}}]);
        if grid {
            root.as_array_mut()
                .unwrap()
                .push(json!({"id":"sansan_city_grid","rezzed":false}));
        }
        data["servers"] = json!([{"id":"remote1","root":[{"id":OFFICE,"counters":{"advancement":4}}]},{"id":"remote2","root":root}]);
        let mut t = Table::position(data);
        t.smart();
        if !grid {
            t.step(Action::Credit);
            t.step(Action::Credit);
        }
        let uid = t
            .game
            .trusted_game()
            .uid(t.game.trusted_game().server("remote2").unwrap().root[0].uid);
        let fresh = |a: &Value| a["kind"] == "score" && a["card"] == uid;
        assert!(!menu(&t).iter().any(fresh));
        choose(&mut t, |a| {
            if grid {
                a["kind"] == "rez"
            } else {
                a["kind"] == "advance" && a["card"] == uid
            }
        });
        if !grid {
            assert_eq!(t.last()[0]["corp"]["clicks"], 0);
        }
        assert!(menu(&t).iter().any(fresh));
        assert!(board::menu(&signed(&t), &t.game, Runner).is_empty());
    }
}

#[test]
fn a_reissued_decision_keeps_only_the_new_key_and_hidden_ice_has_no_disclosed_title() {
    let mut data = setup(Corp);
    data["servers"] =
        json!([{"id":"rd","ice":[{"id":"palisade","rezzed":false}]},{"id":"hq","ice":["karuna"]}]);
    let mut t = Table::position(data);
    until(&mut t, |t| t.game.menu(Corp).contains(&Action::Credit));
    let mut m = signed(&t);
    let prior = board::menu(&m, &t.game, Corp);
    let runner = board::view(&t.game, Runner);
    let rd = cards(&runner["servers"])
        .iter()
        .find(|s| s["id"] == "rd")
        .unwrap();
    assert!(rd["ice"][0]["id"].is_null());
    m.branch += 1;
    let replacement = board::menu(&m, &t.game, Corp);
    let row = |a: &Value| a["kind"] == "credit";
    let old = prior.iter().find(|a| row(a)).unwrap();
    let new = replacement.iter().find(|a| row(a)).unwrap();
    assert_ne!(old["key"], new["key"]);
    assert!(new.get("label").is_none());
    assert!(new["labelMessage"].is_object());
    let signed = board::SignedMenu::new(&m, &t.game, Corp);
    assert!(signed.authorize(old["key"].as_str().unwrap()).is_err());
    let i = signed.authorize(new["key"].as_str().unwrap()).unwrap();
    t.apply(t.game.menu(Corp)[i].clone());
    assert_eq!(t.game.trusted_game().corp.credits, 16);
}

#[test]
fn repeat_payouts_rotate_keys_and_exhaust_only_the_selected_mine() {
    let mut data = setup(Corp);
    let mine = "regolith_mining_license";
    data["servers"] = json!([
        {"id":"remote1","root":[{"id":mine,"rezzed":true,"counters":{"credit":6}}]},
        {"id":"remote2","root":[{"id":mine,"rezzed":true,"counters":{"credit":12}}]},
        {"id":"remote3","root":[{"id":mine,"rezzed":false}]}
    ]);
    let mut t = Table::position(data);
    t.smart();
    let g = t.game.trusted_game();
    let first = g.uid(g.server("remote1").unwrap().root[0].uid);
    let other = g.uid(g.server("remote2").unwrap().root[0].uid);
    let payout = |a: &Value| a["card"] == first;
    until(&mut t, |t| menu(t).iter().any(payout));
    let previous = menu(&t).into_iter().find(payout).unwrap()["key"].clone();
    choose(&mut t, payout);
    until(&mut t, |t| menu(t).iter().any(payout));
    let follow = menu(&t).into_iter().find(payout).unwrap();
    assert_ne!(follow["key"], previous);
    let servers = cards(&t.last()[0]["servers"]);
    let selected = servers
        .iter()
        .flat_map(|s| cards(&s["root"]))
        .find(|p| p["uid"] == first)
        .unwrap();
    assert_eq!(selected["counters"]["credit"], 3);
    choose(&mut t, payout);
    until(&mut t, |t| menu(t).iter().any(|a| a["card"] == other));
    assert!(menu(&t).iter().all(|a| a["card"] != first));
    assert!(menu(&t).iter().any(|a| a["card"] == other));
    assert_eq!(
        t.game.trusted_game().corp.discard.last().unwrap().id.name(),
        mine
    );
}

#[test]
fn when_a_repeated_advance_unlocks_score_overadvancement_remains_legal() {
    let mut data = setup(Corp);
    data["servers"] = json!([{"id":"remote1","root":[{"id":OFFICE,"counters":{"advancement":2}}]}]);
    let mut t = Table::position(data);
    t.smart();
    let g = t.game.trusted_game();
    let uid = g.uid(g.server("remote1").unwrap().root[0].uid);
    for _ in 0..2 {
        choose(&mut t, |a| a["card"] == uid && a["kind"] == "advance");
    }
    let options = menu(&t);
    let mut kinds = options
        .iter()
        .filter(|a| a["card"] == uid)
        .map(|a| a["kind"].as_str().unwrap())
        .collect::<Vec<_>>();
    kinds.sort_unstable();
    assert_eq!(kinds, ["advance", "score"]);
}

#[test]
fn both_seats_see_the_current_copy_with_the_matching_steal_price() {
    for (id, tax) in [
        ("predictive_algorithm", 2),
        ("reboot_predictive_algorithm", 3),
    ] {
        let mut data = setup(Corp);
        data["corp"]["hand"] = json!([id, OFFICE]);
        let mut t = Table::position(data);
        let g = t.game.trusted_game();
        let uid = g.uid(g.corp.hand[0].uid);
        t.choose(|a| matches!(a, Action::Play { .. }));
        let g = t.game.trusted_game();
        assert_eq!(g.steal_fee(&g.corp.hand[0]), tax);
        for view in t.last() {
            let current = cards(&view["corp"]["other"])
                .iter()
                .find(|p| p["otherZone"] == "resolving")
                .unwrap();
            assert_eq!(current["uid"], uid);
            assert_eq!(current["id"], id);
        }
    }
}

#[test]
fn private_search_log_belongs_only_to_the_seat_that_looked() {
    let mut data = setup(Corp);
    data["corp"]["deck"] = json!(["palisade"]);
    let mut t = Table::position(data);
    ledger::private_prefix(&mut t, Corp);
    let [corp, runner] = t.last();
    assert_ne!(runner["logMessages"], corp["logMessages"]);
    assert!(runner["logMessages"].as_array().is_none_or(Vec::is_empty));
    assert!(!runner["logMessages"].to_string().contains("palisade"));
    assert_eq!(corp["events"][0]["kind"], "look");
    assert_eq!(corp["events"][0]["ids"], json!(["palisade"]));
}
