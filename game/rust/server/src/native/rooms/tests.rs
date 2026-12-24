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

#[test]
fn pinned_and_current_editions_preserve_the_reviewed_pool() {
    let room = |options: Value| Room::open(player("left", "Left"), &options);
    for family in ["standard", "startup", "eternal", "reboot"] {
        let current = trace7_formats::current_format(family).unwrap();
        let p = json!({"side":"runner","format":current,"ruleChoice":{"current":family}});
        assert_eq!(room(p).unwrap().format, current);
    }
    for edition in ["system_gateway", "core"] {
        // Retained box decks can be submitted directly. The moving room
        // preference cannot be forged to point at either retired box.
        let mut p = json!({"side":"corp","format":edition});
        assert_eq!(room(p.clone()).unwrap().format, edition);
        p["ruleChoice"] = json!({"exact":edition});
        assert!(room(p).is_err());
    }
    let old = "history:standard-elevation:standard_ban_list_25_12";
    let mut p = json!({"side":"corp","format":old,"ruleChoice":{"exact":old}});
    assert_eq!(room(p.clone()).unwrap().format, old);
    p["ruleChoice"] = json!({"current":"standard"});
    assert!(room(p).is_err());
    assert!(room(json!({"side":"runner","format":"history:standard-elevation:bogus"})).is_err());
}

#[test]
fn supported_pairings_keep_both_registered_editions() {
    use trace7_live::manual::ManualMatch;
    let corp = deck::opponent(&json!("built"), Side::Corp).unwrap();
    let runner = deck::opponent(&json!("docklands"), Side::Runner).unwrap();
    let deal = |left: &Value, right: &Value| {
        ManualMatch::from_decks("registered", &serde_json::to_vec(&[left, right]).unwrap())
    };
    for format in ["starter", "boosted"] {
        let left = deck::opponent(&json!(format!("{format}-corp")), Side::Corp).unwrap();
        let right = deck::opponent(&json!(format!("{format}-runner")), Side::Runner).unwrap();
        let game = deal(&left, &right).unwrap();
        assert_eq!(
            game.trusted_game().goal,
            if format == "starter" { 6 } else { 7 }
        );
        assert!(deal(&left, &runner).is_err());
        assert!(deal(&corp, &right).is_err());
        if format == "starter" {
            let other = deck::opponent(&json!("boosted-runner"), Side::Runner).unwrap();
            assert!(deal(&left, &other).is_err());
        }
    }
    for format in [
        "system_gateway",
        "core",
        "startup",
        "standard",
        "open",
        "unlimited",
        "history:standard-elevation:standard_ban_list_25_12",
    ] {
        let mut list = runner.clone();
        list["format"] = json!(format);
        let admitted = deck::clean(&list, Side::Runner, Some(format)).unwrap();
        assert_eq!(admitted, list);
        let game = deal(&corp, &admitted).unwrap();
        assert_eq!(game.trusted_game().formats, ["system_gateway", format]);
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn malformed_counts_block_selection_solo_and_both_ready_votes_without_leaking_a_card() {
    crate::native::testdb::isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        let mut corp = deck::opponent(&json!("built"), Side::Corp).unwrap();
        let mut runner = deck::opponent(&json!("docklands"), Side::Runner).unwrap();
        corp["format"] = json!("open");
        runner["format"] = json!("open");
        let accepted = deck::clean(&runner, Side::Runner, Some("open")).unwrap();
        runner["cards"]["sure_gamble"] = json!(2.5);
        let reason = "Choose a legal deck for this side and format.";
        let solo_request = json!({"side":"corp","deck":corp,"enemy":runner,"level":1});
        assert_eq!(
            solo(&tx, player("a", "A"), &solo_request)
                .await
                .err()
                .as_deref(),
            Some(reason)
        );
        let mut room = Room::open(
            player("a", "A"),
            &json!({
                "side":"corp","format":"open","private":true,"spectators":"off"
            }),
        )
        .unwrap();
        let mut earlier = player("b", "B");
        earlier.deck = Some(accepted.clone());
        room.seats.insert(Side::Runner, earlier);
        room.seats.get_mut(&Side::Corp).unwrap().deck = Some(corp);
        let selection = json!({"deck":runner});
        assert_eq!(
            room.change(&tx, player("b", "B"), "deck", &selection)
                .await
                .err()
                .as_deref(),
            Some(reason)
        );
        assert_eq!(room.seats[&Side::Runner].deck.as_ref(), Some(&accepted));

        // Stored seats also cross the admission boundary at each ready vote.
        room.seats.get_mut(&Side::Runner).unwrap().deck = Some(runner);
        let mut room: Room = serde_json::from_value(json!(room)).unwrap();
        let vote = json!({"ready":true});
        assert_eq!(
            room.ready(&tx, Side::Runner, &vote).await.unwrap_err(),
            reason
        );
        // The opponent gets no information about the contents of the bad list.
        room.seats.get_mut(&Side::Runner).unwrap().ready = true;
        assert_eq!(
            room.ready(&tx, Side::Corp, &vote).await.unwrap_err(),
            "Your opponent needs to choose a legal deck again."
        );
        assert!(room.game.is_none());
        assert!(
            tx.query("SELECT id FROM native_matches", &[])
                .await
                .unwrap()
                .is_empty()
        );
    })
    .await;
}

mod live_pointers;
mod seeded;

mod conversation;

mod activity;
