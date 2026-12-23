use super::*;
use crate::native::delivery::{Addressed, Board};
use serde_json::json;

fn seat(owner: &str, id: &str, wire: serde_json::Value) -> Notice {
    Notice::Seat(Addressed::for_test(
        owner,
        true,
        Board {
            id: id.to_owned(),
            revision: 52,
            room: true,
            finished: false,
            spectator_chat: false,
            opponent: None,
            portraits: None,
            pointers: None,
        },
        wire,
    ))
}

#[test]
fn public_notice_contains_only_routing_hints_and_skips_its_publisher() {
    let owner = "b".repeat(64);
    let other = "a".repeat(64);
    let board = |side| {
        json!({
            "snapshot":{
                "brief":{"id":"bogus-wire-id","revision":52,"side":side},
                "view":{"hand":["private"]},"chat":[{"text":"secret"}],
                "decklist":{"secret":3},"watchKey":"key"
            }
        })
    };
    let update = Update {
        value: json!({"receipt":"secret"}),
        notifications: vec![
            seat(&owner, "match-id", board("corp")),
            seat(&other, "match-id", board("runner")),
        ],
        refresh_lobby: true,
        ..Update::default()
    };
    let notice = Change::update(&update, 91).unwrap();
    let wire = serde_json::to_string(&notice).unwrap();
    assert_eq!(
        serde_json::to_value(&notice).unwrap(),
        json!({
            "publisher":91,"match":"match-id","seats":[owner,other],
            "rooms":true,"lobbyChat":false,
        })
    );
    assert!(Change::parse(&wire, 91).is_none());
    assert_eq!(Change::parse(&wire, 92).unwrap().seats.len(), 2);
    assert!(Change::update(&Update::default(), 91).is_none());
}

#[test]
fn private_preferences_cannot_be_routed_to_another_owner_or_spectator() {
    let owner = "a".repeat(64);
    let update = Update {
        notifications: vec![seat(&owner, "m", json!({}))],
        private: true,
        ..Update::default()
    };
    let notice = Change::update(&update, 81).unwrap();
    let mut data = serde_json::to_value(&notice).unwrap();
    assert_eq!(
        Change::parse(&data.to_string(), 82).unwrap().private_to,
        Some(owner)
    );
    data["privateTo"] = "b".repeat(64).into();
    assert!(Change::parse(&data.to_string(), 82).is_none());
    assert!(Change::parse(r#"{"match":"m","rooms":true}"#, 82).is_none());
    assert!(Change::parse(r#"{"match":"m","seats":["token"]}"#, 82).is_none());
}

#[test]
fn presence_keys_match_the_typescript_listener_and_are_scoped_to_the_schema() {
    let schema = "nr_test_0123456789abcdef0123456789abcdef";
    let name = channel(schema, "game");
    assert_eq!(
        name,
        "netrunner_game_44dd778df5a7b206683c09b18edda94d535b0cfd"
    );
    let owner = "a".repeat(64);
    let key = presence_key(&name, &owner);
    assert_eq!(key, 5_321_340_505_000_675_532);
    assert_ne!(key, presence_key(&channel("other", "game"), &owner));
}

#[test]
fn a_presence_wakeup_targets_the_same_seat_without_publishing_its_owner() {
    let owner = "a".repeat(64);
    let payload = serde_json::to_string(&Change::presence(&owner)).unwrap();
    assert!(!payload.contains(&owner));
    let notice = Change::parse(&payload, 33).unwrap();
    assert!(notice.presence_only && notice.rooms);
    assert_eq!(notice.presence_key, Some(presence_hint(&owner)));
    assert_ne!(notice.presence_key, Some(presence_hint(&"b".repeat(64))));

    // A prior replica cannot narrow the wakeup, so refresh the directory.
    let old = Change::parse(r#"{"presenceOnly":true,"rooms":true}"#, 33).unwrap();
    assert!(old.presence_only && old.rooms && old.presence_key.is_none());
}

#[test]
fn a_presence_hint_cannot_hide_a_board_or_directory_change() {
    let owner = "a".repeat(64);
    let base = serde_json::to_value(Change::presence(&owner)).unwrap();
    for extra in [
        json!({"match":"board","seats":[owner]}),
        json!({"expiredGame":"board"}),
        json!({"portraitOwner":owner}),
        json!({"lobbyChat":true}),
        json!({"rooms":false}),
        json!({"presenceOnly":false}),
        json!({"presenceKey":owner}),
    ] {
        let mut mixed = base.clone();
        mixed
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        assert!(Change::parse(&mixed.to_string(), 33).is_none());
    }
}

mod leases;
