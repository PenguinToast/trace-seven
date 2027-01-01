//! The policy sees amounts and handles from the public seat observation.
//! Registration counts and sightings have different lifetimes.
use super::*;
use crate::{
    Context, Memory, Seat,
    tests::{pilot::Pilot, position},
};
use serde_json::json;
use trace7_rules::Side::Runner;

fn face(handle: &str, name: &str) -> Seen {
    Seen {
        uid: handle.into(),
        id: if name.is_empty() {
            None
        } else {
            Some(id(name).unwrap())
        },
        ..Default::default()
    }
}

fn runner(identity: &str) -> Observation {
    let mut v = position(Runner, "action");
    v.corp.identity = Some(id(identity).unwrap());
    v.corp.active_identity = v.corp.identity;
    v.corp.credits = 30;
    v.corp.deck = 8;
    v.runner.deck = 8;
    v.runner.limit = 5;
    v
}

fn observe<'a>(v: &'a Observation, m: &'a mut Memory, list: Option<&'a List>) -> Seat<'a> {
    m.knowledge.observe(v, ARCHITECT, list.is_some());
    Seat::new(
        v,
        m,
        Context {
            level: ARCHITECT,
            practice: true,
            opponent: list,
            ..Default::default()
        },
    )
}

#[test]
fn simultaneous_sightings_spend_influence_once_after_repeated_private_access() {
    let mut v = runner("nbn_reality_plus");
    let mut m = Memory::default();
    let name = "measured_response";
    v.corp.discard.push(face("first", name));
    observe(&v, &mut m, None);
    assert_eq!(m.knowledge.spent_influence(), 4);
    assert_eq!(m.knowledge.remaining_influence(), Some(11));
    v.corp.discard.clear();
    v.phase = "access";
    v.access_origin = Some(AccessOrigin::Hand);
    v.focus = Some(face("new", name));
    for _ in 0..3 {
        observe(&v, &mut m, None);
    }
    assert_eq!(m.knowledge.spent_influence(), 4);
    assert!(observe(&v, &mut m, None).response_risk(3, 2, 4));
    v.corp.discard.push(face("second", name));
    v.corp.visible_hand.push(face("new", name));
    observe(&v, &mut m, None);
    assert_eq!(m.knowledge.spent_influence(), 8);
    assert_eq!(m.knowledge.possible(None, name), 2);
    assert_eq!(m.knowledge.shown, List::from([(id(name).unwrap(), 2)]));
}

#[test]
fn a_known_import_can_remain_in_hq_at_the_limit_but_not_after_it_is_spent() {
    let mut v = runner("haas_bioroid_precision_design");
    for (name, n) in [("end_of_the_line", 2), ("spin_doctor", 3)] {
        v.corp
            .discard
            .extend((0..n).map(|i| face(&format!("{name}{i}"), name)));
    }
    let mut m = Memory::default();
    observe(&v, &mut m, None);
    assert_eq!(m.knowledge.remaining_influence(), Some(4));
    assert!(m.knowledge.threat(None, "end_of_the_line", false));
    v.phase = "access";
    v.access_origin = Some(AccessOrigin::Hand);
    v.focus = Some(face("hq", "measured_response"));
    let seat = observe(&v, &mut m, None);
    assert_eq!(seat.memory.knowledge.remaining_influence(), Some(0));
    assert!(!seat.memory.knowledge.threat(None, "end_of_the_line", false));
    assert!(seat.response_risk(3, 0, 4));
    assert_eq!(m.knowledge.possible(None, "urtica_cipher"), 0);
    assert_eq!(m.knowledge.possible(None, "hedge_fund"), 3);
    v.corp.discard.push(face("played", "measured_response"));
    v.phase = "action";
    v.access_origin = None;
    v.focus = None;
    assert!(!observe(&v, &mut m, None).response_risk(3, 0, 4));
}

fn hidden_remote(advancement: i64) -> Observation {
    let mut v = runner("nbn_reality_plus");
    let mut root = face("hidden", "");
    root.counters.advancement = advancement;
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![root],
        ..Default::default()
    });
    v
}

#[test]
fn remember_a_revealed_trap_without_reading_the_unknown_remote() {
    let mut v = hidden_remote(1);
    let mut m = Memory::default();
    let risk = |v: &Observation, m: &mut Memory| observe(v, m, None).ambush_buffer(&v.servers[0]);
    assert_eq!(risk(&v, &mut m), 0);
    v.phase = "access";
    v.access_origin = Some(AccessOrigin::Hand);
    v.focus = Some(face("from-hq", "urtica_cipher"));
    observe(&v, &mut m, None);
    v.focus = None;
    v.access_origin = None;
    v.phase = "action";
    assert_eq!(risk(&v, &mut m), 3);
    assert_eq!(risk(&v, &mut Memory::default()), 0);
    assert!(v.servers[0].root[0].id.is_none());
}

