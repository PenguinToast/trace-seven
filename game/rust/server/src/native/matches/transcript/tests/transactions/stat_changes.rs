//! Stat receipts must keep their physical sources even when observers saw
//! different histories, a source has left play, or a move resumes after a save.
use super::*;
use trace7_rules::runner::Choice;

const VIEWERS: [&str; 4] = ["corp", "runner", "public", "omni"];

fn runner(hand: Value, rig: Value, credits: i16) -> Table {
    Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":credits,"hand":hand,"deck":["unity"]},
        "servers":[{"id":"hq","ice":["palisade"]}],"rig":rig
    }))
}

fn changes<'a>(view: &'a Value, stat: &str) -> Vec<&'a Value> {
    view["statChanges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["stat"] == stat)
        .collect()
}

fn event<'a>(view: &'a Value, kind: &str) -> &'a Value {
    view["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == kind)
        .unwrap_or_else(|| panic!("missing {kind} in {}", view["events"]))
}

#[test]
fn marrow_separates_the_install_from_damage_after_a_private_look() {
    let mut t = runner(json!(["marrow", "sure_gamble", "mayfly"]), json!([]), 10);
    ledger::private_prefix(&mut t, Runner);
    t.choose(|a| matches!(a, Action::Install { .. }));
    let frame = t.frames.last().unwrap();
    assert_ne!(frame.seats[0]["logCount"], frame.seats[1]["logCount"]);
    for viewer in VIEWERS {
        let v = frame.view(viewer);
        let install = event(&v, "install");
        let hit = event(&v, "damage");
        assert_eq!(hit["action"]["id"], "marrow");
        assert!(install["eventId"].is_string() && hit["eventId"].is_string());
        assert_ne!(install["eventId"], hit["eventId"]);
        let installed = json!({"kind":"event","event":install["eventId"]});
        assert_eq!(
            json!(changes(&v, "handSize")),
            json!([
                {"stat":"handSize","side":"runner","from":5,"to":8,"cause":installed},
                {"stat":"handSize","side":"runner","from":8,"to":7,"cause":{"kind":"event","event":hit["eventId"]},"action":hit["action"]}
            ]),
            "{viewer}"
        );
        assert_eq!(
            json!(changes(&v, "maxMemory")),
            json!([
                {"stat":"maxMemory","side":"runner","from":4,"to":5,"cause":installed}
            ]),
            "{viewer}"
        );
    }
}

#[test]
fn completing_the_pair_credits_hackerspace_for_hand_size() {
    let mut t = runner(
        json!(["avgustina_ivanovskaya"]),
        json!([{"id":"hackerspace","hosted":["mystic_maemi"]}]),
        0,
    );
    let g = t.game.trusted_game();
    let host = g.handle(&g.rig[0]);
    let uid = g.rig[0].uid;
    t.choose(|a| matches!(a, Action::Install { .. }));
    if t.game
        .menu(Runner)
        .contains(&Action::Runner(Choice::Host(uid)))
    {
        t.apply(Action::Runner(Choice::Host(uid)));
    }
    assert_eq!(
        json!(changes(&t.last()[Runner as usize], "handSize")),
        json!([
            {"stat":"handSize","side":"runner","from":5,"to":7,
             "cause":{"kind":"card","id":"hackerspace","uid":host}}
        ])
    );
}

#[test]
fn authored_hosts_reject_programs_and_repeated_companions_in_a_resource_slot() {
    for hosted in [json!(["leech"]), json!(["mystic_maemi", "mystic_maemi"])] {
        let setup = json!({
            "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "rig":[{"id":"hackerspace","hosted":hosted}]
        });
        assert!(ManualMatch::from_puzzle(&setup).is_err());
    }
}

