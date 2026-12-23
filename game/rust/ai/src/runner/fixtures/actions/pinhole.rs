//! A single installed-card access in another server replaces the entire
//! breach. Plan before the run and handle the resulting legal menus.
use super::*;
use crate::tests::pilot::deck;

fn pd(runner: &str, mut setup: Value) -> Pilot {
    setup["corp"]["identity"] = json!(deck("nrdb99046").identity.name());
    setup["runner"]["identity"] = json!(deck(runner).identity.name());
    let mut p = access_position(setup);
    p.opponent = registered("nrdb99046");
    p
}
fn cohort(exposed: bool, cup: bool) -> Pilot {
    let mut setup = json!({
        "runner":{"hand":["pinhole_threading"]},
        "servers":[{"id":"remote1","root":[{"id":"cohort_guidance_program","rezzed":true}],"ice":[{"id":"palisade","rezzed":true}]}]
    });
    if exposed {
        setup["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"remote2","root":[{"id":"hostile_architecture","rezzed":true}]}));
        setup["runner"]["hand"]
            .as_array_mut()
            .unwrap()
            .push(json!("deep_dive"));
    }
    if cup {
        setup["rig"] = json!(["cupellation"]);
    }
    let mut p = access_position(setup);
    p.opponent.insert(id("cohort_guidance_program").unwrap(), 1);
    p.opponent.insert(id("regenesis").unwrap(), 3);
    if exposed {
        p.opponent.insert(id("hostile_architecture").unwrap(), 1);
    }
    p
}
fn play(p: &mut Pilot) {
    assert_eq!(p.step().id, id("pinhole_threading").ok());
    settle(p);
}
fn hosted(p: &Pilot, target: trace7_rules::Uid) {
    let cup = p.game.rig[0].uid;
    assert_eq!(
        p.game
            .hosted
            .iter()
            .filter(|p| p.host == Some(cup))
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        vec![target]
    );
}

#[test]
fn enter_at_hq_then_host_wage_workers_instead_of_the_subscription() {
    let mut p = pd(
        "worlds26-03-runner",
        json!({
            "rig":["cupellation"],
            "runner":{"credits":2,"hand":["deep_dive","pinhole_threading"]},
            "servers":[
                {"id":"remote1","root":[{"id":"tiered_subscription","rezzed":true}],"ice":[{"id":"palisade","rezzed":true}]},
                {"id":"remote2","root":[{"id":"wage_workers","rezzed":true}],"ice":[{"id":"palisade","rezzed":true}]},
                {"id":"rd","ice":[{"id":"palisade","rezzed":true}]},
                {"id":"archives","ice":[{"id":"palisade","rezzed":true}]}]
        }),
    );
    let decoy = p.game.server("remote1").unwrap().root[0].uid;
    let wages = p.game.server("remote2").unwrap().root[0].uid;
    play(&mut p);
    assert!(p.memory.runs.reached_server("hq"));
    hosted(&p, wages);
    assert_eq!(p.game.server("remote1").unwrap().root[0].uid, decoy);
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn reserve_the_full_trash_payment_before_playing_the_event() {
    let mut p = cohort(false, false);
    let target = p.game.servers[3].root[0].uid;
    p.game.runner.credits = 2;
    assert_ne!(p.pick().id, id("pinhole_threading").ok());
    p.game.runner.credits += 1;
    play(&mut p);
    assert!(p.game.corp.discard.iter().any(|p| p.uid == target));
}

#[test]
fn a_remembered_agenda_in_another_root_cannot_be_stolen_through_archives() {
    let mut p = access_position(json!({
        "runner":{"hand":["pinhole_threading"]},
        "corp":{"discard":["send_a_message"]},
        "servers":[{"id":"remote1","root":[{"id":"send_a_message","rezzed":false}],"ice":[{"id":"palisade","rezzed":true}]}]
    }));
    p.game.corp.discard[0].faceup = true;
    p.opponent = registered("nrdb99046");
    let root = &p.game.servers[3].root[0];
    let uid = p.game.handle(root);
    p.memory.knowledge.observed_roots().insert(uid, root.id);
    let action = p.pick();
    assert_eq!(
        (action.kind, action.server.as_deref()),
        ("run", Some("archives"))
    );
}

#[test]
fn event_and_access_companions_pay_their_respective_costs_in_both_hidden_worlds() {
    for print in ["humanoid_resources", "send_a_message"] {
        let mut p = pd(
            "nrdb99237",
            json!({
                "runner":{"credits":4,"hand":["pinhole_threading","finality"]},
                "rig":["mystic_maemi","fencer_fueno"],
                "servers":[{"id":"remote1","root":[{"id":print,"rezzed":false}],"ice":[{"id":"scatter_field","rezzed":true}]}]
            }),
        );
        for f in &mut p.game.rig {
            f.credits = 1;
        }
        let uid = p.game.servers[3].root[0].uid;
        play(&mut p);
        if print == "humanoid_resources" {
            assert!(p.game.corp.discard.iter().any(|f| f.uid == uid));
        } else {
            assert_eq!(p.game.servers[3].root[0].uid, uid);
        }
        assert_eq!(p.game.runner.credits, 4);
    }
}

#[test]
fn avoid_a_lethal_global_trash_trigger_or_host_the_accessed_asset_instead() {
    for cup in [false, true] {
        let mut p = cohort(true, cup);
        if cup {
            let uid = p.game.servers[3].root[0].uid;
            play(&mut p);
            hosted(&p, uid);
            assert_eq!(p.game.runner.hand.len(), 1);
        } else {
            assert_ne!(p.pick().id, id("pinhole_threading").ok());
        }
    }
}
