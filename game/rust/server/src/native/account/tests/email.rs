//! Real cookie, proof and ownership checks. The verification endpoint is
//! confined to a loopback capture and the Google proofs are signed locally.
use super::{browser::*, *};
use crate::native::testdb::{clustered, replicas};

fn last_token(msg: &Value, origin: &str, purpose: &str, email: &str) -> String {
    assert_eq!(msg["to"], json!([email]));
    let prefix = format!("{origin}/#{purpose}=");
    let token = msg["text"]
        .as_str()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .unwrap();
    assert_eq!(token.len(), 43);
    assert!(
        token
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'-')
    );
    token.into()
}

async fn login(api: Api<'_>, email: &str, password: &str) -> crate::app::AccountResponse {
    api.call("login", json!({"email":email,"password":password}), "")
        .await
}

async fn check_google(api: Api<'_>, cookie: &str, user: &Value) {
    let response = api.call("email", json!({}), cookie).await;
    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(&response.body["accountId"], user);
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn verified_mail_aliases_pinned_google_subjects_and_renames_preserve_ownership() {
    clustered(|mut db, left, right| async move {
        let api = provider(&left);
        let alternate = Api {
            origin: "https://alias.example",
            ..provider(&right)
        };
        let email = "player@gmail.com";
        let password = "North station lights";
        assert_eq!(
            api.call(
                "register",
                json!({"email":email,"username":"hijacked","password":password}),
                ""
            )
            .await
            .status,
            400
        );
        let msg = alternate
            .message(
                &mut db,
                json!({"email":"Player@Gmail.com","username":"planted","password":password}),
                "",
            )
            .await;
        let expired = last_token(&msg, alternate.origin, "verify", email);
        let saved: String = db
            .query_one("SELECT token FROM email_verifications", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(saved, digest(&expired));
        assert!(
            db.query("SELECT owner FROM accounts", &[])
                .await
                .unwrap()
                .is_empty()
        );
        db.execute(
            "UPDATE email_verifications SET expires=now()-interval '1 second'",
            &[],
        )
        .await
        .unwrap();
        assert_eq!(
            alternate
                .call(
                    "register",
                    json!({"username":"player","emailToken":expired,"password":password}),
                    ""
                )
                .await
                .status,
            400
        );
        let msg = api.message(&mut db, json!({"email":email}), "").await;
        let token = last_token(&msg, ORIGIN, "verify", email);
        assert_eq!(
            api.call(
                "verification-details",
                json!({"emailToken":token,"purpose":"verify"}),
                ""
            )
            .await
            .body,
            json!({"email":email})
        );
        let (_, original_room, _, cookie, owner) = historical_room(&db, &left, "Original").await;
        let first = api
            .call(
                "register",
                json!({"username":"Player","emailToken":token,"password":password}),
                &cookie,
            )
            .await;
        let original = first.login();
        let id = &first.body["accountId"];
        assert!(id.is_string());
        assert_eq!(first.body["user"], "Player");
        assert_eq!(
            api.call(
                "register",
                json!({"username":"another","emailToken":token,"password":password}),
                ""
            )
            .await
            .status,
            400
        );
        let saved = db
            .query_one(
                "SELECT owner,password,recovery FROM accounts WHERE email=$1",
                &[&email],
            )
            .await
            .unwrap();
        assert_eq!(saved.get::<_, String>(0), owner);
        assert_eq!(
            api.call(
                "login",
                json!({"username":"Player","password":password}),
                ""
            )
            .await
            .status,
            401
        );
        assert_eq!(
            &login(api, "Player@gmail.com", password).await.body["accountId"],
            id
        );
        let session = login(alternate, email, password).await;
        let alias_cookie = session.login();
        assert_eq!(&session.body["accountId"], id);
        assert!(
            !session
                .headers
                .iter()
                .any(|(_, h)| h.to_lowercase().contains("domain="))
        );
        assert_eq!(
            alternate.account(&alias_cookie).await.body["user"],
            "Player"
        );
        assert_eq!(alternate.account(&original).await.body["user"], Value::Null);
        assert_eq!(api.account(&alias_cookie).await.body["user"], Value::Null);
        let existing = alternate.message(&mut db, json!({"email":email}), "").await;
        let text = existing["text"].as_str().unwrap();
        assert!(text.contains("already belongs to a Trace Seven account"));
        assert!(text.contains(&format!("{}/", alternate.origin)));
        assert!(!text.contains("#verify="));
        for mailbox in ["pla.yer@gmail.com", "player+game@gmail.com"] {
            let forged = proof("player-identity", mailbox);
            assert_eq!(api.account(&forged).await.body["emailRegistered"], false);
            assert_eq!(api.call("email", json!({}), &forged).await.status, 404);
        }
        let subject: Option<String> = db
            .query_one(
                "SELECT google_subject FROM accounts WHERE email=$1",
                &[&email],
            )
            .await
            .unwrap()
            .get(0);
        assert!(subject.is_none());
        let google = proof("player-identity", "Player@Gmail.com");
        let (_, guest_room, _, other_cookie, _) = historical_room(&db, &right, "Guest").await;
        assert!(
            api.account(&google)
                .await
                .body
                .get("needsGoogleLink")
                .is_none()
        );
        let signed = api
            .call("email", json!({}), &format!("{google}; {other_cookie}"))
            .await;
        let session = signed.login();
        assert_eq!(&signed.body["accountId"], id);
        let alias_proof = google::test_proof(alternate.origin, "player-identity", email, false);
        assert_eq!(api.call("email", json!({}), &alias_proof).await.status, 401);
        check_google(alternate, &alias_proof, id).await;
        assert_eq!(api.call("email", json!({}), &google).await.status, 401);
        assert_eq!(
            api.call("email", json!({}), &proof("different-identity", email))
                .await
                .status,
            409
        );
        check_google(api, &proof("player-identity", "newaddress@gmail.com"), id).await;
        let linked = db
            .query_one(
                "SELECT owner,password,recovery,google_subject FROM accounts WHERE email=$1",
                &[&email],
            )
            .await
            .unwrap();
        for i in 0..3 {
            assert_eq!(linked.get::<_, String>(i), saved.get::<_, String>(i));
        }
        assert_eq!(linked.get::<_, String>(3), "player-identity");
        let mut active = api.socket("Player", &original).await;
        let new_room = active
            .send(
                "room",
                json!({"side":"corp","format":"starter","private":true}),
            )
            .await;
        let mut rename = json!({"user":"Player","username":"Seventh","accountId":"wrong"});
        assert_eq!(
            api.call("display-name", rename.clone(), &original)
                .await
                .status,
            401
        );
        rename["accountId"] = id.clone();
        let changed = api.call("display-name", rename, &original).await;
        assert_eq!(changed.body["user"], "Seventh");
        assert_eq!(&changed.body["accountId"], id);
        assert_eq!(
            active.next(|f| f.get("close").is_some()).await["close"],
            4001
        );
        let mut resumed = api.socket("Seventh", &session).await;
        assert_eq!(
            resumed.send("inspect", json!({"room":new_room})).await["side"],
            "corp"
        );
        assert_eq!(
            resumed.send("inspect", json!({"room":original_room})).await["side"],
            "runner"
        );
        assert_eq!(api.account(&session).await.body["user"], "Seventh");
        let other = Api {
            address: "192.0.2.2",
            ..api
        };
        let another = format!(
            "{}; {other_cookie}",
            proof("third-identity", "third@gmail.com")
        );
        assert_eq!(
            other
                .call("email", json!({"username":"seventh"}), &another)
                .await
                .status,
            409
        );
        let art =
            json!({"cardBack":"Koi","cardStyles":{"unlocked":["overdrive_switchboard"],"equipped":[]}});
        let third = other
            .call("email", json!({"username":"Third","data":art}), &another)
            .await;
        let third_session = third.login();
        assert_eq!(third.body["data"]["cardBack"], "Koi");
        assert_eq!(third.body["data"]["cardStyles"], art["cardStyles"]);
        let mut player = api.socket("Third", &third_session).await;
        assert_eq!(
            player.send("inspect", json!({"room":guest_room})).await["side"],
            "runner"
        );
        assert_eq!(third.body["hasPassword"], false);
        assert_eq!(
            api.call(
                "display-name",
                json!({"user":"Third","username":"SEVENTH"}),
                &third_session
            )
            .await
            .status,
            409
        );
        assert_eq!(
            api.call(
                "password",
                json!({"user":"Third","newPassword":password}),
                &third_session
            )
            .await
            .status,
            200
        );
        assert_eq!(
            login(api, "third@gmail.com", password).await.body["accountId"],
            third.body["accountId"]
        );
        check_google(api, &proof("player-identity", "third@gmail.com"), id).await;
        let external = "player@example.org";
        let code = link(&db, external, None).await;
        let mailbox = api.call(
            "register",
            json!({"username":"Mailbox","password":password,"emailToken":code}),
            "",
        ).await;
        assert_eq!(mailbox.status, 200);
        let outside = proof("external-identity", external);
        assert_eq!(
            api.account(&outside).await.body["needsGoogleEmailVerification"],
            true
        );
        assert_eq!(api.call("email", json!({}), &outside).await.status, 400);
        let msg = api
            .message(&mut db, json!({"email":external}), &outside)
            .await;
        let link_token = last_token(&msg, ORIGIN, "google-email", external);
        let mut verify = json!({"emailToken":link_token});
        assert_eq!(
            api.call("email", verify.clone(), &proof("external-other", external))
                .await
                .status,
            403
        );
        assert_eq!(
            api.call("email", verify.clone(), &outside).await.status,
            401
        );
        verify["password"] = password.into();
        assert_eq!(
            api.call("email", verify, &outside).await.body["accountId"],
            mailbox.body["accountId"]
        );
        let replacement = "The waters of Europa";
        let reset = api
            .call(
                "recover",
                json!({"email":email,"newPassword":replacement,"code":first.body["code"]}),
                "",
            )
            .await;
        assert_eq!(&reset.body["accountId"], id);
        assert!(api.account(&session).await.body["user"].is_null());
        assert_eq!(
            api.call(
                "email",
                json!({}),
                &proof("player-identity", "newaddress@gmail.com")
            )
            .await
            .status,
            404
        );
        assert_eq!(login(api, email, password).await.status, 401);
        check_google(api, &proof("player-identity", email), id).await;
        assert_eq!(&login(api, email, replacement).await.body["accountId"], id);
        let recovery: String = db
            .query_one("SELECT recovery FROM accounts WHERE email=$1", &[&email])
            .await
            .unwrap()
            .get(0);
        assert_eq!(recovery, digest(reset.body["code"].as_str().unwrap()));
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn passwordless_gmail_and_domain_verified_workspace_have_distinct_linking_requirements() {
    replicas(|db, node, _| async move {
        let mut api = provider(&node);
        api.registration = false;
        let code = "saved recovery key";
        let gmail = "legacy@gmail.com";
        let email = "legacy@example.org";
        for (user, mail) in [("Original", gmail), ("Legacy", email)] {
            db.execute(
                "INSERT INTO accounts(owner,username,recovery,profile,email) VALUES($1,$2,$3,'{}',$4)",
                &[&digest(&user.to_lowercase()), &user, &digest(code), &mail],
            )
            .await
            .unwrap();
        }
        let gmail_proof = proof("gmail-player", gmail);
        assert!(
            api.account(&gmail_proof)
                .await
                .body
                .get("needsGoogleLink")
                .is_none()
        );
        let linked = api.call("email", json!({}), &gmail_proof).await;
        assert_eq!(linked.body["user"], "Original");
        assert_eq!(linked.body["hasPassword"], false);
        let stored = db
            .query_one(
                "SELECT owner,recovery,google_subject FROM accounts WHERE email=$1",
                &[&gmail],
            )
            .await
            .unwrap();
        assert_eq!(stored.get::<_, String>(0), digest("original"));
        assert_eq!(stored.get::<_, String>(1), digest(code));
        assert_eq!(stored.get::<_, String>(2), "gmail-player");
        let work = google::test_proof(ORIGIN, "legacy-google", email, true);
        assert_eq!(
            api.account(&work).await.body["needsGoogleLink"],
            "unavailable"
        );
        assert_eq!(api.call("email", json!({}), &work).await.status, 403);
        let restored = api
            .call(
                "recover",
                json!({"email":email,"code":code,"newPassword":PASSWORD}),
                "",
            )
            .await;
        assert_eq!(restored.body["user"], "Legacy");
        assert_eq!(api.account(&work).await.body["needsGoogleLink"], "password");
        assert_eq!(api.call("email", json!({}), &work).await.status, 401);
        assert_eq!(
            api.call("email", json!({"password":"wrong"}), &work)
                .await
                .status,
            401
        );
        assert_eq!(
            api.call("email", json!({"password":PASSWORD}), &work)
                .await
                .body["accountId"],
            restored.body["accountId"]
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn granting_admin_between_bootstrap_and_first_gmail_link_requires_password_revalidation() {
    replicas(|db, node, _| async move {
        let api = provider(&node);
        let email = "operator@gmail.com";
        let code = link(&db, email, None).await;
        let first = api
            .call(
                "register",
                json!({"username":"Operator","password":PASSWORD,"emailToken":code}),
                "",
            )
            .await;
        assert_eq!(first.status, 200);
        let gmail = proof("admin-player", email);
        assert!(
            api.account(&gmail)
                .await
                .body
                .get("needsGoogleLink")
                .is_none()
        );
        db.execute(
            "INSERT INTO admin_accounts SELECT owner FROM accounts WHERE email=$1",
            &[&email],
        )
        .await
        .unwrap();
        assert_eq!(api.call("email", json!({}), &gmail).await.status, 401);
        assert_eq!(
            api.account(&gmail).await.body["needsGoogleLink"],
            "password"
        );
        assert_eq!(
            api.call("email", json!({"password":"wrong"}), &gmail)
                .await
                .status,
            401
        );
        assert_eq!(
            api.call("email", json!({"password":PASSWORD}), &gmail)
                .await
                .body["accountId"],
            first.body["accountId"]
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn both_admission_paths_remain_open_after_five_hundred_accounts() {
    replicas(|db, node, _| async move {
        let api = provider(&node);
        db.execute("INSERT INTO accounts(owner,username,recovery,profile) SELECT 'owner-'||n,'player-'||n,'','{}' FROM generate_series(1,500) AS n",&[]).await.unwrap();
        let mail = api
            .call("register", signup(&db, "MailPlayer").await, "")
            .await;
        assert_eq!(mail.status, 200);
        assert_eq!(mail.body["user"], "MailPlayer");
        let google = api
            .call(
                "email",
                json!({"username":"GooglePlayer"}),
                &proof("test-player", "googleplayer@gmail.com"),
            )
            .await;
        assert_eq!(google.status, 200);
        assert_eq!(google.body["user"], "GooglePlayer");
        assert_eq!(
            db.query_one("SELECT count(*) FROM accounts", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            502
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn duplicate_mail_and_case_folded_name_registration_are_serialized_across_replicas() {
    clustered(|db, left, right| async move {
        let (a, b) = (public_site(&left), public_site(&right));
        let email = "shared@example.org";
        let first =
            json!({"username":"One","password":PASSWORD,"emailToken":link(&db,email,None).await});
        let second =
            json!({"username":"Two","password":PASSWORD,"emailToken":link(&db,email,None).await});
        let (one, two) = tokio::join!(
            a.call("register", first, ""),
            b.call("register", second, "")
        );
        let mut codes = [one.status, two.status];
        codes.sort();
        assert_eq!(codes, [200, 409]);
        assert_eq!(
            db.query_one("SELECT email FROM accounts", &[])
                .await
                .unwrap()
                .get::<_, String>(0),
            email
        );
        let survivor = if one.status == 200 { one } else { two };
        let first = survivor.login();
        let next = a
            .call("register", signup(&db, "Other").await, "")
            .await
            .login();
        let (one, two) = tokio::join!(
            a.call(
                "display-name",
                json!({"user":survivor.body["user"],"username":"NewName"}),
                &first
            ),
            b.call(
                "display-name",
                json!({"user":"Other","username":"newname"}),
                &next
            )
        );
        let mut codes = [one.status, two.status];
        codes.sort();
        assert_eq!(codes, [200, 409]);
        assert_eq!(
            db.query(
                "SELECT 1 FROM accounts WHERE lower(username)='newname'",
                &[]
            )
            .await
            .unwrap()
            .len(),
            1
        );
    })
    .await;
}
