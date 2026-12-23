//! Administrator capabilities are checked on every use, including receipt
//! hits and unsolicited updates from another server.
use super::*;
use crate::native::{
    rooms::deck::opponent,
    testdb::{Socket, clustered, replicas},
};
use serde_json::Value;
use tokio_postgres::Client;
use trace7_command::Side;

async fn elevate(db: &Client, name: &str) {
    assert_eq!(
        db.execute(
            "INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username=$1",
            &[&name]
        )
        .await
        .unwrap(),
        1
    );
}
async fn revoke(db: &Client) {
    assert_eq!(
        db.execute("DELETE FROM admin_accounts", &[]).await.unwrap(),
        1
    );
}

fn full(board: &Value) {
    assert_eq!(board["perspective"], "omni");
    for side in ["corp", "runner"] {
        let hand = board["view"][side]["hand"].as_array().unwrap();
        assert!(!hand.is_empty() && hand.iter().all(|card| card["id"].is_string()));
        assert!(
            !board["view"][side]["deckOrder"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
    assert_eq!(board["view"]["actions"], json!([]));
    assert_eq!(board["undo"], false);
    for private in [
        "chat",
        "allowSpectatorChat",
        "fullKey",
        "watchKey",
        "spectatorNames",
        "canCloseViewing",
    ] {
        assert!(
            !board.as_object().unwrap().contains_key(private),
            "{private}"
        );
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn forged_fields_and_cached_report_receipts_cannot_grant_admin_access() {
    replicas(async |db,left,right|{
        let guest=left.guest("guest-browser");
        let author=left.peer("Author").await;
        let reader=right.peer("Reader").await;
        let report=author.send("reportBug",json!({"page":"home","description":"private note","width":320,"height":568})).await;
        let forged=json!({"section":"reports","page":0,"query":"","report":report,"match":"hidden","revision":0,
          "branch":0,"role":"admin","admin":true,"silent":true,"perspective":"omni"});
        for op in ["adminDirectory","adminCloseReport","adminSpectate","adminLog","adminReplay"] {
            guest.reject(op,forged.clone(),"Sign in").await;
            reader.reject(op,forged.clone(),"Admin access required").await;
        }
        elevate(&db,"Reader").await;
        let other=left.resume(&reader);
        let inbox=reader.send("adminDirectory",json!({"section":"reports","page":0,"query":""})).await;
        assert_eq!(inbox["reports"][0]["description"],"private note");
        let request=json!({"report":report});
        let closed=reader.request("adminCloseReport",request.clone(),"close-once").await.unwrap();
        assert!(closed.as_i64().unwrap()>0);
        assert_eq!(other.request("adminCloseReport",request.clone(),"close-once").await.unwrap(),closed);
        revoke(&db).await;
        for reader in [&reader,&other] {
            reader.reject_id("adminCloseReport",request.clone(),"close-once","Admin access required").await;
        }
        let at:i64=db.query_one("SELECT floor(extract(epoch FROM resolved_at)*1000)::bigint FROM bug_reports",&[]).await.unwrap().get(0);
        assert_eq!(closed,at);
    }).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_private_observer_loses_the_next_cross_replica_push_on_demotion() {
    clustered(async |db, left, right| {
        let mut corp = left.member("North").await.socket().await;
        let mut runner = left.member("South").await.socket().await;
        let mut admin = right.member("Inspector").await.socket().await;
        let (room, id) = corp.deal(&mut runner, false).await;
        corp.send("chat", json!({"match":id,"text":"Ready?"})).await;
        let before = corp.watch(&id).await;
        // Observe the admin subscription only, after the ordinary room joins.
        runner.watch(&id).await;
        corp.clear_pending();
        runner.clear_pending();
        elevate(&db, "Inspector").await;
        let listed = admin
            .send(
                "adminDirectory",
                json!({"section":"live","page":0,"query":id}),
            )
            .await;
        let game = &listed["games"][0];
        assert_eq!(game["online"], 2);
        let inspected = corp.send("inspect", json!({"room":room})).await;
        assert_eq!(
            game["lastActiveAt"].as_i64().unwrap() / 60_000 * 60_000,
            inspected["lastActiveAt"]
        );
        admin
            .reject(
                "spectate",
                json!({"match":id,"perspective":"omni","admin":true}),
                "unavailable",
            )
            .await;
        admin
            .reject("adminLog", Socket::stamp(&before), "live board")
            .await;
        let board = admin.send("adminSpectate", json!({"match":id})).await;
        full(&board);
        assert_eq!(board["brief"]["revision"], before["brief"]["revision"]);
        assert_eq!(
            admin.send("adminLog", Socket::stamp(&board)).await,
            crate::native::matches::spectator::render_log(&board["view"])
        );
        let mut forged = Socket::stamp(&board);
        forged["key"] = "concede".into();
        forged["text"] = "test".into();
        forged["scope"] = "all".into();
        for op in ["watch", "move", "chat", "spectatorChat", "closeViewing"] {
            admin.reject(op, forged.clone(), "unavailable").await;
        }
        assert_eq!(corp.watch(&id).await, before);
        assert!(
            runner
                .send("inspect", json!({"room":room}))
                .await
                .get("spectatorCount")
                .is_none()
        );
        corp.play(&id, "keep").await;
        let first = admin.next(|f| f.get("adminBoard").is_some()).await;
        full(&first["adminBoard"]);
        assert_eq!(first["adminBoard"]["brief"]["revision"], 1);
        revoke(&db).await;
        runner.play(&id, "keep").await;
        admin.next(|f| f["role"] == "player").await;
        admin
            .reject("adminLog", Socket::stamp(&board), "admin access required")
            .await;
        assert!(
            admin
                .pending()
                .iter()
                .all(|f| f.get("adminBoard").is_none() && f.get("snapshot").is_none())
        );
        assert_eq!(corp.watch(&id).await["brief"]["revision"], 2);
        for seat in [&corp, &runner] {
            assert!(
                seat.pending()
                    .iter()
                    .all(|f| f.get("spectatorEvent").is_none())
            );
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_an_ordinary_invite_viewer_is_announced_and_unfollow_stops_admin_updates() {
    replicas(async |db, node, _| {
        let mut corp = node.peer("Host").await.socket().await;
        let mut runner = node.peer("Player").await.socket().await;
        let mut admin = node.peer("Staff").await.socket().await;
        let mut viewer = node.peer("Fan").await.socket().await;
        let (room, id) = corp.deal(&mut runner, true).await;
        elevate(&db, "Staff").await;
        let board = admin.send("adminSpectate", json!({"match":id})).await;
        full(&board);
        let watch = corp.watch(&id).await;
        // Only watch the subsequent viewer join, not either player's seating.
        runner.watch(&id).await;
        corp.clear_pending();
        runner.clear_pending();
        let public = viewer
            .send(
                "spectate",
                json!({"match":id,"watchKey":watch["watchKey"],"silent":true,"admin":true}),
            )
            .await;
        assert_eq!(public["perspective"], "public");
        for side in ["corp", "runner"] {
            assert!(
                public["view"][side]["hand"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|card| card.get("id").is_none())
            );
        }
        for seat in [&mut corp, &mut runner] {
            let event = seat.next(|f| f.get("spectatorEvent").is_some()).await;
            assert_eq!(event["spectatorEvent"]["name"], "Fan");
            assert_eq!(event["spectatorEvent"]["joined"], true);
        }
        assert_eq!(corp.watch(&id).await["spectatorNames"], json!(["Fan"]));
        assert_eq!(
            runner.send("inspect", json!({"room":room})).await["spectatorCount"],
            1
        );
        admin
            .reject(
                "spectatorChat",
                json!({"match":id,"text":"Hello"}),
                "unavailable",
            )
            .await;
        admin.send("unfollow", json!({"match":id})).await;
        admin
            .reject("adminLog", Socket::stamp(&board), "live board")
            .await;
        corp.play(&id, "keep").await;
        viewer.send("unfollow", json!({"match":id})).await;
        for seat in [&mut corp, &mut runner] {
            let event = seat.next(|f| f.get("spectatorEvent").is_some()).await;
            assert_eq!(event["spectatorEvent"]["name"], "Fan");
            assert_eq!(event["spectatorEvent"]["joined"], false);
        }
        admin
            .reject("adminLog", Socket::stamp(&board), "live board")
            .await;
        assert!(
            admin
                .pending()
                .iter()
                .all(|f| f.get("adminBoard").is_none() && f.get("spectatorEvent").is_none())
        );
        assert!(runner.watch(&id).await.get("spectatorNames").is_none());
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_failed_admin_read_aborts_the_entire_board_publication() {
    replicas(async |db, node, _| {
        let mut corp = node.peer("Host").await.socket().await;
        let mut runner = node.peer("Player").await.socket().await;
        let mut admin = node.peer("Staff").await.socket().await;
        let (_, id) = corp.deal(&mut runner, false).await;
        elevate(&db, "Staff").await;
        full(&admin.send("adminSpectate", json!({"match":id})).await);
        // Each socket's replies form a barrier after the opening pushes.
        let opening = corp.watch(&id).await;
        runner.watch(&id).await;
        for peer in [&mut corp, &mut runner, &mut admin] {
            peer.clear_pending();
        }
        db.batch_execute("ALTER TABLE admin_accounts RENAME TO unavailable_roles")
            .await
            .unwrap();
        assert_eq!(corp.answer(&opening, "keep").await, 1);
        for peer in [&mut corp, &mut runner, &mut admin] {
            let closed = peer.next(|f| f.get("close").is_some()).await;
            assert_eq!(closed["close"], 1012);
            assert!(
                peer.pending()
                    .iter()
                    .all(|f| f.get("snapshot").is_none() && f.get("adminBoard").is_none())
            );
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_guest_solo_game_has_no_presence_lease_and_never_becomes_the_observers_game() {
    replicas(async |db, node, _| {
        let mut guest = node.guest(&"a".repeat(64)).socket().await;
        let mut admin = node.peer("Observer").await.socket().await;
        let deck = opponent(&json!("starter-corp"), Side::Corp).unwrap();
        let id = guest
            .send(
                "solo",
                json!({"side":"corp","level":0,"deck":deck,"enemy":"starter-runner"}),
            )
            .await;
        elevate(&db, "Observer").await;
        let listed = admin
            .send(
                "adminDirectory",
                json!({"section":"live","page":0,"query":id}),
            )
            .await;
        let game = &listed["games"][0];
        assert!(game.get("online").is_none());
        assert!(game["lastActiveAt"].as_u64().unwrap() >= game["at"].as_u64().unwrap());
        full(&admin.send("adminSpectate", json!({"match":id})).await);
        guest.play(&id, "concede").await;
        let finished = admin
            .next(|f| f["adminBoard"]["brief"]["winner"].is_string())
            .await;
        assert_eq!(finished["adminBoard"]["brief"]["winner"], "runner");
        admin
            .reject("adminSpectate", json!({"match":id}), "ended")
            .await;
        assert_eq!(
            admin.send("adminReplay", json!({"match":id})).await["perspective"],
            "omni"
        );
        let history = admin
            .send("matchHistory", json!({"query":"","page":0,"status":0}))
            .await;
        assert_eq!(history["games"], json!([]));
        assert!(admin.snapshots().next().is_none());
    })
    .await;
}
