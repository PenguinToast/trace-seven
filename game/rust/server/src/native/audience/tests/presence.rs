//! Observe actual subscription and directory pushes. A second watch or
//! inspect could mask a lost notification between replicas.
use crate::native::testdb::{Socket, clustered};
use serde_json::{Value, json};
use tokio::time::{Duration, timeout};

async fn follow(p: &mut Socket, id: &Value, watch: bool) {
    p.send("followSpectators", json!({"room":id,"watch":watch}))
        .await;
}

// The greeting precedes the first directory read. If the initial lobby
// already contains the room, the server suppresses an unchanged update.
// Start with an empty lobby so count() must observe the subsequent push.
async fn empty_lobby(peer: &mut Socket) {
    let first = peer.next(|v| v["lobby"].is_object()).await;
    assert_eq!(first["lobby"]["rooms"], json!([]));
}

async fn count(p: &mut Socket, n: usize, live: bool, seated: bool) -> Value {
    // Directory pushes replace one another. Consume them in order so a later
    // return to the same count cannot match a skipped, older roster. Leave
    // individual seat and spectator events queued for their own assertions.
    timeout(Duration::from_secs(5), async {
        loop {
            let mut push = p.next(|f| f["rooms"].is_array()).await;
            let listing = &push["rooms"][0];
            if listing["id"].is_string()
                && listing["side"].is_string() == seated
                && (listing["status"] == "playing") == live
                && listing["spectatorCount"].as_u64().unwrap_or(0) == n as u64
            {
                return push["rooms"][0].take();
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("missing roster: count={n}, live={live}, seated={seated}"))
}
fn names(list: &Value, expected: &[&str]) {
    let mut actual: Vec<_> = list["spectatorNames"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| v.as_str().unwrap())
        .collect();
    actual.sort_unstable();
    assert_eq!(actual, expected);
}

async fn roster(
    seats: &mut [&mut Socket],
    outsider: &mut Socket,
    expected: &[&str],
    live: bool,
) -> Value {
    for p in seats {
        names(&count(p, expected.len(), live, true).await, expected);
    }
    let row = count(outsider, expected.len(), live, false).await;
    assert!(row.get("spectatorNames").is_none());
    for name in expected {
        assert!(!row.to_string().contains(&json!(name).to_string()));
    }
    row
}

async fn event(
    p: &mut Socket,
    player: &str,
    side: Option<&str>,
    joined: bool,
    id: &Value,
    live: bool,
) {
    let next = p
        .next(|v| {
            let e = &v["spectatorEvent"];
            e["name"] == player && e["match"].is_string() == live
        })
        .await["spectatorEvent"]
        .take();
    assert_eq!(next["side"], json!(side), "{next}");
    assert_eq!(next["joined"], joined, "{next}");
    assert_eq!(next[if live { "match" } else { "room" }], *id);
    assert!(next["at"].as_i64().is_some_and(|t| t > 0));
}

async fn no_events(p: &mut Socket, name: Option<&str>, game: Option<&Value>) {
    p.send("roomDefaults", json!({})).await;
    for v in p.pending() {
        if let Some(e) = v.get("spectatorEvent") {
            assert!(
                !name.is_none_or(|n| e["name"] == n) || !game.is_none_or(|g| e["match"] == *g),
                "extra event {e}"
            );
        }
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn tabs_seat_changes_and_deal_preserve_one_watcher_per_account() {
    clustered(|_, left, right| {
        Box::pin(async move {
            let mut host = left.member("Host").await.socket().await;
            let mut player = right.member("Player").await.socket().await;
            let watcher = right.member("Watcher").await;
            let mut viewer = watcher.socket().await;
            let mut duplicate = left.resume(&watcher).socket().await;
            let mut outsider = right.member("Bystander").await.socket().await;
            empty_lobby(&mut host).await;
            empty_lobby(&mut outsider).await;
            let id = host
                .send(
                    "room",
                    json!({"format":"starter","side":"corp","private":false}),
                )
                .await;
            roster(&mut [&mut host], &mut outsider, &[], false).await;
            follow(&mut viewer, &id, true).await;
            roster(&mut [&mut host], &mut outsider, &["Watcher"], false).await;
            follow(&mut duplicate, &id, true).await;
            follow(&mut viewer, &id, false).await;
            follow(&mut player, &id, true).await;
            roster(
                &mut [&mut host],
                &mut outsider,
                &["Player", "Watcher"],
                false,
            )
            .await;
            assert!(
                outsider
                    .send("inspect", json!({"room":id}))
                    .await
                    .get("spectatorNames")
                    .is_none()
            );
            let join = json!({"room":id,"side":"runner"});
            player.send("join", join.clone()).await;
            roster(
                &mut [&mut host, &mut player],
                &mut outsider,
                &["Watcher"],
                false,
            )
            .await;
            event(&mut duplicate, "Player", None, true, &id, false).await;
            event(&mut duplicate, "Player", Some("runner"), true, &id, false).await;
            player.send("leave", json!({"room":id})).await;
            event(&mut duplicate, "Player", Some("runner"), false, &id, false).await;
            no_events(&mut duplicate, Some("Player"), None).await;
            player.send("join", join).await;
            follow(&mut duplicate, &id, false).await;
            roster(&mut [&mut host, &mut player], &mut outsider, &[], false).await;
            follow(&mut viewer, &id, true).await;
            roster(
                &mut [&mut host, &mut player],
                &mut outsider,
                &["Watcher"],
                false,
            )
            .await;
            for p in [&mut host, &mut player] {
                p.send("ready", json!({"room":id,"ready":true,"spectators":true}))
                    .await;
            }
            let game = viewer
                .next(|v| v["spectatorRoom"]["match"].is_string())
                .await["spectatorRoom"]["match"]
                .take();
            roster(&mut [&mut host, &mut player], &mut outsider, &[], true).await;
            let table = json!({"match":game});
            assert!(
                viewer
                    .send("spectate", table.clone())
                    .await
                    .get("spectatorNames")
                    .is_none()
            );
            roster(
                &mut [&mut host, &mut player],
                &mut outsider,
                &["Watcher"],
                true,
            )
            .await;
            let mut friend = left.member("Friend").await.socket().await;
            assert!(
                friend
                    .send("spectate", table.clone())
                    .await
                    .get("spectatorNames")
                    .is_none()
            );
            roster(
                &mut [&mut host, &mut player],
                &mut outsider,
                &["Friend", "Watcher"],
                true,
            )
            .await;
            friend.send("unfollow", table.clone()).await;
            // Observe Friend's departure everywhere before Watcher leaves.
            // The same singleton appears again after the next subscription.
            roster(
                &mut [&mut host, &mut player],
                &mut outsider,
                &["Watcher"],
                true,
            )
            .await;
            for joined in [true, false] {
                event(&mut viewer, "Friend", None, joined, &game, true).await;
            }
            no_events(&mut viewer, None, Some(&game)).await;
            viewer.send("unfollow", table.clone()).await;
            roster(&mut [&mut host, &mut player], &mut outsider, &[], true).await;
            for joined in [true, false, true] {
                event(&mut host, "Watcher", None, joined, &id, false).await;
            }
            for joined in [true, false] {
                event(&mut host, "Watcher", None, joined, &game, true).await;
            }
            viewer.send("spectate", table).await;
            roster(
                &mut [&mut host, &mut player],
                &mut outsider,
                &["Watcher"],
                true,
            )
            .await;
            event(&mut host, "Watcher", None, true, &game, true).await;
            drop(viewer);
            roster(&mut [&mut host, &mut player], &mut outsider, &[], true).await;
            event(&mut host, "Watcher", None, false, &game, true).await;
            no_events(&mut host, Some("Watcher"), None).await;
            no_events(&mut outsider, None, None).await;
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_delayed_replica_observes_seat_changes_once_with_or_without_a_second_tab() {
    for duplicate in [false, true] {
        clustered(move |mut db, left, right| Box::pin(async move {
            let mut host = left.member("Host").await.socket().await;
            let user = right.member("Player").await;
            let mut player = user.socket().await;
            empty_lobby(&mut host).await;
            let id = host
                .send(
                    "room",
                    json!({"format":"starter","side":"corp","private":false}),
                )
                .await;
            names(&count(&mut host, 0, false, true).await, &[]);
            follow(&mut player, &id, true).await;
            names(&count(&mut host, 1, false, true).await, &["Player"]);
            event(&mut host, "Player", None, true, &id, false).await;
            let mut tab = if duplicate {
                let mut tab = left.resume(&user).socket().await;
                follow(&mut tab, &id, true).await;
                Some(tab)
            } else {
                None
            };
            let tx = db.transaction().await.unwrap();
            tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':receipts:' || owner,0)) FROM accounts WHERE username='Host'",&[]).await.unwrap();
            let key = host.enqueue("ready", json!({"room":id,"ready":true,"spectators":true}));
            timeout(Duration::from_secs(5),async{
                        loop {
                            if tx.query_opt("SELECT 1 FROM pg_locks WHERE NOT granted AND pg_backend_pid()=ANY(pg_blocking_pids(pid)) LIMIT 1",&[]).await.unwrap().is_some(){ break; }
                            tokio::time::sleep(Duration::from_millis(10)).await;
                        }
                    }).await.expect("host never reached receipt lock");
            player
                .send("join", json!({"room":id,"side":"runner"}))
                .await;
            player.send("leave", json!({"room":id})).await;
            tx.rollback().await.unwrap();
            let done = host.next(|f| f["id"] == key).await;
            assert!(done["error"].is_null(), "{done}");
            for joined in [true, false] {
                event(&mut host, "Player", Some("runner"), joined, &id, false).await;
            }
            if let Some(tab) = tab.as_mut() {
                tab.next(|f| f["spectatorRoom"]["closed"] == true).await;
            }
            names(&count(&mut host, 0, false, true).await, &[]);
            follow(&mut player, &id, true).await;
            names(&count(&mut host, 1, false, true).await, &["Player"]);
            follow(&mut player, &id, false).await;
            names(&count(&mut host, 0, false, true).await, &[]);
            for joined in [true, false] {
                event(&mut host, "Player", None, joined, &id, false).await;
            }
            no_events(&mut host, Some("Player"), None).await;
        })).await;
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn private_alias_and_invitation_share_membership_without_exposing_names_or_raw_invitation() {
    clustered(|_, left, right| {
        Box::pin(async move {
            let mut host = left.member("Host").await.socket().await;
            let mut outside = left.member("Visitor").await.socket().await;
            let pilot = right.member("Pilot").await;
            let mut watcher = pilot.socket().await;
            let mut duplicate = left.resume(&pilot).socket().await;
            let mut fan = right.member("Fan").await.socket().await;
            empty_lobby(&mut outside).await;
            let room = host
                .send(
                    "room",
                    json!({
                        "format": "starter",
                        "side": "corp",
                        "private": true,
                        "spectators": true,
                        "publicSpectators": true
                    }),
                )
                .await;
            let alias = count(&mut outside, 0, false, false).await["id"].take();
            assert_ne!(alias, room);
            follow(&mut watcher, &alias, true).await;
            follow(&mut duplicate, &room, true).await;
            roster(&mut [&mut host], &mut outside, &["Pilot"], false).await;
            follow(&mut fan, &alias, true).await;
            roster(&mut [&mut host], &mut outside, &["Fan", "Pilot"], false).await;
            event(&mut watcher, "Fan", None, true, &alias, false).await;
            drop(duplicate);
            follow(&mut fan, &alias, false).await;
            let listing = roster(&mut [&mut host], &mut outside, &["Pilot"], false).await;
            event(&mut watcher, "Fan", None, false, &alias, false).await;
            no_events(&mut watcher, None, None).await;
            let raw = room.as_str().unwrap();
            assert!(!listing.to_string().contains(raw));
            assert!(
                !watcher
                    .pending()
                    .iter()
                    .any(|v| v.to_string().contains(raw))
            );
            drop(watcher);
            roster(&mut [&mut host], &mut outside, &[], false).await;
            for joined in [true, false] {
                event(&mut host, "Pilot", None, joined, &room, false).await;
            }
            no_events(&mut host, Some("Pilot"), None).await;
            no_events(&mut outside, None, None).await;
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_seats_receive_the_live_roster_across_full_info_and_public_revocations() {
    clustered(|_, left, right| Box::pin(async move {
        let mut c = left.member("North").await.socket().await;
        let mut r = right.member("South").await.socket().await;
        let mut outside = left.member("Outside").await.socket().await;
        let audience = right.member("Audience").await;
        let mut viewer = audience.socket().await;
        let mut duplicate = left.resume(&audience).socket().await;
        let mut coach = right.member("Coach").await.socket().await;
        empty_lobby(&mut outside).await;
        let room = c.send("room", json!({
            "side": "corp",
            "format": "starter",
            "private": true,
            "spectators": true,
            "allowSpectatorChat": false,
            "fullInfo": true
        })).await;
        r.send("join", json!({"room":room,"side":"runner"})).await;
        follow(&mut viewer, &room, true).await;
        roster(&mut [&mut c, &mut r], &mut outside, &["Audience"], false).await;
        for p in [&mut c, &mut r] {
            p.send("ready",json!({"room":room,"ready":true,"private":true,"spectators":true,"allowSpectatorChat":false,"fullInfo":true})).await;
        }
        let feed = viewer
            .next(|v| v["spectatorRoom"]["match"].is_string())
            .await["spectatorRoom"]
            .take();
        let id = &feed["match"];
        assert!(feed["watchKey"].is_string());
        roster(&mut [&mut c, &mut r], &mut outside, &[], true).await;
        let full = c.watch(id).await["fullKey"].take();
        assert!(full.is_string());
        assert!(outside.request("spectate", json!({"match":id})).await["error"].is_string());
        viewer
            .send("spectate", json!({"match":id,"watchKey":feed["watchKey"]}))
            .await;
        roster(&mut [&mut c, &mut r], &mut outside, &["Audience"], true).await;
        for perspective in ["omni", "corp", "runner"] {
            let snap = duplicate
                .send(
                    "spectate",
                    json!({"match":id,"fullKey":full,"perspective":perspective}),
                )
                .await;
            assert!(snap.get("spectatorNames").is_none());
        }
        let snap = coach
            .send(
                "spectate",
                json!({"match":id,"fullKey":full,"perspective":"omni"}),
            )
            .await;
        assert!(snap.get("spectatorNames").is_none());
        let row = roster(
            &mut [&mut c, &mut r],
            &mut outside,
            &["Audience", "Coach"],
            true,
        )
        .await;
        assert!(row.get("match").is_none());
        assert!(
            outside
                .send("inspect", json!({"room":room}))
                .await
                .get("spectatorNames")
                .is_none()
        );
        names(&c.watch(id).await, &["Audience", "Coach"]);
        c.play(id, "keep").await;
        for p in [&mut c, &mut r] {
            names(
                &p.revision(id.as_str().unwrap(), 1).await,
                &["Audience", "Coach"],
            );
        }
        for p in [&mut viewer, &mut coach] {
            let board = p.revision(id.as_str().unwrap(), 1).await;
            assert!(board.get("spectatorNames").is_none() && board.get("chat").is_none());
        }
        c.send("closeViewing", json!({"match":id,"scope":"full"}))
            .await;
        for p in [&mut duplicate, &mut coach] {
            p.next(|v| v["viewingClosed"] == *id).await;
        }
        roster(&mut [&mut c, &mut r], &mut outside, &["Audience"], true).await;
        r.send("closeViewing", json!({"match":id,"scope":"all"}))
            .await;
        viewer.next(|v| v["viewingClosed"] == *id).await;
        roster(&mut [&mut c, &mut r], &mut outside, &[], true).await;
        for p in [&mut c, &mut r] {
            for (name, joined) in [
                ("Audience", true),
                ("Coach", true),
                ("Coach", false),
                ("Audience", false),
            ] {
                let e = p.next(|v| v["spectatorEvent"]["match"] == *id).await["spectatorEvent"].take();
                assert_eq!(e["name"], name);
                assert_eq!(e["joined"], joined);
            }
            names(&p.watch(id).await, &[]);
            no_events(p, None, Some(id)).await;
        }
        for p in [&mut viewer, &mut duplicate, &mut coach, &mut outside] {
            no_events(p, None, Some(id)).await;
        }
    })).await;
}
