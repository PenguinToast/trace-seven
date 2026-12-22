use super::*;
use std::collections::HashMap;

fn player(owner: &str, name: &str) -> Seat {
    Seat {
        owner: owner.into(),
        name: name.into(),
        account: true,
        ..Default::default()
    }
}

#[test]
fn private_directory_and_watch_link_cannot_grant_a_seat() {
    let room = Room::open(
        player("left-owner", "Left"),
        &json!({
            "side":"corp", "format":"starter", "spectators":"link", "private":true,
        }),
    )
    .unwrap();
    // Also cover the typed row shape used between PostgreSQL transactions.
    let room: Room = serde_json::from_value(json!(room)).unwrap();
    let profiles = HashMap::new();
    let entry = room.info("outsider", None, &profiles);
    assert!(entry["id"].as_str().unwrap().starts_with("private:"));
    assert_eq!(entry["seats"], json!({}));
    assert!(!entry.to_string().contains(&room.id));
    let key = room.policy.watch_invite.as_deref().unwrap();
    let link = room.info("outsider", Some(key), &profiles);
    assert_eq!(link["id"], key);
    assert_eq!(link["watchOnly"], true);
    assert_eq!(link["spectators"], true);
    for secret in [
        &room.id,
        "left-owner",
        "chatId",
        "watchInvite",
        "joinKey",
        "deck",
    ] {
        assert!(!link.to_string().contains(secret));
    }

    let mine = room.info("left-owner", None, &profiles);
    assert_eq!(mine["watchInvite"], key);
    assert_eq!(mine["id"], room.id);
    assert_eq!(mine["side"], "corp");
    assert_eq!(mine["deck"]["format"], "starter");
}

#[test]
fn leaving_rotates_tokens_drops_consent_and_preserves_only_the_remaining_deck() {
    let mut room=Room::open(player("left-owner","Left"), &json!({
        "side":"corp","format":"boosted","private":false,"spectators":"link","openDecklists":true,"livePointers":true,
    })).unwrap();
    room.seats.insert(
        Side::Runner,
        player("right-owner", "Right")
            .at(Side::Runner, "boosted")
            .unwrap(),
    );
    let mut ready = json!({"spectators":true,"livePointers":true});
    assert!(room.policy.consent(&ready).is_err());
    ready["openDecklists"] = true.into();
    let consent = room.policy.consent(&ready).unwrap();
    assert_eq!(
        consent.as_deref(),
        Some("livePointers:openDecklists:inviteBoard")
    );
    let right = room.seats.get_mut(&Side::Runner).unwrap();
    right.viewing_consent = consent;
    right.ready = true;
    let old_link = room.policy.watch_invite.clone();
    let frame = json!({"chatId":room.chat_id,"text":"Ready?"});
    let left = player("left-owner", "Left");
    talk::post_room(&mut room, &left, Side::Corp, &frame).unwrap();
    let profiles = HashMap::new();
    let before = room.info("right-owner", None, &profiles);
    assert_eq!(before["deck"]["side"], "runner");
    assert_eq!(before["chat"][0]["text"], "Ready?");
    assert!(before["chat"][0].get("owner").is_none());
    room.leave(Side::Corp, left, false).unwrap();
    assert_ne!(old_link, room.policy.watch_invite);
    assert_eq!(room.title, "Right’s table");
    assert!(room.messages.is_empty());
    let remaining = &room.seats[&Side::Runner];
    assert!(!remaining.ready);
    assert!(remaining.viewing_consent.is_none());
    assert_eq!(remaining.deck.as_ref().unwrap()["side"], "runner");
    assert!(
        talk::post_room(
            &mut room,
            &player("right-owner", "Right"),
            Side::Runner,
            &frame
        )
        .is_err()
    );
    let former = room.info("left-owner", None, &profiles);
    assert_eq!(former["spectators"], false);
    for key in ["chatId", "chat", "deck", "watchInvite", "side"] {
        assert!(former.get(key).is_none());
    }
}

#[test]
fn fixed_lists_cannot_be_relabelled_or_modified_before_admission() {
    let mut list = deck::opponent(&json!("starter-corp"), Side::Corp).unwrap();
    assert!(deck::clean(&list, Side::Runner, None).is_err());
    assert!(deck::clean(&list, Side::Corp, Some("boosted")).is_err());
    list["owner"] = "forged".into();
    list["plan"] = "private".into();
    let admitted = deck::clean(&list, Side::Corp, None).unwrap();
    assert!(admitted.get("owner").is_none() && admitted.get("plan").is_none());
    list["cards"]["hedge_fund"] = 99.into();
    assert!(deck::clean(&list, Side::Corp, None).is_err());
}
