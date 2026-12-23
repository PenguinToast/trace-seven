//! The browser token cannot stand in for an authenticated account. Exercise
//! both sides of a replica boundary, including already subscribed sockets.
use super::{browser::*, *};
use crate::native::testdb::{Socket, clustered, replicas};

const MEDIC: &str = "medic";

async fn google_login(api: Api<'_>, create: bool) -> crate::app::AccountResponse {
    api.call(
        "email",
        if create {
            json!({"username":MEDIC})
        } else {
            json!({})
        },
        &proof("medic-id", "medic@gmail.com"),
    )
    .await
}

async fn solo(sock: &mut Socket) -> Value {
    sock.send("solo", json!({"side":"corp","runId":"lessons","level":0}))
        .await
}

async fn revoked(sock: &mut Socket) {
    let closed = sock.next(|v| v.get("close").is_some()).await;
    assert_eq!(closed["close"], 4001);
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn logout_all_revokes_both_google_sessions_but_preserves_the_room_and_other_user() {
    clustered(|_db, left, right| async move {
        let (a, b) = (provider(&left), provider(&right));
        let first = google_login(a, true).await;
        let local_cookie = first.login();
        let remote_cookie = google_login(b, false).await.login();
        let other = b
            .call(
                "email",
                json!({"username":"other"}),
                &proof("other-id", "other@gmail.com"),
            )
            .await
            .login();
        let mut local = a.socket(MEDIC, &local_cookie).await;
        let room = local
            .send("room", json!({"side":"corp","format":"starter"}))
            .await;
        let mut remote = b.socket(MEDIC, &remote_cookie).await;
        remote.send("inspect", json!({"room":room})).await;
        let details = json!({"user":MEDIC,"accountId":first.body["accountId"]});
        assert_eq!(
            a.call("logout-all", details.clone(), &other).await.status,
            401
        );
        assert_eq!(
            a.call("logout-all", details, &local_cookie).await.status,
            200
        );
        revoked(&mut local).await;
        revoked(&mut remote).await;
        assert_eq!(b.account(&local_cookie).await.body["user"], Value::Null);
        assert_eq!(a.account(&remote_cookie).await.body["user"], Value::Null);
        assert_eq!(a.account(&other).await.body["user"], "other");
        let renewed = google_login(b, false).await.login();
        let mut resumed = b.socket(MEDIC, &renewed).await;
        assert_eq!(
            resumed.send("inspect", json!({"room":room})).await["side"],
            "corp"
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn upgrading_a_thirty_day_login_does_not_reset_its_credential_grace_period() {
    kdf::replicas(|db, node, _| async move {
        let api = provider(&node);
        let first = google_login(api, true).await.login();
        let row = db
            .query_one(
                "UPDATE sessions SET signed_in_at=NULL,
                expires=now()+interval '720 hours'-interval '6 minutes'
             RETURNING token, now()-interval '6 minutes'",
                &[],
            )
            .await
            .unwrap();
        let fresh = google_login(api, false).await.login();
        let renewed = api.account(&first).await;
        assert_eq!(renewed.body["user"], MEDIC);
        assert_eq!(renewed.login(), first);
        let actual: std::time::SystemTime = db
            .query_one(
                "SELECT signed_in_at FROM sessions WHERE token=$1",
                &[&row.get::<_, String>(0)],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(actual, row.get::<_, std::time::SystemTime>(1));
        for (cookie, status) in [(&first, 403), (&fresh, 200)] {
            assert_eq!(
                api.call("code", json!({"user":MEDIC}), cookie).await.status,
                status
            );
            assert_eq!(
                api.call(
                    "password",
                    json!({"user":MEDIC,"newPassword":PASSWORD}),
                    cookie
                )
                .await
                .status,
                status
            );
        }
        assert_eq!(api.account(&first).await.body["user"], Value::Null);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn public_guest_cookie_is_required_rotated_on_claim_and_independent_of_signup_admission() {
    kdf::clustered(|db, left, right| async move {
        let mut closed = public_site(&left);
        closed.registration = false;
        let first = closed.account("").await;
        assert_eq!(first.body, json!({"user":null,"registration":false}));
        let guest = first.guest();
        let token = guest.strip_prefix("__Host-trace7-guest=").unwrap();
        assert_eq!(token.len(), 43);
        assert!(
            token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        );
        assert_eq!(closed.account(&guest).await.guest(), guest);
        let raw = "a".repeat(64);
        assert_eq!(
            closed
                .call(
                    "register",
                    json!({"username":MEDIC,"password":PASSWORD}),
                    ""
                )
                .await
                .status,
            403
        );
        let (mut rejected, hello) = closed.open("", json!({"token":raw})).await;
        assert_eq!(hello["auth"], "changed", "{hello}");
        assert_eq!(
            rejected.next(|v| v.get("close").is_some()).await["close"],
            4001
        );
        let mut anonymous = closed.guest(&guest, 'a').await;
        let game = solo(&mut anonymous).await;
        let mut other = closed.guest(&closed.account("").await.guest(), 'a').await;
        other
            .reject("watch", json!({"match":game}), "unavailable")
            .await;
        let api = public_site(&right);
        let available = json!({"user":null,"registration":true});
        assert_eq!(api.account("").await.body, available);
        let big =
            json!({"username":MEDIC,"password":PASSWORD,"data":{"draft":"a".repeat(1024*1024)}});
        assert_eq!(api.call("register", big, "").await.status, 413);
        let mut resumed = api.guest(&guest, 'b').await;
        assert_eq!(resumed.watch(&game).await["view"]["side"], "corp");
        let mut create = signup(&db, MEDIC).await;
        create["data"] = json!({"cardBack":"Koi"});
        create["token"] = raw.clone().into();
        let account = api.call("register", create, &guest).await;
        let cookie = account.login();
        assert_eq!(account.body["data"], json!({"cardBack":"Koi"}));
        revoked(&mut resumed).await;
        assert_ne!(api.account(&guest).await.guest(), guest);
        let owner: String = db
            .query_one("SELECT owner FROM accounts WHERE username=$1", &[&MEDIC])
            .await
            .unwrap()
            .get(0);
        assert_ne!(owner, digest(&raw));
        let mut player = api.socket(MEDIC, &cookie).await;
        assert_eq!(player.watch(&game).await["view"]["side"], "corp");
        assert_eq!(
            api.call("logout", json!({"user":MEDIC}), &cookie)
                .await
                .body,
            available
        );
        revoked(&mut player).await;
        assert_eq!(
            closed
                .call(
                    "login",
                    json!({"email":"medic@example.org","password":PASSWORD}),
                    ""
                )
                .await
                .status,
            200
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn signing_into_an_existing_account_keeps_the_anonymous_seat_separate_on_another_replica() {
    kdf::clustered(|db, left, right| async move {
        let (a, b) = (public_site(&left), public_site(&right));
        a.call("register", signup(&db, MEDIC).await, "")
            .await
            .login();
        let guest = a.account("").await.guest();
        let mut anonymous = b.guest(&guest, 'a').await;
        let game = solo(&mut anonymous).await;
        let before = anonymous.watch(&game).await;
        let signed = b
            .call(
                "login",
                json!({"email":"medic@example.org","password":PASSWORD}),
                &guest,
            )
            .await;
        let session = signed.login();
        assert!(signed.guest().is_empty());
        let mut player = a.socket(MEDIC, &session).await;
        player
            .reject("watch", json!({"match":game}), "unavailable")
            .await;
        let logout = a
            .call(
                "logout",
                json!({"user":MEDIC}),
                &format!("{session}; {guest}"),
            )
            .await;
        assert_eq!(logout.guest(), guest);
        let mut resumed = a.guest(&guest, 'b').await;
        assert_eq!(resumed.watch(&game).await["view"], before["view"]);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn multiplayer_owned_by_a_legacy_guest_stays_out_of_commands_history_and_pushes() {
    replicas(|db, node, _| async move {
        let (mut north, room, game, guest, owner) = historical_room(&db, &node, "").await;
        let api = public_site(&node);
        db.execute(
            "INSERT INTO player_rewards VALUES ($1,'all_in'),('North','triple_lock')",
            &[&owner],
        )
        .await
        .unwrap();
        let mut guest = api.guest(&guest, 'a').await;
        let lobby = guest.next(|v| v.get("lobby").is_some()).await["lobby"].clone();
        assert_eq!(lobby, json!({"games":[],"rooms":[],"rewards":["all_in"]}));
        let private = solo(&mut guest).await;
        for op in [
            "room",
            "roomDefaults",
            "joinPushStatus",
            "setJoinPush",
            "inspect",
            "join",
            "spectate",
            "chat",
            "reportBug",
        ] {
            guest
                .reject(op, json!({"room":room,"match":game}), "sign in")
                .await;
        }
        for op in ["watch", "history", "replay", "move"] {
            guest.reject(op, json!({"match":game}), "unavailable").await;
        }
        north
            .send("room", json!({"side":"corp","format":"starter"}))
            .await;
        north
            .send("chat", json!({"match":game,"text":"Private conversation"}))
            .await;
        let page = guest
            .send("matchHistory", json!({"query":"","page":0,"status":0}))
            .await;
        let ids = page["games"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| &g["id"])
            .collect::<Vec<_>>();
        assert_eq!(ids, [&private]);
        assert!(
            guest
                .pending()
                .iter()
                .all(|f| f.get("rooms").is_none() && f["snapshot"]["brief"]["id"] != game)
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn historical_guest_and_signed_host_announce_only_the_signed_lease() {
    clustered(|db, left, right| async move {
        let (mut host, _, _, cookie, owner) = historical_room(&db, &left, "").await;
        let mut guest = public_site(&left).guest(&cookie, 'a').await;
        for peer in [&mut guest, &mut host] {
            peer.send("matchHistory", json!({"query":"","page":0,"status":0}))
                .await;
        }
        let guests = format!("guest:{owner}");
        let claimed = right
            .0
            .cluster
            .as_ref()
            .unwrap()
            .present(&db, &["North", &owner, &guests])
            .await;
        assert_eq!(claimed, std::collections::HashSet::from(["AI", "North"]));
    })
    .await;
}
