use super::*;
use crate::native::testdb::kdf;

mod auth;
mod browser;
pub(super) mod earned;
mod email;
mod recordings;
mod replicas;
mod retention;
tokio::task_local! { pub(super) static REGISTRATION: bool; }

pub(super) fn request(op: &str) -> Request {
    let origin = "http://localhost:4310";
    serde_json::from_value(json!({
        "method":if op == "account" {"GET"} else {"POST"},
        "url":format!("/api/{op}"),
        "headers":{"origin":origin,"content-type":"application/json"},
        "client":{"origin":origin,"network":"127.0.0.1","access":{"operation":op}}
    }))
    .unwrap()
}

#[test]
fn public_guest_requires_an_origin_bound_cookie_even_with_a_local_token() {
    let mut req = request("account");
    let browser = "a".repeat(64);
    let supplied = json!({"token":browser, "owner":"AI", "guest":"forged"});
    assert_eq!(guest_owner(&req, &supplied), Some(digest(&browser)));
    assert!(guest_owner(&req, &json!({"token":"A".repeat(64)})).is_none());
    req.client.origin = "https://example.test".into();
    assert!(guest_owner(&req, &supplied).is_none());
    let owner = digest("guest\0https://example.test\0server-cookie");
    req.client.access.guest = Some(owner.clone());
    assert_eq!(guest_owner(&req, &supplied), Some(owner));
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn guest_sign_up_recovery_and_revocation() {
    let _guard = kdf::FIXTURE.lock().await;
    crate::native::testdb::isolated(|mut db| async move { exercise(&mut db).await }).await;
}

async fn post(db: &mut Client, op: &str, session: Option<&str>, body: Value) -> Reply {
    let mut req = request(op);
    req.client.access.session = session.map(digest);
    http(db, &req, body.to_string().as_bytes()).await
}

fn session(reply: &Reply) -> &str {
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply
        .headers
        .iter()
        .find_map(|(_, v)| v.strip_prefix("netrunner="))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
}

async fn exercise(db: &mut Client) {
    let mut req = request("account");
    let browser = "2".repeat(64);
    let hello_data = json!({"token":browser});
    let guest = hello(db, &req, &hello_data).await.unwrap();
    let owner = &guest.owner;
    assert_eq!(hello(db, &req, &hello_data).await.unwrap().owner, *owner);
    assert!(valid(db, &guest).await.unwrap());
    let tx = db.transaction().await.unwrap();
    guest_start(&tx, "127.0.0.1").await.unwrap();
    tx.commit().await.unwrap();
    for (key, seat, expires) in [
        ("live", owner.as_str(), 9_000_000_000_000i64),
        ("expired", owner, 1),
        ("other", "another", 9_000_000_000_000),
    ] {
        let game = json!({"id":key,"guestExpiresAt":expires,"seats":{"corp":{"owner":"AI"},"runner":{"owner":seat,"account":false}}});
        db.execute(
            "INSERT INTO native_matches(id,data,owners,updated) VALUES($1,$2,ARRAY[$3::text],1)",
            &[&key, &game, owner],
        )
        .await
        .unwrap();
    }
    let original = json!({"id":"legacy","at":8,"guestExpiresAt":9_000_000_000_000i64,
        "winner":"corp","seats":{"runner":{"owner":"AI"},"corp":{"owner":owner,"account":false}}});
    for id in [
        "legacy", "live", "other", "stale", "elapsed", "solved", "mismatch", "wrong-id",
    ] {
        let mut game = original.clone();
        game["id"] = json!(id);
        match id {
            "stale" => game["guestExpiresAt"] = json!(1),
            "elapsed" | "solved" => {
                game.as_object_mut().unwrap().remove("winner");
                game["openExpiresAt"] = json!(1);
                game["puzzle"] = json!("pocket-change");
                game["solved"] = json!(id == "solved");
            }
            "mismatch" => game["seats"]["corp"]["owner"] = json!("another"),
            "wrong-id" => game["id"] = json!("legacy"),
            _ => {}
        }
        db.execute(
            "INSERT INTO native_archives(kind,id,metadata,payload)
             VALUES('match',$1,jsonb_build_object('c',$2::text,'r','AI','data',$3::text,'puzzle',null),'')",
            &[&id, owner, &game.to_string()],
        )
        .await
        .unwrap();
    }
    let proof = capture_verification(db).await;
    let signup = json!({
        "emailToken":proof, "token":browser, "username":"Guest_23", "password":"orbit!F6 café 711",
        "data":{
            "cardBack":"Koi", "seenTips":["discord"],
            "heist":{"edition":3,"attempts":0,"unlocked":["docklands_pass"],"clears":{},"perfect":[]}
        }
    });
    let registration = post(db, "register", None, signup).await;
    let token = session(&registration);
    let replay = post(
        db,
        "verification-details",
        None,
        json!({"purpose":"verify","emailToken":proof}),
    )
    .await;
    assert_eq!(replay.status, 400);
    let details = http(&mut *db, &request("account"), &[]).await;
    assert!(details.body["user"].is_null());
    test_link_policy(db, owner).await;
    assert_eq!(registration.body["accountId"], storage_id(owner));
    assert!(!valid(db, &guest).await.unwrap());
    assert!(matches!(
        hello(db, &req, &hello_data).await,
        Err(HelloError::Claimed)
    ));
    assert_eq!(
        HelloError::Claimed.message(),
        "Sign in to recover this seat."
    );
    for row in db
        .query("SELECT id,data FROM native_matches", &[])
        .await
        .unwrap()
    {
        let game: Value = row.get("data");
        let claimed = row.get::<_, &str>("id") == "live";
        assert_eq!(game.get("guestExpiresAt").is_none(), claimed);
        assert_eq!(game["seats"]["runner"]["account"], claimed);
    }
    // The native seat wins even if an archive has a valid earlier owner.
    // A solved puzzle remains claimable beyond the ordinary play deadline.
    let claimed: Vec<String> = db
        .query_one(
            "SELECT array_agg(id ORDER BY id) FROM native_archives WHERE claimed_name='Guest_23'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(claimed, ["legacy", "solved"]);
    let legacy: Value = db
        .query_one(
            "SELECT data::jsonb FROM archived_matches WHERE id='legacy'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert!(legacy.get("guestExpiresAt").is_none());
    assert_eq!(legacy["seats"]["corp"]["account"], true);
    assert_eq!(legacy["seats"]["corp"]["name"], "Guest_23");
    let frozen: Value = db
        .query_one(
            "SELECT data::jsonb FROM archived_matches WHERE id='live'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(frozen["seats"]["corp"]["account"], false);
    assert!(frozen["guestExpiresAt"].is_number());
    req.client.access.session = Some(digest(token));
    req.headers
        .insert("cookie".into(), format!("netrunner={token}"));
    let identity = json!({"user":"Guest_23","accountId":storage_id(owner)});
    let player = hello(db, &req, &identity).await.unwrap();
    assert!(
        hello(db, &req, &json!({"user":"Guest_23","accountId":"wrong"}))
            .await
            .is_err()
    );
    db.execute("UPDATE sessions SET expires=now()+interval '2 hours'", &[])
        .await
        .unwrap();
    assert!(lifetime(db, &player).await.unwrap().unwrap() <= Duration::from_secs(7200));
    req.url.push_str("?refresh&passive");
    let passive = http(&mut *db, &req, &[]).await;
    assert_eq!(passive.body, identity);
    assert!(passive.headers.iter().all(|(k, _)| k != "set-cookie"));
    assert!(lifetime(db, &player).await.unwrap().unwrap() <= Duration::from_secs(7200));
    req.url = "/api/account?refresh".into();
    let refresh = http(&mut *db, &req, &[]).await;
    assert_eq!(session(&refresh), token);
    assert_eq!(refresh.body, identity);
    assert!(lifetime(db, &player).await.unwrap().unwrap() > Duration::from_secs(89 * 86400));
    let save = json!({"user":"Guest_23","version":1,"data":{"autoShareReplay":true,"portrait":"Koi","deckChoice":{"current":"standard"}}});
    let saved = post(db, "profile", Some(token), save.clone()).await;
    assert_eq!(saved.body["version"], 2, "{}", saved.body);
    assert!(matches!(saved.changes.as_slice(), [notice] if notice.rooms && notice.game.is_none()));
    assert!(!saved.body.to_string().contains(owner));
    let stale = post(db, "profile", Some(token), save).await;
    assert_eq!(stale.status, 409);
    assert!(stale.changes.is_empty());
    assert_eq!(stale.body["data"]["cardBack"], "Koi");
    assert_eq!(stale.body["data"]["seenTips"], json!(["discord"]));
    // An earlier owner in the source table cannot claim a tip using
    // a game whose current player is someone else.
    for id in ["other", "stale", "expired", "mismatch", "wrong-id"] {
        let stale_seat = post(
            db,
            "profile",
            Some(token),
            json!({"user":"Guest_23","claimTip":"card-menu","match":id}),
        )
        .await;
        assert_eq!(stale_seat.body["claimed"], false, "{id}");
    }
    for first in [true, false] {
        let result = post(
            db,
            "profile",
            Some(token),
            json!({"user":"Guest_23","claimTip":"card-menu","match":"live"}),
        )
        .await;
        assert_eq!(result.body["claimed"], first, "{}", result.body);
    }
    let locked = json!({"user":"Guest_23","version":3,"data":{"cardAnimations":{"sure_gamble":"Chip toss"}}});
    assert_eq!(post(db, "profile", Some(token), locked).await.status, 400);
    let room =
        json!({"id":"open","seats":{"corp":{"owner":owner,"namesTable":true,"name":"Guest_23"}}});
    db.execute(
        "INSERT INTO native_archives(kind,id,metadata,payload)
         VALUES ('room','open',jsonb_build_object('c',null,'r',null,'data',$1::text,'puzzle',null),'')",
        &[&room.to_string()],
    )
    .await
    .unwrap();
    db.execute(
        "INSERT INTO native_rooms(id,data) VALUES('open',$1)",
        &[&room],
    )
    .await
    .unwrap();
    let renamed = post(
        db,
        "display-name",
        Some(token),
        json!({"user":"Guest_23","username":"New_name"}),
    )
    .await;
    assert_eq!(renamed.status, 200, "{}", renamed.body);
    assert!(matches!(renamed.changes.as_slice(), [notice] if notice.rooms));
    assert!(!valid(db, &player).await.unwrap());
    let updated: Value = db
        .query_one("SELECT data FROM native_rooms WHERE id='open'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(updated["seats"]["corp"]["name"], "New_name");
    assert_eq!(updated["title"], "New_name’s table");
    let frozen: Value = db
        .query_one("SELECT (metadata->>'data')::jsonb FROM native_archives WHERE kind='room' AND id='open'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(frozen, room);
    let row = db.query_one(
        "SELECT claimed_name, metadata->>'data' FROM native_archives WHERE kind='match' AND id='legacy'",
        &[],
    ).await.unwrap();
    assert_eq!(row.get::<_, &str>(0), "Guest_23");
    assert_eq!(row.get::<_, &str>(1), original.to_string());
    let renamed = json!({"user":"New_name"});
    let player = hello(db, &req, &renamed).await.unwrap();
    assert_eq!(
        http(&mut *db, &req, &[]).await.body,
        json!({"user":"New_name","accountId":storage_id(owner)})
    );
    assert_eq!(post(db, "logout", Some(token), renamed).await.status, 200);
    assert!(!valid(db, &player).await.unwrap());
    assert_eq!(http(&mut *db, &req, &[]).await.body, json!({"user":null}));
    let login = post(
        db,
        "login",
        None,
        json!({"email":"Guest@Example.ORG","password":"orbit!F6 cafe\u{301} 711"}),
    )
    .await;
    assert_ne!(session(&login), token);
    assert_eq!(login.body["accountId"], storage_id(owner));
    assert!(login.body.get("code").is_none());
    req.client.access.session = Some(digest(session(&login)));
    let before_reset = hello(db, &req, &json!({"user":"New_name"})).await.unwrap();
    let reset = json!({"email":"guest@example.org","code":registration.body["code"],"newPassword":"another strong phrase 32"});
    let recovered = post(db, "recover", None, reset.clone()).await;
    assert_ne!(session(&recovered), session(&login));
    assert_eq!(recovered.body["accountId"], storage_id(owner));
    assert!(!valid(db, &before_reset).await.unwrap());
    assert_eq!(post(db, "recover", None, reset).await.status, 401);
}

#[test]
fn capture_delivery_confined_to_literal_loopback() {
    for url in [
        "http://127.0.0.1:8123@host.invalid",
        "http://127.0.0.1:8123/redirect",
        "http://127.0.0.1:8123?url=x",
        "http://127.0.0.2:8123",
        "https://127.0.0.1:8123",
        "http://localhost:8123",
        "http://127.0.0.1:0",
    ] {
        assert!(mail::Mailbox::new(url, "test@example.org").is_err());
    }
}

// Only an in-process mailbox sees the verification link, just like the
// test mail fixture. Obtain the secret from the HTTP body, never from SQL.
async fn capture_message(db: &mut Client, req: &Request, payload: &Value) -> Value {
    use http_body_util::{BodyExt, Empty};
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use std::convert::Infallible;
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let mail = mail::Mailbox::new(&endpoint, "Trace Seven <test@example.org>").unwrap();
    let (send, mut receiver) = tokio::sync::mpsc::channel(1);
    let server = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        http1::Builder::new()
            .keep_alive(false)
            .serve_connection(
                TokioIo::new(socket),
                service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                    let send = send.clone();
                    async move {
                        assert_eq!(req.method(), "POST");
                        assert_eq!(req.uri().path(), "/");
                        assert!(!req.headers().contains_key("authorization"));
                        let body = req.into_body().collect().await.unwrap().to_bytes();
                        send.send(serde_json::from_slice::<Value>(&body).unwrap())
                            .await
                            .unwrap();
                        Ok::<_, Infallible>(hyper::Response::new(Empty::<bytes::Bytes>::new()))
                    }
                }),
            )
            .await
            .unwrap();
    });
    let reply = mail.request(&mut *db, req, payload).await.unwrap();
    assert_eq!(reply.body, json!({"verificationSent":true}));
    server.await.unwrap();
    receiver.recv().await.unwrap()
}

async fn capture_verification(db: &mut Client) -> String {
    let body = capture_message(
        db,
        &request("request-verification"),
        &json!({"email":"Guest@Example.ORG"}),
    )
    .await;
    assert_eq!(body["to"], json!(["guest@example.org"]));
    assert_eq!(body["subject"], "Your Trace Seven account");
    let link = body["text"]
        .as_str()
        .unwrap()
        .lines()
        .find_map(|s| s.strip_prefix("http://localhost:4310/#verify="))
        .unwrap();
    let details = post(
        db,
        "verification-details",
        None,
        json!({"purpose":"verify","emailToken":link}),
    )
    .await;
    assert_eq!(details.body, json!({"email":"guest@example.org"}));
    link.to_owned()
}

async fn test_link_policy(db: &mut Client, owner: &str) {
    let mut id: google::Proof = serde_json::from_value(json!({
        "sub":"synthetic", "email":"guest@example.org", "authoritative":true,
        "jti":secret().unwrap(), "exp":crate::native::now()/1000+300
    }))
    .unwrap();
    let (found, challenge) = id.lookup(db).await.unwrap().unwrap();
    assert_eq!(found.owner, owner);
    assert_eq!(challenge, Some("password"));
    // A matching email does not grant control, even for a Workspace account.
    let req = request("email");
    assert!(matches!(
        credentials::provider_login(db, &req, &json!({}), &id).await,
        Err(Failure(401, _))
    ));
    // A third-party mailbox must be bound to the same Google subject.
    // A wrong proof and a missing password must both leave the link usable.
    let link = secret().unwrap();
    db.execute(
        "INSERT INTO email_verifications(token,email,purpose,google_subject,expires)
         VALUES($1,$2,'google-email','other',now()+interval '15 minutes')",
        &[&digest(&link), &id.email],
    )
    .await
    .unwrap();
    id.authoritative = false;
    let p = json!({"emailToken":link});
    assert!(matches!(
        credentials::provider_login(db, &req, &p, &id).await,
        Err(Failure(403, _))
    ));
    id.subject = "other".into();
    assert!(matches!(
        credentials::provider_login(db, &req, &p, &id).await,
        Err(Failure(401, _))
    ));
    assert!(
        db.query_opt(
            "SELECT 1 FROM email_verifications WHERE token=$1",
            &[&digest(&link)]
        )
        .await
        .unwrap()
        .is_some()
    );
    assert!(
        db.query_opt(
            "SELECT 1 FROM account_attempts WHERE bucket=$1",
            &[&digest("login:127.0.0.1:guest@example.org")]
        )
        .await
        .unwrap()
        .is_none()
    );
    db.execute(
        "UPDATE accounts SET google_subject=$1 WHERE owner=$2",
        &[&id.subject, &owner],
    )
    .await
    .unwrap();
    id.email = "renamed@example.org".into();
    let linked = credentials::provider_login(db, &req, &json!({}), &id)
        .await
        .unwrap();
    assert_eq!(linked.body["accountId"], storage_id(owner));
    assert_eq!(linked.body["email"], "guest@example.org");
    assert!(matches!(
        credentials::provider_login(db, &req, &json!({}), &id).await,
        Err(Failure(401, _))
    ));
}
mod access;

#[cfg(feature = "native-push")]
pub(in crate::native) async fn logout(db: &mut Client, who: &Identity) {
    let mut req = request("logout");
    req.client.access.session = who.session.clone();
    let body = json!({"user":who.user});
    let response = http(db, &req, body.to_string().as_bytes()).await;
    assert_eq!(response.status, 200, "{}", response.body);
}

mod deployment;
mod lobby_chat;
