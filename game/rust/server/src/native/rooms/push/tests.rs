//! Queue real Postgres jobs without running an external worker. The callback
//! sees only the validated device and the plaintext intended for its owner.
use super::*;
use crate::native::testdb::{self, Node, Peer, Socket};
use std::future::ready;

async fn deployment<F: Future<Output = ()> + Send + 'static>(
    run: impl FnOnce(Client, Node, Node) -> F + Send + 'static,
) {
    testdb::clustered(move |db, left, right| async move {
        db.batch_execute("ALTER TABLE join_push_deliveries ALTER due SET DEFAULT 'infinity'")
            .await
            .unwrap();
        KEY.get_or_init(|| wire::Identity::load(&B64.encode([2; 32])).unwrap());
        testdb::HOSTED.scope(true, run(db, left, right)).await;
    })
    .await;
}
fn device(seed: u8) -> Value {
    let public = wire::Identity::load(&B64.encode([seed; 32]))
        .unwrap()
        .public;
    json!({"endpoint":"https://fcm.googleapis.com/fcm/send/example-token",
           "keys":{"p256dh":public,"auth":B64.encode([seed;16])}})
}
fn registration(peer: &Peer) -> Value {
    json!({"accountId":account::storage_id(&peer.identity.owner),"subscription":device(1)})
}
fn enable(peer: &Peer) -> Value {
    let mut body = registration(peer);
    body["enabled"] = true.into();
    body
}
async fn count(db: &Client, table: &str) -> usize {
    db.query(&format!("SELECT FROM {table}"), &[])
        .await
        .unwrap()
        .len()
}
async fn deliver(db: &Client, status: u16) -> Vec<(Value, Value)> {
    db.execute(
        "UPDATE join_push_deliveries SET due=now() WHERE due='infinity'",
        &[],
    )
    .await
    .unwrap();
    let mut sent = Vec::new();
    while worker::deliver_with(db, |device, payload| {
        sent.push((device.subscription(), payload));
        ready(Some(status))
    })
    .await
    .unwrap()
    {}
    sent
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn same_device_opt_in_requires_both_credentials_and_live_authority_on_duplicate_requests() {
    deployment(|mut db, left, right| async move {
        let host = left.member("Alice").await;
        let other = right.member("Betty").await;
        let alice = registration(&host);
        let betty = registration(&other);
        let first = host
            .request("setJoinPush", enable(&host), "enable")
            .await
            .unwrap();
        assert_eq!(first["enabled"], true);
        let tab = right.resume(&host);
        assert_eq!(tab.send("joinPushStatus", alice.clone()).await, first);
        let mut lost = first.clone();
        lost["enabled"] = false.into();
        lost["stale"] = true.into();
        assert_eq!(
            tab.send("joinPushStatus", json!({"accountId":alice["accountId"]}))
                .await,
            lost
        );
        let mut changed = alice.clone();
        changed["subscription"] = device(3);
        assert_eq!(tab.send("joinPushStatus", changed).await, lost);
        let mut forged = alice.clone();
        forged["owner"] = host.identity.owner.clone().into();
        other
            .reject("joinPushStatus", forged, "Your session changed")
            .await;
        let mut missing = alice.clone();
        missing["subscription"] = Value::Null;
        tab.reject("joinPushStatus", missing, "Invalid request")
            .await;
        assert_eq!(
            other.send("joinPushStatus", betty.clone()).await["stale"],
            false
        );
        other
            .reject("setJoinPush", enable(&host), "Your session changed")
            .await;
        let mut bad = enable(&other);
        bad["enabled"] = "true".into();
        assert!(other.request("setJoinPush", bad, "invalid").await.is_err());
        let mut expired = enable(&other);
        expired["subscription"]["expirationTime"] = 1.into();
        assert!(
            other
                .request("setJoinPush", expired, "expired")
                .await
                .is_err()
        );
        let mut changed = enable(&other);
        changed["subscription"] = device(3);
        other.send("setJoinPush", changed).await;
        assert_eq!(host.send("joinPushStatus", alice.clone()).await, first);
        other.send("setJoinPush", enable(&other)).await;
        assert_eq!(
            tab.request("setJoinPush", enable(&host), "enable")
                .await
                .unwrap()["enabled"],
            false
        );
        let mut disable = alice;
        disable["enabled"] = false.into();
        host.send("setJoinPush", disable).await;
        assert_eq!(other.send("joinPushStatus", betty).await, first);
        account::logout(&mut db, &other.identity).await;
        assert_eq!(count(&db, "join_push_devices").await, 0);
    })
    .await;
}

async fn room(socket: &mut Socket, private: bool) -> Value {
    socket
        .send(
            "room",
            json!({"side":"runner","format":"starter","private":private}),
        )
        .await
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn offline_join_delivers_one_localized_alert_with_only_a_personal_room_token() {
    deployment(|db, left, right| async move {
        let alice = left.member("Host").await;
        let bob = right.member("Other").await;
        let mut host = alice.socket().await;
        let mut other = bob.socket().await;
        let id = room(&mut host, false).await;
        let private = room(&mut host, true).await;
        let mut opt = enable(&alice);
        opt["locale"] = "fr".into();
        host.send("setJoinPush", opt).await;
        let inspect = json!({"room":id});
        let active = host.send("inspect", inspect.clone()).await;
        let token = active["joinKey"].as_str().unwrap();
        assert_eq!(token.len(), 64);
        assert!(
            token
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert!(active["seats"]["runner"].get("mobile").is_none());
        assert_ne!(
            host.send("inspect", json!({"room":private})).await["joinKey"],
            token
        );
        drop(host);
        let event = other
            .next(|v| {
                v["rooms"].as_array().is_some_and(|rooms| {
                    rooms
                        .iter()
                        .any(|r| r["id"] == id && r["seats"]["runner"]["online"] == false)
                })
            })
            .await;
        let directory = event["rooms"].as_array().unwrap();
        assert_eq!(
            directory.iter().find(|r| r["id"] == id).unwrap()["seats"]["runner"]["mobile"],
            true
        );
        assert_eq!(
            directory.iter().find(|r| r["private"] == true).unwrap()["seats"],
            json!({})
        );
        assert!(directory.iter().all(|r| r.get("joinKey").is_none()));
        assert_eq!(
            other.send("inspect", inspect.clone()).await["seats"]["runner"]["mobile"],
            true
        );
        assert!(
            other
                .request("join", json!({"room":id,"side":"runner"}))
                .await["error"]
                .is_string()
        );
        assert_eq!(count(&db, "join_push_deliveries").await, 0);
        let join = json!({"room":id,"side":"corp"});
        let first = other.request_id("join", join.clone(), "take-seat").await;
        assert!(first.get("error").is_none(), "{first}");
        let joined = other.send("inspect", inspect.clone()).await;
        assert_ne!(joined["joinKey"], token);
        assert_eq!(joined["seats"]["runner"]["mobile"], true);
        let sent = deliver(&db, 201).await;
        assert_eq!(sent.len(), 1);
        let (subscription, payload) = &sent[0];
        assert_eq!(subscription, &device(1));
        assert_eq!(payload.as_object().unwrap().len(), 2);
        assert_eq!(payload["token"], token);
        assert!(payload["body"].as_str().unwrap().contains("adversaire"));
        assert!(!payload.to_string().contains(id.as_str().unwrap()));
        let mut tab = left.resume(&bob).socket().await;
        assert_eq!(
            tab.request_id("join", join.clone(), "take-seat").await,
            first
        );
        tab.send("leave", inspect.clone()).await;
        other.send("join", join).await;
        let jobs = db
            .query(
                "SELECT due IS NULL, attempts FROM join_push_deliveries",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].get::<_, bool>(0));
        assert_eq!(jobs[0].get::<_, i32>(1), 1);
        let mut back = right.resume(&alice).socket().await;
        for p in [&mut back, &mut other] {
            p.send("ready", json!({"room":id,"ready":true,"spectators":true}))
                .await;
        }
        let playing = back.send("inspect", inspect).await;
        assert!(playing["match"].is_string());
        assert_eq!(playing["joinKey"], token);
    })
    .await;
}

async fn joined(host: &Peer, rival: &Peer) -> Value {
    let id = host
        .send("room", json!({"side":"runner","format":"starter"}))
        .await;
    rival.send("join", json!({"side":"corp","room":id})).await;
    id
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn jobs_recheck_seats_and_expiry_and_stop_on_opt_out_or_provider_revocation() {
    deployment(|db, left, right| async move {
        let host = left.member("Host").await;
        let rival = right.member("Rival").await;
        host.send("setJoinPush", enable(&host)).await;
        let first = joined(&host, &rival).await;
        rival.send("leave", json!({"room":first})).await;
        assert!(deliver(&db, 201).await.is_empty());
        let room = joined(&host, &rival).await;
        db.execute("UPDATE join_push_devices SET expires=now()", &[])
            .await
            .unwrap();
        let view = rival.send("inspect", json!({"room":room})).await;
        assert!(view["seats"]["runner"].get("mobile").is_none());
        assert!(deliver(&db, 201).await.is_empty());
        host.send(
            "setJoinPush",
            json!({"accountId":registration(&host)["accountId"],"enabled":false}),
        )
        .await;
        assert_eq!(count(&db, "join_push_deliveries").await, 0);
        host.send("setJoinPush", enable(&host)).await;
        joined(&host, &rival).await;
        assert_eq!(deliver(&db, 410).await.len(), 1);
        assert_eq!(count(&db, "join_push_devices").await, 0);
    })
    .await;
}