#[test]
fn scoring_and_forfeiting_use_transfer_values_separate_from_bonus_and_goal() {
    let identity = "issuaq_adaptics_sustaining_diversity";
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":1,
        "corp":{"identity":identity,"credits":10,"hand":["hedge_fund"],"scored":["megaprix_qualifier"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":"megaprix_qualifier","counters":{"advancement":4},"installed":0}]},
            {"id":"remote2","root":["plutus"]}]
    }));
    let g = t.game.trusted_game();
    let agenda = g.server("remote1").unwrap().root[0].uid;
    let plutus = g.server("remote2").unwrap().root[0].uid;
    let id = g.handle(&g.corp.identity);
    t.step(Action::Score(agenda));
    let before = &t.last()[Corp as usize];
    assert_eq!(event(before, "score")["points"], 1);
    assert!(changes(before, "points").is_empty());
    let g = t.game.trusted_game();
    let copy = g.handle(&g.corp.scored[1]);
    assert_eq!(g.corp.scored[1].uid, agenda);
    t.step(Action::Select(agenda));
    let after = &t.last()[Runner as usize];
    assert_eq!(
        json!(changes(after, "points")),
        json!([
            {"stat":"points","side":"corp","from":2,"to":3,
             "cause":{"kind":"card","id":"megaprix_qualifier","uid":copy}}
        ])
    );
    assert_eq!(
        json!(changes(after, "goal")),
        json!([
            {"stat":"goal","side":"corp","from":7,"to":6,"cause":{"kind":"card","id":identity,"uid":id}}
        ])
    );
    t.choose(|a| matches!(a,Action::Rez{uid,..} if *uid==plutus));
    t.step(Action::Select(agenda));
    let after = &t.last()[Runner as usize];
    let forfeit = event(after, "forfeit");
    assert_eq!(forfeit["uid"], copy);
    assert_eq!(forfeit["points"], -2);
    assert!(changes(after, "points").is_empty());
    assert_eq!(after["corp"]["points"], 1);
}

fn hq_ice(t: &Table) -> String {
    let g = t.game.trusted_game();
    g.handle(&g.server("hq").unwrap().ice[0])
}

fn ice_types(view: Value) -> Value {
    view["servers"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["ice"].as_array().unwrap())
        .next()
        .unwrap()["iceTypes"]
        .clone()
}

#[test]
fn kit_keeps_the_pre_rez_subtypes_private() {
    let kit = "rielle_kit_peddler_transhuman";
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":15},
        "runner":{"identity":kit,"credits":5},
        "servers":[{"id":"hq","ice":[{"id":"winchester","rezzed":false}]}]
    }));
    t.smart();
    let g = t.game.trusted_game();
    let source = g.handle(&g.runner.identity);
    let ice = hq_ice(&t);
    t.step(Action::Run("hq".into()));
    t.choose(|a| matches!(a, Action::Rez { .. }));
    let before = VIEWERS.map(|s| ice_types(t.frames[t.frames.len() - 2].view(s)));
    for (viewer, prior) in VIEWERS.into_iter().zip(before) {
        let v = t.frames.last().unwrap().view(viewer);
        let knew = matches!(viewer, "corp" | "omni");
        assert_eq!(
            prior,
            if knew { json!(["sentry"]) } else { Value::Null },
            "{viewer}"
        );
        assert_eq!(
            ice_types(v.clone()),
            json!(["code gate", "sentry"]),
            "{viewer}"
        );
        let rows = changes(&v, "iceTypes");
        assert_eq!(rows.len(), usize::from(knew), "{viewer}");
        if knew {
            assert_eq!(
                rows[0],
                &json!({"stat":"iceTypes","side":"corp","uid":ice,
                "from":["sentry"],"to":["code gate","sentry"],"cause":{"kind":"card","id":kit,"uid":source}})
            );
        }
    }
}

fn pass_to_expiry(t: &mut Table) {
    for _ in 0..12 {
        t.apply(Action::Continue);
        if !changes(&t.last()[Runner as usize], "strength").is_empty() {
            return;
        }
    }
    panic!("strength bonus did not expire")
}

#[test]
fn each_leech_owns_its_own_reduction_but_the_encounter_owns_expiry() {
    let mut t = runner(
        json!([]),
        json!([{"id":"leech","counters":{"virus":2}},{"id":"leech","counters":{"virus":2}}]),
        5,
    );
    let ice = hq_ice(&t);
    t.step(Action::Run("hq".into()));
    for i in 0..2 {
        let g = t.game.trusted_game();
        let copy = g.handle(&g.rig[i]);
        let source = g.rig[i].uid;
        t.choose(|a| matches!(a,Action::Ability{uid,..} if *uid==source));
        let v = &t.last()[Runner as usize];
        let action = &v["logMessages"].as_array().unwrap().last().unwrap()["action"];
        assert_eq!(action["uid"], copy);
        assert_eq!(
            v["statChanges"],
            json!([{"stat":"strength","side":"corp","uid":ice,
            "from":2-i,"to":1-i,"action":action,"cause":{"kind":"card","id":"leech","uid":copy}}])
        );
    }
    pass_to_expiry(&mut t);
    assert_eq!(
        t.last()[Runner as usize]["statChanges"],
        json!([{"stat":"strength","side":"corp","uid":ice,
        "from":0,"to":2,"cause":{"kind":"rule","rule":"encounter"}}])
    );
}

