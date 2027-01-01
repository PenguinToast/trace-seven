//! A declaration is attached to one installation. Losing a source or
//! changing an active target must not transfer it to another copy.
use super::super::ice_rows::play;
use super::*;
use crate::runner;
use serde_json::json;

fn sources(g: &Game, uid: Uid) -> Vec<String> {
    let v = board(g, Runner);
    v["choices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["card"] == g.uid(uid))
        .map(|c| c["source"].as_str().unwrap().to_owned())
        .collect()
}
fn reason(g: &Game, source: Uid) -> String {
    board(g, Runner)["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["source"] == g.uid(source))
        .unwrap()["effectMessage"]["key"]
        .as_str()
        .unwrap()
        .into()
}

// persistentChoices:10
#[test]
fn independent_targets_follow_rez_and_expire_with_the_selected_installation() {
    let mut g = table();
    let ice = put(&mut g, "ansel_1_0", "hq");
    let boom = put(&mut g, "boomerang", "");
    let v = board(&g, Runner);
    assert_eq!(v["choices"][0]["card"], g.uid(ice));
    assert!(!v["choices"].to_string().contains("ansel_1_0"));
    assert!(v["servers"][0]["ice"][0]["id"].is_null());
    g.rez(ice, 0).unwrap();
    play(&mut g, |_, _| None);
    put(&mut g, "botulus", "");
    put(&mut g, "botulus", "");
    let a = rez(&mut g, "trieste_model_bioroids", "new");
    let b = rez(&mut g, "trieste_model_bioroids", "new");
    assert_eq!(sources(&g, ice), [g.uid(boom), g.uid(a), g.uid(b)]);
    assert_eq!(
        board(&g, Runner)["servers"][0]["ice"][0]["hosted"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(reason(&g, boom).contains("can’t break"));
    g.derez(a).unwrap();
    assert_eq!(sources(&g, ice), [g.uid(boom), g.uid(b)]);
    let other = rez(&mut g, "tyr", "rd");
    g.rez(a, 0).unwrap();
    play(&mut g, |_, m| {
        m.iter()
            .find(|a| matches!(a,Action::Select(uid) if *uid==other))
            .cloned()
    });
    let mut g = restore(&g);
    assert_eq!(sources(&g, ice), [g.uid(boom), g.uid(b)]);
    assert_eq!(sources(&g, other), [g.uid(a)]);
    assert!(
        board(&g, Corp)["choices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["source"] == g.uid(a) && c["card"] == g.uid(other))
    );
    g.derez(b).unwrap();
    assert!(
        reason(&g, boom).contains("break up to 2"),
        "{}",
        reason(&g, boom)
    );
    g.trash(ice).unwrap();
    play(&mut g, |_, _| None);
    let old = g.take(ice).unwrap();
    g.corp.hand.push(old);
    g.install_corp(ice, "hq".into(), 0).unwrap();
    play(&mut g, |_, _| None);
    assert!(sources(&g, ice).is_empty());
}

// persistentChoices:45
#[test]
fn a_resolved_break_lock_survives_self_removal_but_not_reinstallation_of_the_breaker() {
    let mut g = table();
    let inner = rez(&mut g, "palisade", "hq");
    let ice = put(&mut g, "hafrun", "hq");
    let tool = put(&mut g, "cleaver", "");
    let cost = add(&mut g, "hedge_fund");
    approach(&mut g, "hq");
    g.rez(ice, 0).unwrap();
    play(&mut g, |_, m| {
        [
            Action::Select(cost),
            Action::Select(tool),
            Action::Answer(true),
        ]
        .into_iter()
        .find(|a| m.contains(a))
    });
    let source = g.uid(ice);
    g.trash(ice).unwrap();
    g.settle().unwrap();
    drive(
        &mut g,
        |g| {
            at(g, Window::EncounterIce)
                && g.side == Runner
                && g.run.as_ref().unwrap().ice == Some(inner)
        },
        |_, _| None,
    );
    let mut g = restore(&g);
    assert_eq!(sources(&g, tool), [source]);
    assert_eq!(g.break_limits(tool).source.unwrap().print.name(), "hafrun");
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a,Action::Encounter(Choice::FullBreak{uid,..})if *uid==tool))
    );
    assert!(!g.run.as_ref().unwrap().subs[0].broken);
    g.trash(tool).unwrap();
    play(&mut g, |_, _| None);
    runner::install_heap_program(&mut g, tool).unwrap();
    play(&mut g, |_, _| None);
    let mut g = restore(&g);
    assert!(board(&g, Corp)["choices"].is_null());
    assert!(g.break_limits(tool).source.is_none());
    select(
        &mut g,
        |a| matches!(a,Action::Encounter(Choice::FullBreak{uid,..}) if *uid==tool),
    );
    assert!(g.run.as_ref().unwrap().subs[0].broken);
}

// persistentChoices:124
#[test]
fn reinstalled_resources_do_not_inherit_a_start_of_turn_replacement() {
    let mut g = table();
    let source = put(&mut g, "tsakhia_bankhar_gantulga", "");
    rez(&mut g, "palisade", "hq");
    add(&mut g, "sure_gamble");
    g.begin_turn(Runner).unwrap();
    drive(
        &mut g,
        |g| g.phase == Phase::Action,
        |g, m| {
            m.iter()
                .find(|a| view::action(g, a)["server"] == "hq")
                .cloned()
        },
    );
    assert_eq!(board(&g, Corp)["choices"][0]["server"], "hq");
    g.trash(source).unwrap();
    play(&mut g, |_, _| None);
    let old = g.take(source).unwrap();
    g.runner.hand.push(old);
    runner::install_free(&mut g, source).unwrap();
    play(&mut g, |_, _| None);
    assert!(board(&g, Runner)["choices"].is_null());
    approach(&mut g, "hq");
    finish(&mut g, |_, _| None);
    assert!(g.this_turn.successful.is_empty());
    assert_eq!(g.runner.hand.len(), 1);
}

// persistentChoices:159
#[test]
fn a_card_type_and_an_ice_subtype_coexist_only_for_this_encounter() {
    let mut g = table();
    let ice = rez(&mut g, "engram_flush", "hq");
    let tool = put(&mut g, "pelangi", "");
    add(&mut g, "sure_gamble");
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce) && g.side == Runner,
        |g, m| {
            m.iter()
                .find(|a| view::action(g, a)["message"]["key"] == "event")
                .cloned()
        },
    );
    g.apply(Action::Ability {
        uid: tool,
        index: 0,
    })
    .unwrap();
    g.apply(runner::subtype_choice("barrier")).unwrap();
    let mut g = restore(&g);
    for side in [Corp, Runner] {
        let v = board(&g, side);
        let choices = v["choices"].as_array().unwrap();
        let declaration = |uid| choices.iter().find(|c| c["source"] == g.uid(uid)).unwrap();
        assert_eq!(declaration(ice)["valueMessage"]["key"], "event");
        let grant = declaration(tool);
        assert_eq!(grant["valueMessage"], json!({"key":"barrier"}));
        assert_eq!(
            grant["effectMessage"],
            json!({"key":"This ice gains {0} for this encounter.","args":{"0":{"key":"barrier"}}})
        );
        assert_eq!(grant["card"], g.uid(ice));
    }
    finish(&mut g, |_, _| None);
    assert!(board(&g, Corp)["choices"].is_null());
}