#[test]
fn an_empty_stack_does_not_erase_a_seen_ambush_or_create_one_without_evidence() {
    let mut v = hidden_remote(4);
    v.runner.deck = 0;
    v.runner.limit = 3;
    let avoid = |v: &Observation, grip| {
        let m = Memory::default().observed(v);
        let seat = Seat::new(
            v,
            &m,
            Context {
                level: ARCHITECT,
                practice: false,
                ..Default::default()
            },
        );
        seat.avoid_unlisted_ambush(&v.servers[0], grip)
    };
    assert!(!avoid(&v, 3));
    v.corp.discard.push(face("seen", "urtica_cipher"));
    assert!(avoid(&v, 3));
    assert!(!avoid(&v, 6));
    v.corp.points = v.corp.goal - 2;
    assert!(!avoid(&v, 3));
}

#[test]
fn a_demonstrated_tag_strategy_calls_for_a_last_click_survival_draw() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":1,
        "corp":{"identity":"nbn_reality_plus","credits":30,"deck":vec!["hedge_fund";8],"discard":["oppo_research"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":2,"deck":vec!["sure_gamble";8],"hand":vec!["sure_gamble";3]}
    }));
    p.until_action();
    assert_eq!(p.pick().kind, "draw");
}

#[test]
fn published_counts_never_leak_into_sightings_or_an_unlisted_seat() {
    let v = runner("nbn_reality_plus");
    let snapshot = runner("nbn_reality_plus");
    let list = List::from([
        (id("end_of_the_line").unwrap(), 1),
        (id("hedge_fund").unwrap(), 3),
    ]);
    let mut m = Memory::default();
    assert_eq!(observe(&v, &mut m, Some(&list)).tag_damage(1), 4);
    assert!(m.knowledge.shown.is_empty());
    let closed = Seat::new(
        &v,
        &m,
        Context {
            level: ARCHITECT,
            ..Default::default()
        },
    );
    assert_eq!(closed.tag_damage(1), 0);
    for tier in [0., 1., 1.5] {
        let ctx = Context {
            level: crate::planning_depth(tier, &v),
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        assert!(Seat::new(&v, &m, ctx).opponent.is_none());
    }
    assert!(v == snapshot);
    assert!(
        !serde_json::to_string(&m)
            .unwrap()
            .contains("end_of_the_line")
    );
}

#[test]
fn public_list_traps_require_a_remaining_copy_and_the_printed_activation_cost() {
    let mut v = hidden_remote(2);
    let urtica = List::from([
        (id("offworld_office").unwrap(), 1),
        (id("urtica_cipher").unwrap(), 1),
    ]);
    let cerebral = List::from([(id("cerebral_overwriter").unwrap(), 1)]);
    let risk = |v: &Observation, list: &List| {
        assert!(v.servers[0].root[0].id.is_none());
        observe(v, &mut Memory::default(), Some(list)).ambush_buffer(&v.servers[0])
    };
    assert_eq!(risk(&v, &urtica), 4);
    v.corp.discard.push(face("copy", ""));
    assert_eq!(risk(&v, &urtica), 4);
    v.corp.discard[0].id = id("urtica_cipher").ok();
    assert_eq!(risk(&v, &urtica), 0);
    v.corp.credits = 2;
    assert_eq!(risk(&v, &cerebral), 0);
    v.corp.credits = 3;
    assert_eq!(risk(&v, &cerebral), 2);
    v.corp.discard.clear();
    v.corp.hand_size = 1;
    assert_eq!(risk(&v, &urtica), 4);

    // If the advanced card can be an upgrade, the unadvanced
    // neighbour can still be a damaging asset.
    v.corp.credits = 4;
    let mut list = List::from([
        (id("byte").unwrap(), 1),
        (id("offworld_office").unwrap(), 1),
    ]);
    v.servers[0].root.push(face("neighbour", ""));
    assert_eq!(risk(&v, &list), 0);
    list.insert(id("vladisibirsk_city_grid").unwrap(), 1);
    assert_eq!(risk(&v, &list), 3);
    v.servers[0].root.pop();
    v.servers[0].root[0].counters.advancement = 3;
    list.insert(id("mushin_no_shin").unwrap(), 1);
    assert_eq!(risk(&v, &list), 0);
    v.corp.discard.push(face("operation", "mushin_no_shin"));
    assert_eq!(risk(&v, &list), 3);
}