#[test]
fn the_removed_charm_owns_its_reduction_and_expiry_across_restore() {
    let mut t = runner(
        json!([]),
        json!(["devil_charm",{"id":"leech","counters":{"virus":1}}]),
        5,
    );
    let ice = hq_ice(&t);
    let g = t.game.trusted_game();
    let charm = g.handle(&g.rig[0]);
    t.step(Action::Run("hq".into()));
    t.step(Action::Answer(true));
    let v = &t.last()[Runner as usize];
    let remove = event(v, "remove");
    assert_eq!(remove["uid"], charm);
    let action = remove["action"].clone();
    assert_eq!(action["uid"], charm);
    let expected = |from: i16, to: i16| {
        json!([{"stat":"strength","side":"corp","uid":ice,
        "from":from,"to":to,"action":action,"cause":{"kind":"card","id":"devil_charm","uid":charm}}])
    };
    assert_eq!(v["statChanges"], expected(2, -4));
    pass_to_expiry(&mut t);
    assert_eq!(t.last()[Runner as usize]["statChanges"], expected(-4, 2));
}

#[test]
fn pelangi_names_the_subtype_decision_during_direct_access() {
    let mut t = runner(
        json!(["direct_access"]),
        json!([{"id":"pelangi","counters":{"virus":2}}]),
        10,
    );
    let ice = hq_ice(&t);
    let g = t.game.trusted_game();
    let p = g.rig[0].uid;
    let copy = g.handle(&g.rig[0]);
    t.choose(|a| matches!(a, Action::Play { .. }));
    assert_eq!(changes(&t.last()[Runner as usize], "suppression").len(), 2);
    t.step(Action::Runner(Choice::Run("hq".into())));
    t.choose(|a| matches!(a,Action::Ability{uid,..} if *uid==p));
    t.apply(Action::Runner(Choice::Subtype("sentry".into())));
    for viewer in VIEWERS {
        let v = t.frames.last().unwrap().view(viewer);
        let row = &v["statChanges"][0];
        assert_eq!(row["stat"], "iceTypes");
        assert_eq!(row["uid"], ice);
        assert_eq!(row["to"], json!(["barrier", "sentry"]));
        assert_eq!(row["cause"]["kind"], "event");
        let id = row["cause"]["event"].as_str().unwrap();
        let owner = v["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["eventId"] == id)
            .unwrap();
        assert_eq!(owner["kind"], "effect");
        assert_eq!(owner["type"], "board");
        assert_eq!(owner["action"]["uid"], copy);
        assert!(v["boardReceipts"].as_array().unwrap().iter().any(|detail| {
            detail["kind"] == "subtype"
                && detail["uid"] == ice
                && detail["event"] == id
                && detail["at"] == owner["at"]
                && detail["action"] == owner["action"]
        }));
    }
}

#[test]
fn archives_reports_only_newly_turned_cards_and_clears_on_the_next_turn() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"turns":3,"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"],
                "discard":[{"id":"hedge_fund","faceup":false},"petty_cash"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5}
    }));
    let g = t.game.trusted_game();
    let hidden = g.handle(&g.corp.discard[0]);
    t.smart();
    t.step(Action::Run("archives".into()));
    for _ in 0..12 {
        if t.game.trusted_game().corp.discard[0].faceup {
            break;
        }
        t.apply(Action::Continue);
    }
    for viewer in VIEWERS {
        let v = t.frames.last().unwrap().view(viewer);
        assert_eq!(
            v["archivesRevealed"],
            json!([{"id":"hedge_fund","uid":hidden}])
        );
        assert_eq!(
            json!(changes(&v, "faceup")),
            json!([
                {"stat":"faceup","side":"corp","uid":hidden,"from":0,"to":1,"cause":{"kind":"rule","rule":"breach-archives"}}
            ])
        );
    }
    for _ in 0..3 {
        t.step(Action::Credit);
    }
    t.step(Action::EndTurn);
    for _ in 0..8 {
        if t.game.trusted_game().active == Corp {
            break;
        }
        t.apply(Action::Continue);
    }
    assert_eq!(t.game.trusted_game().active, Corp);
    assert!(t.last()[Runner as usize].get("archivesRevealed").is_none());
}
