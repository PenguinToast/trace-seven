use super::*;
use crate::view::view;
use crate::{
    Side::{Corp, Runner},
    test_support::{install, restore, table},
};
use serde_json::json;

#[test]
fn first_tag_reveals_the_trigger_but_only_the_corp_chooses_the_reward() {
    let mut g = table();
    g.corp.identity.id = crate::id("nbn_reality_plus").unwrap();
    // The first tag this turn can cross 255 in a long game.
    g.runner.tags = 255;
    let uid = install(&mut g, "drago_ivanov");
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Response;
    g.piece_mut(uid).unwrap().advancement = 2;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    let mut g = restore(&g);
    let menu = g.actions();
    let corp = view(&g, Corp, &menu);
    let runner = view(&g, Runner, &menu);
    for seat in [&corp, &runner] {
        assert_eq!(seat["runner"]["tags"], 256);
        assert_eq!(seat["reaction"], json!({"source":"nbn_reality_plus"}));
        assert_eq!(seat["servers"][0]["root"][0]["counters"]["advancement"], 0);
    }
    assert_eq!(corp["focus"], corp["corp"]["identity"]);
    assert_eq!(
        corp["focus"]["turnLimits"],
        json!([{"label":"Tag bonus","used":true}])
    );
    assert!(corp.get("prompt").is_none());
    assert_eq!(
        corp["promptMessage"],
        json!({"key":"@card","args":{"0":"Reality Plus"}})
    );
    assert!(runner.get("focus").is_none() && runner.get("promptMessage").is_none());
    assert_eq!(runner["actions"], json!([]));
    g.apply(Action::Answer(true)).unwrap();
    g.trash(uid).unwrap();
    let out = view(&g, Corp, &g.actions());
    assert!(out.get("reaction").is_none());
    assert!(out["corp"]["discard"][0].get("counters").is_none());
}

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
    assert_eq!(
        own["actions"][0]["labelMessage"],
        json!({"key":"@join","args":{"separator":" · ",
            "0":{"key":"Rez {0}","args":{"0":{"key":"@card","args":{"0":"Palisade"}}}},
            "1":{"key":"{0}₡","args":{"0":3}}
        }})
    );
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
    for field in ["accessing", "focus", "promptMessage"] {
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
    assert!(hidden.get("pickHintMessage").is_none());
    assert_ne!(
        v["runner"]["hand"][0]["uid"],
        hidden["runner"]["hand"][0]["uid"]
    );
}

#[test]
fn turn_limits_distinguish_turn_history_from_individual_activations() {
    let mut g = table();
    // The first successful run has already happened when the hardware enters play.
    g.successful.push("hq".into());
    install(&mut g, "endurance");
    install(&mut g, "afterimage");
    install(&mut g, "verbal_plasticity");
    for seat in [Corp, Runner] {
        let v = view(&g, seat, &[]);
        assert_eq!(
            v["rig"][0]["turnLimits"],
            json!([{"label":"Power gain","used":true}])
        );
        assert_eq!(
            v["rig"][1]["turnLimits"],
            json!([{"label":"Sentry bypass","used":false}])
        );
        assert_eq!(
            v["rig"][2]["turnLimits"],
            json!([{"label":"Extra card","used":false}])
        );
    }
    g.active = Corp;
    g.serial += 1;
    g.successful.clear();
    let v = view(&g, Runner, &[]);
    assert_eq!(v["rig"][0]["turnLimits"][0]["used"], false);
    assert!(v["rig"][2].get("turnLimits").is_none());
}

#[test]
fn turn_limits_require_a_rezzed_upgrade_even_when_the_runner_knows_its_print() {
    let mut g = table();
    let uid = install(&mut g, "the_holo_man");
    let serial = g.serial;
    let upgrade = g.piece_mut(uid).unwrap();
    upgrade.runner_seen = true;
    upgrade.used = Some(serial);
    upgrade.rezzed = false;
    for seat in [Corp, Runner] {
        let v = view(&g, seat, &[]);
        assert!(v["servers"][0]["root"][0].get("turnLimits").is_none());
    }
    g.piece_mut(uid).unwrap().rezzed = true;
    for seat in [Corp, Runner] {
        let v = view(&g, seat, &[]);
        assert_eq!(
            v["servers"][0]["root"][0]["turnLimits"],
            json!([{"label":"Place advancement counters","used":true}])
        );
    }
    g.serial += 1;
    let v = view(&g, Corp, &[]);
    assert_eq!(v["servers"][0]["root"][0]["turnLimits"][0]["used"], false);
}

#[test]
fn score_reminders_follow_the_installation_and_keep_the_original_public_source() {
    for print in ["offworld_office", "nico_campaign"] {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.corp.clicks = 3;
        let factory = install(&mut g, "pad_factory");
        let target = install(&mut g, print);
        g.piece_mut(target).unwrap().rezzed = false;
        let public_source = g.uid(factory);
        let public_target = g.uid(target);
        g.apply(Action::Ability {
            uid: factory,
            index: 0,
        })
        .unwrap();
        g.apply(Action::Select(target)).unwrap();
        let mut g = restore(&g);
        assert!(g.cannot_score(target));
        assert!(!g.scoring_blocked());
        let mut returned = g.detach(factory).unwrap();
        g.rotate(&mut returned);
        g.corp.hand.push(returned);
        assert_ne!(public_source, g.uid(factory));
        for seat in [Corp, Runner] {
            let board = view(&g, seat, &[]);
            let choice = &board["choices"][0];
            assert_eq!(choice["id"], "pad_factory");
            assert_eq!(choice["source"], public_source);
            assert_eq!(choice["card"], public_target);
            assert_eq!(
                choice["effectMessage"]["key"],
                "The Corp can’t score this card this turn."
            );
        }
        // A second installation of that physical copy has no restriction.
        let returned = g.detach(target).unwrap();
        g.server_mut("hq").unwrap().root.push(returned);
        assert!(!g.cannot_score(target));
        assert!(view(&g, Runner, &[])["choices"].is_null());
    }
}

#[test]
fn setup_installations_have_printed_defaults_but_secret_faces_remain_private() {
    let mut g = table();
    install(&mut g, "chameleon");
    install(&mut g, "reboot_project_genesis");
    let runner = view(&g, Runner, &[]);
    let public = runner["choices"].as_array().unwrap();
    assert_eq!(public.len(), 1);
    assert_eq!(public[0]["id"], "chameleon");
    assert_eq!(public[0]["valueMessage"]["key"], "barrier");
    let corp = view(&g, Corp, &[]);
    let face = corp["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|choice| choice["id"] == "reboot_project_genesis")
        .unwrap();
    assert_eq!(
        face["valueMessage"]["args"]["0"],
        id("reboot_acheron").unwrap().card().title
    );
}
