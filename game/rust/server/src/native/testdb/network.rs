//! Private multiplayer flows go through authenticated command bytes and
//! seat-specific socket updates, including cold reads on another node.
mod rewind;

use super::{Socket, replicas};
use crate::native::rooms::deck::opponent;
use serde_json::{Value, json};
use trace7_command::Side::{self, Corp, Runner};

pub(in crate::native) fn deck(name: &str, side: Side) -> Value {
    opponent(&json!(name), side).unwrap()
}

fn merge(mut record: Value, fields: Value) -> Value {
    record
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    record
}

pub(in crate::native) fn last_rooms(socket: &Socket) -> &Value {
    socket
        .pending()
        .iter()
        .rev()
        .find_map(|message| {
            message
                .get("rooms")
                .or_else(|| message["lobby"].get("rooms"))
        })
        .unwrap()
}

pub(in crate::native) async fn inspect(socket: &mut Socket, room: &Value) -> Value {
    socket.send("inspect", json!({"room":room})).await
}

// Inspect replies and lobby broadcasts arrive independently. Consume the
// broadcasts in order so an earlier one-seat frame cannot satisfy a later
// departure. Check disclosure on intermediate frames as well.
async fn spectator_listing(socket: &mut Socket, room: &Value, identities: Option<&Value>) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let push = socket
                .next(|v| v["rooms"].is_array() || v["lobby"]["rooms"].is_array())
                .await;
            let rows = push.get("rooms").unwrap_or(&push["lobby"]["rooms"]);
            let Some(row) = rows.get(0) else { continue };
            assert!(row["id"].is_string());
            if row["private"] == true {
                assert_eq!(row["seats"], json!({}));
                assert_ne!(&row["id"], room);
            }
            assert!(row.get("deck").is_none());
            assert!(!row.to_string().contains("\"cards\""));
            if row.get("identities") == identities {
                return row.clone();
            }
        }
    })
    .await
    .expect("missing lobby identity update")
}

async fn defaults(socket: &mut Socket) -> Value {
    socket.send("roomDefaults", json!({})).await
}

pub(in crate::native) async fn register(socket: &mut Socket, room: &Value, list: &Value) {
    socket.send("deck", json!({"room":room,"deck":list})).await;
}

async fn join(socket: &mut Socket, room: &Value) {
    socket
        .send("join", json!({"room":room,"side":"runner"}))
        .await;
}

