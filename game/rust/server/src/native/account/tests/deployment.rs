use super::{browser::*, *};
use crate::native::{
    matches,
    testdb::{Socket, clustered, replicas},
};
use tokio_postgres::Client;
async fn count(db: &Client, table: &str) -> i64 {
    db.query_one(&format!("SELECT count(*) FROM {table}"), &[])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn bogus_sessions_cannot_allocate_rename_limits_or_exhaust_the_guest_pool() {
    replicas(|db, mut left, right| {
        Box::pin(async move {
            std::sync::Arc::get_mut(&mut left.0).unwrap().public = true;
            let a = public_site(&left);
            for api in [a, public_site(&right), a] {
                let invalid = format!("__Host-netrunner={}", secret().unwrap());
                let reply = api
                    .call(
                        "display-name",
                        json!({"user":"absent","username":"attempt"}),
                        &invalid,
                    )
                    .await;
                assert_eq!(reply.status, 401, "{}", reply.body);
            }
            assert_eq!(count(&db, "account_attempts").await, 0);
            db.execute(
                "INSERT INTO account_attempts(bucket,expires,attempts)
            SELECT 'busy-' || n,now()+interval '10 minutes',1 FROM generate_series(1,10000) n",
                &[],
            )
            .await
            .unwrap();
            let mut guest = a.guest(&a.account("").await.guest(), 'a').await;
            assert!(
                guest
                    .send("solo", json!({"puzzle":"third-from-the-top"}))
                    .await
                    .is_string()
            );
            assert_eq!(count(&db, "account_attempts WHERE pool='guest'").await, 1);
        })
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn password_failures_are_network_scoped_and_never_lock_an_authenticated_provider() {
    kdf::replicas(|db, left, right| Box::pin(async move {
        let a = Api {
            address: "192.0.2.1",
            ..provider(&left)
        };
        let b = Api {
            address: "192.0.2.1",
            ..provider(&right)
        };
        let email = "player@gmail.com";
        let proof = || proof("player-subject", email);
        let signup =
            json!({"username":"Player","password":PASSWORD,"emailToken":link(&db,email,None).await});
        let user = a.call("register", signup, "").await;
        assert_eq!(user.status, 200, "{}", user.body);
        assert_eq!(
            b.call("email", json!({"password":PASSWORD}), &proof())
                .await
                .status,
            200
        );
        for _ in 0..13 {
            assert_eq!(
                a.call("login", json!({"email":email}), "").await.status,
                401
            );
        }
        let bucket = digest("login:192.0.2.1:player@gmail.com");
        assert!(
            db.query("SELECT 1 FROM account_attempts WHERE bucket=$1", &[&bucket])
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            a.call("login", json!({"email":email,"password":"wrong"}), "")
                .await
                .status,
            401
        );
        assert_eq!(
            db.execute(
                "UPDATE account_attempts SET attempts=12 WHERE bucket=$1",
                &[&bucket]
            )
            .await
            .unwrap(),
            1
        );
        let valid = json!({"email":email,"password":PASSWORD});
        assert_eq!(b.call("login", valid.clone(), "").await.status, 429);
        let elsewhere = Api {
            address: "192.0.2.2",
            ..b
        };
        assert_eq!(
            elsewhere.call("login", valid, "").await.body["accountId"],
            user.body["accountId"]
        );
        assert_eq!(
            a.call("email", json!({}), &proof()).await.body["accountId"],
            user.body["accountId"]
        );
    })).await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn renames_follow_live_seat_owners_and_preserve_custom_room_titles() {
    kdf::clustered(|db, left, right| Box::pin(async move {
        let (a, b) = (public_site(&left), public_site(&right));
        let first = a
            .call("register", signup(&db, "Pilot").await, "")
            .await
            .login();
        let mut original = a.socket("Pilot", &first).await;
        let id = original
            .send("room", json!({"side":"corp","format":"starter"}))
            .await;
        let custom = original
            .send(
                "room",
                json!({"side":"corp","format":"starter","title":"Pilot’s table"}),
            )
            .await;
        let rename = b
            .call(
                "display-name",
                json!({"user":"Pilot","username":"Navigator"}),
                &first,
            )
            .await;
        assert_eq!(rename.status, 200, "{}", rename.body);
        let other = json!({"username":"Pilot","password":PASSWORD,"emailToken":link(&db,"other@example.org",None).await});
        let second = a.call("register", other, "").await.login();
        let mut runner = b.socket("Pilot", &second).await;
        runner
            .send("join", json!({"room":id,"side":"runner"}))
            .await;
        let inspect = json!({"room":id});
        let waiting = runner.send("inspect", inspect.clone()).await;
        assert_eq!(waiting["seats"]["corp"]["name"], "Navigator");
        assert_eq!(waiting["seats"]["runner"]["name"], "Pilot");
        assert_eq!(waiting["title"], "Navigator’s table");
        let mut corp = a.socket("Navigator", &first).await;
        assert_eq!(
            corp.send("inspect", json!({"room":custom})).await["title"],
            "Pilot’s table"
        );
        for p in [&mut corp, &mut runner] {
            p.send("ready", json!({"room":id,"ready":true})).await;
        }
        let game = runner.send("inspect", inspect).await["match"].clone();
        let start = runner.watch(&game).await;
        assert_eq!(start["brief"]["opponent"]["name"], "Navigator");
        runner.clear_pending();
        assert_eq!(
            b.call(
                "display-name",
                json!({"user":"Navigator","username":"Captain"}),
                &first
            )
            .await
            .status,
            200
        );
        let notice = runner
            .next(|f| {
                f["snapshot"]["brief"]["id"] == game
                    && f["snapshot"]["brief"]["revision"] == start["brief"]["revision"]
                    && f["snapshot"]["brief"]["opponent"]["name"] == "Captain"
            })
            .await;
        assert_eq!(notice["snapshot"]["brief"]["opponent"]["name"], "Captain");
        assert_eq!(
            runner.watch(&game).await["brief"]["title"],
            "Captain’s table"
        );
    })).await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn failed_repeats_do_not_accumulate_receipts_for_free_play_or_unready() {
    replicas(|db, left, right| {
        Box::pin(async move {
            let a = public_site(&left);
            let mut guest = a.guest(&a.account("").await.guest(), 'a').await;
            let id = guest
                .send("solo", json!({"side":"corp","runId":"lessons","level":0}))
                .await;
            let mut free = Socket::stamp(&guest.watch(&id).await);
            free["key"] = "free-play".into();
            let ok = guest.request_id("move", free.clone(), "free").await;
            assert!(ok["error"].is_null(), "{ok}");
            assert_eq!(ok, guest.request_id("move", free.clone(), "free").await);
            guest.reject("move", free, "already in free play").await;
            let player = right.member("other").await;
            let room = player
                .send("room", json!({"side":"corp","format":"starter"}))
                .await;
            player
                .reject(
                    "ready",
                    json!({"room":room,"ready":false}),
                    "already unready",
                )
                .await;
            assert_eq!(count(&db, "receipts").await, 3);
        })
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn off_turn_preferences_never_rotate_the_active_offer_or_write_decision_frames() {
    clustered(|db, left, right| {
        Box::pin(async move {
            let mut corp = left.member("corp").await.socket().await;
            let peer = right.member("runner").await;
            let mut runner = peer.socket().await;
            let (_, id) = corp.deal(&mut runner, false).await;
            let start = corp.watch(&id).await;
            let mut keep = Socket::stamp(&start);
            keep["key"] = start["view"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["kind"] == "keep")
                .unwrap()["key"]
                .clone();
            let before = runner.watch(&id).await;
            assert_eq!(before["view"]["actions"], json!([]));
            let mut second = left.resume(&peer).socket().await;
            corp.clear_pending();
            let mut command = Socket::stamp(&before);
            for (i, key) in [
                "funding",
                "funding",
                "hold",
                "windows",
                "stop/approach-ice/always",
            ]
            .into_iter()
            .enumerate()
            {
                command["key"] = key.into();
                assert_eq!(
                    runner.send("move", command.clone()).await,
                    start["brief"]["revision"]
                );
                if i == 0 {
                    let changed = second
                        .revision(
                            id.as_str().unwrap(),
                            start["brief"]["revision"].as_i64().unwrap() as i32,
                        )
                        .await;
                    assert_eq!(changed["view"]["manualFunding"], true);
                }
            }
            assert_eq!(corp.watch(&id).await["view"], start["view"]);
            assert!(corp.snapshots().all(|s| s["brief"]["id"] != id));
            assert_eq!(count(&db, "native_steps").await, 1);
            assert_eq!(count(&db, "native_steps WHERE parent >= 0").await, 0);
            let prefs: Value = db
                .query_one(
                    "SELECT timing_defaults->'runner' FROM accounts WHERE owner=$1",
                    &[&peer.identity.owner],
                )
                .await
                .unwrap()
                .get(0);
            assert_eq!(prefs, json!({"manualWindows":true,"approach-ice":"always"}));
            let view = &runner.watch(&id).await["view"];
            assert_eq!(view["holding"], true);
            assert_eq!(view["manualFunding"], before["view"]["manualFunding"]);
            assert_eq!(view["manualWindows"], true);
            assert_eq!(view["stops"]["approach-ice"], "always");
            corp.send("move", keep).await;
            drop(runner);
            matches::Match::forget_cached_heads(id.as_str().unwrap());
            let mut resumed = right.resume(&peer).socket().await;
            assert_eq!(resumed.watch(&id).await["view"]["manualWindows"], true);
            resumed.play(&id, "keep").await;
            assert_eq!(
                resumed.watch(&id).await["view"]["stops"]["approach-ice"],
                "always"
            );
            assert_eq!(count(&db, "native_steps").await, 3);
        })
    })
    .await
}
