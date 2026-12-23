use super::*;
use crate::native::delivery::{Board, Snapshot};
use serde_json::json;

fn seat(owner: &str, id: &str, wire: serde_json::Value) -> Notice {
    Notice::Seat {
        owner: owner.to_owned(),
        snapshot: Snapshot {
            board: Board {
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
        },
    }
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

mod leases;