pub(in crate::native) async fn ready(
    corp: &mut Socket,
    runner: &mut Socket,
    room: &Value,
) -> Value {
    for player in [&mut *corp, runner] {
        player
            .send("ready", json!({"room":room,"ready":true}))
            .await;
    }
    let game = inspect(corp, room).await["match"].clone();
    assert!(game.is_string());
    game
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn room_preferences_follow_the_account_and_only_change_after_a_successful_creation() {
    replicas(|_, left, right| {
        Box::pin(async move {
            let seat = left.member("Host").await;
            let mut host = seat.socket().await;
            let mut tablet = right.resume(&seat).socket().await;
            let mut other = right.member("Other").await.socket().await;
            assert!(defaults(&mut host).await.is_null());
            let open = json!({"side":"corp","format":"starter","private":false,"title":"One night only","fullInfo":true,"publicFullInfo":true});
            let first = host.request_id("room", open.clone(), "initial").await["value"].clone();
            assert!(first.is_string());
            let saved = json!({"side":"corp","format":"starter","isPublic":true,"audience":"public",
            "hidden":"public","openDecklists":false,"allowSpectatorChat":true});
            assert_eq!(defaults(&mut tablet).await, saved);
            join(&mut other, &first).await;
            assert!(
                other
                    .send("roomDefaults", json!({"owner":seat.identity.owner}))
                    .await
                    .is_null()
            );
            let format = trace7_formats::current_format("standard").unwrap();
            let rule = json!({"current":"standard"});
            let room = tablet.send("room",json!({
                "side":"runner", "format":format, "ruleChoice":rule, "private":true, "spectators":true,
                "fullInfo":true, "openDecklists":true, "allowSpectatorChat":false, "livePointers":false,
            })).await;
            let view = inspect(&mut host, &room).await;
            assert_eq!(view["format"], format);
            assert!(view.get("ruleChoice").is_none());
            assert!(defaults(&mut other).await.is_null());
            for (patch, reason) in [
                (json!({"ruleChoice":rule}), ""),
                (
                    json!({"private":true,"spectators":true}),
                    "requires public spectators",
                ),
                (json!({"livePointers":"on"}), ""),
            ] {
                host.reject("room", merge(open.clone(), patch), reason)
                    .await;
            }
            assert_eq!(
                host.request_id("room", open.clone(), "initial").await["value"],
                first
            );
            assert_eq!(
                defaults(&mut host).await,
                json!({"side":"runner","format":format,"ruleChoice":rule,"isPublic":false,
            "audience":"link","hidden":"link","openDecklists":true,"allowSpectatorChat":false,"livePointers":false})
            );
            host.send("room", open.clone()).await;
            let saved = merge(saved, json!({"livePointers":false}));
            assert_eq!(
                defaults(&mut tablet).await,
                merge(saved.clone(), json!({"audience":"link"}))
            );
            let legacy = tablet
                .send("room", json!({"side":"corp","format":"starter"}))
                .await;
            assert_eq!(inspect(&mut host, &legacy).await["viewing"], "off");
            assert_eq!(
                defaults(&mut host).await,
                merge(
                    saved.clone(),
                    json!({"isPublic":false,"audience":"off","hidden":"off"})
                )
            );
            for room in [first, legacy] {
                host.send("leave", json!({"room":room})).await;
            }
            let by_link = merge(
                open.clone(),
                json!({"spectators":"link","publicFullInfo":false}),
            );
            host.send("room", by_link.clone()).await;
            for patch in [json!({"publicFullInfo":true}), json!({"spectators":"off"})] {
                tablet
                    .reject("room", merge(by_link.clone(), patch), "")
                    .await;
            }
            assert_eq!(
                defaults(&mut tablet).await,
                merge(saved.clone(), json!({"audience":"link","hidden":"link"}))
            );
            tablet
                .send("room", merge(open, json!({"spectators":"public"})))
                .await;
            assert_eq!(defaults(&mut host).await, saved);
        })
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn lobby_tracks_identity_changes_and_departures_without_leaking_private_lists() {
    replicas(async |_, left, _| {
        let mut corp = left.member("North").await.socket().await;
        let mut runner = left.member("South").await.socket().await;
        let mut viewer = left.member("East").await.socket().await;
        let room = corp
            .send(
                "room",
                json!({"format":"standard","private":true,"side":"corp"}),
            )
            .await;
        assert!(
            inspect(&mut viewer, &room)
                .await
                .get("identities")
                .is_none()
        );
        spectator_listing(&mut viewer, &room, None).await;
        let switchyard = deck("switchyard", Corp);
        let undertow = deck("undertow", Corp);
        let nightshift = deck("nightshift", Runner);
        register(&mut corp, &room, &switchyard).await;
        let first = json!({"corp":switchyard["identity"]});
        assert_eq!(inspect(&mut viewer, &room).await["identities"], first);
        spectator_listing(&mut viewer, &room, Some(&first)).await;
        register(&mut corp, &room, &undertow).await;
        join(&mut runner, &room).await;
        register(&mut runner, &room, &nightshift).await;
        let identities = json!({"corp":undertow["identity"],"runner":nightshift["identity"]});
        let guest = inspect(&mut viewer, &room).await;
        let listing = spectator_listing(&mut viewer, &room, Some(&identities)).await;
        assert_eq!(listing["seats"], json!({}));
        assert_ne!(listing["id"], room);
        for info in [&listing, &guest] {
            assert_eq!(info["identities"], identities);
            assert!(info.get("deck").is_none());
            let encoded = info.to_string();
            assert!(!encoded.contains("Undertow"));
            assert!(!encoded.contains("\"cards\""));
        }
        let own = inspect(&mut corp, &room).await;
        assert_eq!(own["identities"], identities);
        assert_eq!(own["deck"]["cards"], undertow["cards"]);
        runner.send("leave", json!({"room":room})).await;
        let remaining = json!({"corp":undertow["identity"]});
        assert_eq!(inspect(&mut viewer, &room).await["identities"], remaining);
        spectator_listing(&mut viewer, &room, Some(&remaining)).await;
        corp.send("switch", json!({"room":room})).await;
        assert!(
            inspect(&mut viewer, &room)
                .await
                .get("identities")
                .is_none()
        );
        spectator_listing(&mut viewer, &room, None).await;
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn open_list_consent_applies_to_starting_counts_and_must_be_renewed_for_each_deal() {
    replicas(|db, left, _| {
        Box::pin(async move {
            let mut corp = left.member("North").await.socket().await;
            let mut runner = left.member("South").await.socket().await;
            let mut viewer = left.member("East").await.socket().await;
            db.execute("UPDATE accounts SET auto_share_replay=false", &[])
                .await
                .unwrap();
            let setup =
                json!({"format":"standard","side":"corp","spectators":true,"fullInfo":true});
            corp.reject(
                "room",
                merge(setup.clone(), json!({"openDecklists":"yes"})),
                "",
            )
            .await;
            let room = corp
                .send("room", merge(setup, json!({"openDecklists":true})))
                .await;
            let switchyard = deck("switchyard", Corp);
            let nightshift = deck("nightshift", Runner);
            register(&mut corp, &room, &switchyard).await;
            let invite = inspect(&mut runner, &room).await;
            let identity = json!({"corp":switchyard["identity"]});
            let listing = spectator_listing(&mut runner, &room, Some(&identity)).await;
            for info in [&invite, &listing] {
                assert_eq!(info["openDecklists"], true);
                assert!(!info.to_string().contains("\"cards\""));
            }
            join(&mut runner, &room).await;
            register(&mut runner, &room, &nightshift).await;
            let basic = json!({"room":room,"ready":true,"spectators":true,"fullInfo":true});
            let agree = merge(basic.clone(), json!({"openDecklists":true}));
            corp.reject("ready", basic.clone(), "open decklists").await;
            db.execute(
                r#"UPDATE native_rooms SET data=jsonb_set(data,'{seats,corp}',
                (data#>'{seats,corp}') || '{"ready":true,"viewingConsent":"full"}'::jsonb)
                WHERE id=$1"#,
                &[&room.as_str().unwrap()],
            )
            .await
            .unwrap();
            runner
                .reject("ready", agree.clone(), "opponent must review")
                .await;
            corp.send("ready", agree.clone()).await;
            let waiting = inspect(&mut runner, &room).await;
            assert!(waiting.get("match").is_none());
            assert!(!waiting.to_string().contains("above_the_law"));
            runner.send("ready", agree.clone()).await;
            let game = inspect(&mut corp, &room).await["match"].clone();
            let north = corp.watch(&game).await;
            let south = runner.watch(&game).await;
            assert_eq!(north["opponentDecklist"], nightshift["cards"]);
            assert_eq!(south["opponentDecklist"], switchyard["cards"]);
            assert!(
                south["opponentDecklist"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .is_sorted()
            );
            assert!(!north.to_string().contains("Nightshift"));
            for (seat, other) in [(&north, "runner"), (&south, "corp")] {
                let rival = &seat["view"][other];
                assert!(
                    rival["hand"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|c| c.get("id").is_none())
                );
                assert!(rival.get("deckOrder").is_none());
                assert!(seat["view"].get("opponentDecklist").is_none());
            }
            for perspective in ["public", "corp", "runner", "omni"] {
                let spectator = viewer
                    .send(
                        "spectate",
                        json!({
                            "match":game, "perspective":perspective,
                            "watchKey":north["watchKey"], "fullKey":north["fullKey"],
                        }),
                    )
                    .await;
                assert!(spectator.get("opponentDecklist").is_none());
            }
            corp.play(&game, "concede").await;
            runner
                .reject(
                    "replay",
                    json!({"match":game,"perspective":"corp"}),
                    "shared",
                )
                .await;
            let tape = runner
                .send("replay", json!({"match":game,"perspective":"runner"}))
                .await;
            assert!(!tape.to_string().contains("opponentDecklist"));
            for p in [&mut corp, &mut runner] {
                let stamp = Socket::stamp(&p.watch(&game).await);
                p.send("rematch", stamp).await;
            }
            assert_eq!(inspect(&mut runner, &room).await["openDecklists"], true);
            runner.reject("ready", basic, "open decklists").await;
            let undertow = deck("undertow", Corp);
            register(&mut corp, &room, &undertow).await;
            for p in [&mut corp, &mut runner] {
                p.send("ready", agree.clone()).await;
            }
            let next = inspect(&mut runner, &room).await;
            assert_eq!(
                runner.watch(&next["match"]).await["opponentDecklist"],
                undertow["cards"]
            );
            assert_eq!(
                runner.watch(&game).await["opponentDecklist"],
                switchyard["cards"]
            );
        })
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn waiting_standard_rooms_revalidate_private_lists_on_both_ready_votes() {
    replicas(|db, left, _| {
        Box::pin(async move {
            let mut corp = left.member("North").await.socket().await;
            let mut runner = left.member("South").await.socket().await;
            let room = corp
                .send("room", json!({"format":"standard","side":"corp"}))
                .await;
            join(&mut runner, &room).await;
            let list = deck("switchyard", Corp);
            let mut banned = list.clone();
            banned["cards"]
                .as_object_mut()
                .unwrap()
                .remove("above_the_law")
                .unwrap();
            banned["cards"]["offworld_office"] = 1.into();
            corp.reject(
                "deck",
                json!({"room":room,"deck":banned}),
                "offworld office is banned",
            )
            .await;
            register(&mut runner, &room, &deck("nightshift", Runner)).await;
            db.execute("UPDATE native_rooms SET data=jsonb_set(data,'{seats,corp}',(data#>'{seats,corp}')||$1::jsonb) WHERE id=$2",
            &[&json!({"deck":banned,"ready":true}),&room.as_str().unwrap()]).await.unwrap();
            let vote = json!({"room":room,"ready":true});
            assert_eq!(
                runner.request("ready", vote.clone()).await["error"],
                "Your opponent needs to choose a legal deck again."
            );
            corp.reject("ready", vote, "offworld office is banned")
                .await;
            register(&mut corp, &room, &list).await;
            ready(&mut corp, &mut runner, &room).await;
        })
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn switching_sides_requires_agreement_and_never_hands_over_private_lists() {
    replicas(async |db, left, _| {
        let mut corp = left.member("North").await.socket().await;
        let mut runner = left.member("South").await.socket().await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[])
            .await
            .unwrap();
        let room = corp
            .send(
                "room",
                json!({"format":"standard","side":"corp","name":"Ignored"}),
            )
            .await;
        runner
            .send("join", json!({"room":room,"side":"runner","name":"South"}))
            .await;
        register(&mut corp, &room, &deck("switchyard", Corp)).await;
        register(&mut runner, &room, &deck("nightshift", Runner)).await;
        let game = ready(&mut corp, &mut runner, &room).await;
        corp.play(&game, "concede").await;
        let offer = merge(
            Socket::stamp(&corp.watch(&game).await),
            json!({"accept":false}),
        );
        let accept = merge(offer.clone(), json!({"accept":true}));
        corp.send("share", offer.clone()).await;
        corp.send("swapRematch", offer.clone()).await;
        let brief = runner.watch(&game).await["brief"].clone();
        assert_eq!(
            brief["opponent"],
            json!({"name":"North","account":true,"share":true,"rematch":true})
        );
        runner
            .reject(
                "replay",
                json!({"match":game,"perspective":"corp"}),
                "shared",
            )
            .await;
        assert_eq!(brief["swapSides"], true);
        corp.send(
            "dismissOffer",
            merge(offer.clone(), json!({"offer":"share","by":"corp"})),
        )
        .await;
        runner
            .reject("share", accept.clone(), "offer changed")
            .await;
        runner
            .reject("rematch", accept.clone(), "agree on sides")
            .await;
        let dismiss = merge(offer.clone(), json!({"offer":"swapRematch","by":"corp"}));
        runner.send("dismissOffer", dismiss).await;
        assert_eq!(corp.watch(&game).await["brief"]["rematch"], false);
        runner
            .reject("swapRematch", accept.clone(), "offer changed")
            .await;
        runner.send("swapRematch", offer.clone()).await;
        corp.send("swapRematch", accept.clone()).await;
        let next = inspect(&mut corp, &room).await;
        assert_eq!(next["side"], "runner");
        assert!(next.get("match").is_none());
        assert!(next.get("deck").is_none());
        assert!(inspect(&mut runner, &room).await.get("deck").is_none());
        for side in ["corp", "runner"] {
            assert_ne!(next["seats"][side]["ready"], true);
        }
        corp.reject("chat", json!({"match":game,"text":"old game"}), "rematch")
            .await;
        corp.reject(
            "dismissOffer",
            merge(offer.clone(), json!({"offer":"swapRematch","by":"runner"})),
            "",
        )
        .await;
        corp.reject("replay", json!({"match":game,"perspective":"runner"}), "")
            .await;
        runner.send("share", offer.clone()).await;
        corp.send("share", accept).await;
        runner
            .reject(
                "dismissOffer",
                merge(offer, json!({"offer":"share","by":"runner"})),
                "",
            )
            .await;
        assert_eq!(corp.watch(&game).await["brief"]["shared"], true);
    })
    .await
}
