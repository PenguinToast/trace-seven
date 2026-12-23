use super::*;
use unicode_normalization::UnicodeNormalization;

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn registration_claims_legacy_guest_matches_revokes_anonymous_tabs_and_rejects_wrong_account()
{
    clustered(|db, left, right| async move {
        let api = local(&left);
        let mut guest = api.guest("", 'a').await;
        let token = "a".repeat(64);
        let animations = json!({"hedge_fund":"Vault lock","sure_gamble":"High cards"});
        db.execute(
            "INSERT INTO player_rewards VALUES ($1,'full_house'),($1,'triple_lock')",
            &[&digest(&token)],
        )
        .await
        .unwrap();
        let id = guest
            .send(
                "solo",
                json!({"side":"corp","runId":"lessons","level":0,"cardAnimations":animations}),
            )
            .await;
        let before = guest.watch(&id).await;
        let mut claimed = data();
        claimed["cardBack"] = "Koi".into();
        claimed["cardAnimations"] = animations;
        claimed["cardStyles"] = json!({"unlocked":["overdrive_probe"],"equipped":["overdrive_probe"]});
        let first = register(api, &db, claimed.clone()).await;
        let cookie = first.login();
        closed(&mut guest).await;
        let (mut rejected, returning) = api.open("", json!({"token":token})).await;
        assert_eq!(returning["auth"], "claimed");
        closed(&mut rejected).await;
        let mut create = signup(&db, "other").await;
        create["token"] = token.into();
        create["data"] = data();
        assert_eq!(api.call("register", create, "").await.status, 409);
        let next = local(&right);
        let mut owner = next.socket(USER, &cookie).await;
        let restored = owner.watch(&id).await;
        assert_eq!(restored["view"], before["view"]);
        assert!(restored.get("cardAnimations").is_none());
        assert_eq!(
            next.account(&cookie).await.body,
            json!({"user":USER,"email":EMAIL,"hasPassword":true,"accountId":first.body["accountId"],"version":1,"data":claimed})
        );
        let mut create = signup(&db, "other").await;
        create["token"] = "b".repeat(64).into();
        create["data"] = json!({});
        let different = next.call("register", create, "").await.login();
        let mut stranger = next.socket("other", &different).await;
        stranger
            .reject("watch", json!({"match":id}), "unavailable")
            .await;
        let (mut rejected, stale) = next.open(&different, json!({"user":USER})).await;
        assert_eq!(stale["auth"], "changed");
        closed(&mut rejected).await;
        assert_eq!(save(next, &different, 1, data()).await.status, 401);
        assert_eq!(next.account(&different).await.body["data"], json!({}));
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn competing_profile_writes_publish_one_revision_only_to_the_owning_devices() {
    clustered(|db, left, right| async move {
        let (a, b) = (local(&left), local(&right));
        let one = register(a, &db, data()).await.login();
        let two = sign_in(b, PASSWORD).await.login();
        let mut first = a.socket(USER, &one).await;
        let mut second = b.socket(USER, &two).await;
        let mut visitor = right.member("Visitor").await.socket().await;
        let room = first
            .send("room", json!({"side":"corp","format":"starter"}))
            .await;
        for tab in [&mut first, &mut second, &mut visitor] {
            inspect(tab, &room).await;
        }
        db.execute(
            "INSERT INTO player_rewards VALUES ($1,'bull_run'),($1,'triple_lock')",
            &[&digest(&"a".repeat(64))],
        )
        .await
        .unwrap();
        let updates = [
            ("Koi", "Vault lock", "30030", 2),
            ("Orbit", "Bull market", "01050", 3),
        ]
        .map(|(back, fx, art, line)| {
            let mut submit = data();
            submit["cardBack"] = back.into();
            submit["cardAnimations"] = json!({"hedge_fund":fx});
            submit["printings"] = json!({"sure_gamble":art});
            submit["campaign"]["line"] = line.into();
            submit
        });
        let (x, y) = tokio::join!(
            save(a, &one, 1, updates[0].clone()),
            save(b, &two, 1, updates[1].clone())
        );
        assert_eq!(outcomes(&x, &y), [200, 409]);
        let (ok, conflict, expected) = if x.status == 200 {
            (x, y, updates[0].clone())
        } else {
            (y, x, updates[1].clone())
        };
        assert_eq!(ok.body["cardAnimationsSaved"], true);
        assert_eq!(ok.body["printingsSaved"], true);
        assert_eq!(conflict.body["data"], expected);
        assert_eq!(conflict.body["version"], 2);
        assert_eq!(save(a, &one, 2, expected.clone()).await.body["version"], 2);
        let mut older = expected.clone();
        for key in ["cardBack", "cardAnimations", "printings"] {
            older.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(save(a, &one, 2, older).await.body["version"], 2);
        let mut bad_back = expected.clone();
        bad_back["cardBack"] = "/custom.webp".into();
        let mut bad_story = data();
        bad_story["campaign"]["number"] = 0.into();
        let mut bad_identity = data();
        bad_identity["custom"]["d".repeat(64)]["identity"] = "cleaver".into();
        for invalid in [bad_back, bad_story, bad_identity] {
            assert_eq!(save(a, &one, 2, invalid).await.status, 400);
        }
        let foreign = Api {
            sent_origin: Some("https://example.org"),
            ..a
        };
        assert_eq!(save(foreign, &one, 2, data()).await.status, 403);
        assert_eq!(b.account(&two).await.body["data"], expected);
        assert_eq!(version(&mut first).await, 2);
        assert_eq!(version(&mut second).await, 2);
        for tab in [&mut first, &mut second, &mut visitor] {
            inspect(tab, &room).await;
            assert!(
                tab.pending()
                    .iter()
                    .all(|v| v.get("profileVersion").is_none())
            );
        }
    })
    .await;
}

async fn recover(api: Api<'_>, code: &Value) -> AccountResponse {
    api.call(
        "recover",
        json!({"email":EMAIL,"code":code,"newPassword":"new station passphrase"}),
        "",
    )
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn logout_only_revokes_the_current_session_while_password_changes_and_recovery_rotate_all_credentials()
 {
    clustered(|db, left, right| async move {
        let (a, b) = (local(&left), local(&right));
        let first = register(a, &db, data()).await;
        let one = first.login();
        let two = sign_in(b, PASSWORD).await.login();
        let mut original = a.socket(USER, &one).await;
        let mut trusted = b.socket(USER, &two).await;
        let room = original
            .send("room", json!({"side":"runner","format":"starter"}))
            .await;
        inspect(&mut trusted, &room).await;
        assert_eq!(
            a.call("logout", json!({"user":USER}), &one).await.status,
            200
        );
        closed(&mut original).await;
        assert_eq!(a.account(&one).await.body["user"], Value::Null);
        assert_eq!(inspect(&mut trusted, &room).await["side"], "runner");
        let renewed = b
            .call("code", json!({"user":USER,"password":PASSWORD}), &two)
            .await;
        assert_eq!(renewed.status, 200);
        assert_eq!(recover(a, &first.body["code"]).await.status, 401);
        let replacement = "night shift nineteen";
        let changed = b
            .call(
                "password",
                json!({"user":USER,"password":PASSWORD,"newPassword":replacement}),
                &two,
            )
            .await;
        assert_eq!(changed.status, 200);
        closed(&mut trusted).await;
        assert!(b.account(&two).await.body["user"].is_null());
        assert_eq!(sign_in(b, PASSWORD).await.status, 401);
        let signed = sign_in(a, replacement).await;
        assert_eq!(signed.status, 200);
        assert_eq!(recover(a, &renewed.body["code"]).await.status, 401);
        let reset = recover(a, &changed.body["code"]).await;
        assert_eq!(reset.status, 200);
        assert!(reset.body["code"].is_string());
        assert_eq!(recover(a, &changed.body["code"]).await.status, 401);
        for prior in [changed, signed] {
            assert!(a.account(&prior.login()).await.body["user"].is_null());
        }
        assert_eq!(b.account(&reset.login()).await.body["data"], data());
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn two_replicas_serialize_profile_revisions_and_only_redeem_a_recovery_code_once() {
    clustered(|db, left, right| async move {
        let (a, b) = (public_site(&left), public_site(&right));
        let created = register(a, &db, json!({})).await;
        let cookie = created.login();
        let mut remote = b.socket(USER, &cookie).await;
        remote
            .send("room", json!({"side":"runner","format":"starter"}))
            .await;
        let change = |line: i32| {
            let mut story = data()["campaign"].clone();
            story["line"] = line.into();
            json!({"campaign":story})
        };
        let (x, y) = tokio::join!(
            save(a, &cookie, 1, change(5)),
            save(b, &cookie, 1, change(6))
        );
        assert_eq!(outcomes(&x, &y), [200, 409]);
        assert_eq!(version(&mut remote).await, 2);
        assert_eq!(save(a, &cookie, 2, change(7)).await.status, 200);
        assert_eq!(version(&mut remote).await, 3);
        let code = &created.body["code"];
        let (x, y) = tokio::join!(recover(a, code), recover(b, code));
        assert_eq!(outcomes(&x, &y), [200, 401]);
        closed(&mut remote).await;
        assert!(b.account(&cookie).await.body["user"].is_null());
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn recovery_budget_is_shared_and_two_successful_logins_only_evict_the_oldest_session() {
    clustered(|db, left, right| async move {
        let (a, b) = (public_site(&left), public_site(&right));
        let original = register(a, &db, json!({})).await.login();
        let mut first = a.socket(USER, &original).await;
        let mut other = b.socket(USER, &original).await;
        let room = first
            .send("room", json!({"side":"runner","format":"starter"}))
            .await;
        inspect(&mut other, &room).await;
        for n in 0..12 {
            let attempt = if n % 2 == 1 { a } else { b };
            assert_eq!(
                attempt
                    .call("recover", json!({"email":EMAIL,"code":""}), "")
                    .await
                    .status,
                401
            );
        }
        let external = Api {
            address: "192.0.2.2",
            ..b
        };
        assert_eq!(
            external
                .call(
                    "recover",
                    json!({"email":"Medic@Example.org","code":""}),
                    ""
                )
                .await
                .status,
            429
        );
        db.batch_execute("INSERT INTO sessions(token,owner,expires) SELECT 'seed-'||n,owner,expires+n*interval '1 microsecond' FROM sessions CROSS JOIN generate_series(1,6) n").await.unwrap();
        let (x, y) = tokio::join!(sign_in(a, PASSWORD), sign_in(b, PASSWORD));
        assert_eq!([x.status, y.status], [200, 200]);
        closed(&mut first).await;
        closed(&mut other).await;
        assert_eq!(
            db.query_one("SELECT count(*) FROM sessions", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            8
        );
        assert!(a.account(&original).await.body["user"].is_null());
        for current in [x, y] {
            assert_eq!(b.account(&current.login()).await.body["user"], USER);
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn password_length_counts_code_points_and_only_new_credentials_normalize_unicode() {
    replicas(|db, node, _| async move {
        let api = local(&node);
        for (pass, status) in [
            ("soleil🐈".to_owned(), 400),
            ("Netrunner1234567".to_owned(), 400),
            ("rêvebleu".nfd().collect(), 200),
        ] {
            let mut registration = signup(&db, USER).await;
            registration["password"] = pass.into();
            registration["token"] = "a".repeat(64).into();
            assert_eq!(api.call("register", registration, "").await.status, status);
        }
        assert_eq!(sign_in(api, "rêvebleu").await.status, 200);
        // Original s1 hash generated independently by Node scryptSync on
        // the NFD form, N=131072, r=8, p=1, 64 bytes and salt "salt".
        let hash = "s1.salt.18120c3f5720486fd9c616439dd664540cc23d48dadb114b407b6906d60bef7e1613cb7a89ce058315588d4e595f43f5f654127bf4863a92840777d7bcc33b60";
        db.execute(
            "UPDATE accounts SET password=$1 WHERE username=$2",
            &[&hash, &USER],
        )
        .await
        .unwrap();
        let old = "rêves oubliés";
        assert_eq!(
            sign_in(api, &old.nfd().collect::<String>()).await.status,
            200
        );
        assert_eq!(sign_in(api, old).await.status, 401);
    })
    .await;
}

fn no_cookie(response: &AccountResponse) {
    assert!(!response.headers.iter().any(|(k, _)| k == "set-cookie"));
}
fn ninety_days(response: &AccountResponse) {
    assert!(
        response.headers.iter().any(
            |(k, v)| k == "set-cookie" && v.split("; ").any(|field| field == "Max-Age=7776000")
        )
    );
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_active_requests_renew_a_session_and_an_idle_tab_closes_at_its_expiry() {
    clustered(|db, left, right| async move {
        let (a, b) = (public_site(&left), public_site(&right));
        let first = register(a, &db, data()).await;
        let active = first.login();
        let identity = json!({"user":USER,"accountId":first.body["accountId"]});
        ninety_days(&first);
        let seconds: i32 = db
            .query_one(
                "SELECT extract(epoch FROM expires-signed_in_at)::integer FROM sessions",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(seconds, 90 * 86400);
        let mut device = a.socket(USER, &active).await;
        let room = device
            .send("room", json!({"side":"runner","format":"starter"}))
            .await;
        assert_eq!(inspect(&mut device, &room).await["side"], "runner");
        drop(device);
        let idle = sign_in(b, PASSWORD).await.login();
        let old = db
            .query(
                "UPDATE sessions SET expires=now()+interval '3 seconds',
               signed_in_at=now()-interval '90 days'+interval '3 seconds'
             RETURNING signed_in_at",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(old.len(), 2);
        let mut local = a.socket(USER, &active).await;
        let mut remote = b.socket(USER, &active).await;
        let mut inactive = b.socket(USER, &idle).await;
        for tab in [&mut local, &mut remote, &mut inactive] {
            assert_eq!(inspect(tab, &room).await["side"], "runner");
        }
        let background = b.call("account?passive", Value::Null, &idle).await;
        assert_eq!(background.body["user"], USER);
        assert_eq!(background.body["data"], first.body["data"]);
        no_cookie(&background);
        let (left, right) = tokio::join!(
            a.call("account?refresh", Value::Null, &active),
            b.call("account?refresh", Value::Null, &active)
        );
        for visit in [&left, &right] {
            assert_eq!(visit.body, identity);
        }
        let renewed = [left, right]
            .into_iter()
            .filter(|v| !v.cookie("__Host-netrunner").is_empty())
            .collect::<Vec<_>>();
        assert_eq!(renewed.len(), 1);
        assert_eq!(renewed[0].login(), active);
        ninety_days(&renewed[0]);
        let reload = a.account(&active).await;
        no_cookie(&reload);
        assert_eq!(reload.body["data"], first.body["data"]);
        let login: std::time::SystemTime = db
            .query_one(
                "SELECT signed_in_at FROM sessions
             WHERE extract(epoch FROM expires-now()) BETWEEN 7775940 AND 7776000",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(old[0].get::<_, std::time::SystemTime>(0), login);
        assert_eq!(closed(&mut inactive).await["reason"], "Session expired");
        let expired = a.call("account?refresh", Value::Null, &idle).await;
        assert_eq!(expired.body, json!({"user":null}));
        no_cookie(&expired);
        assert!(expired.guest().is_empty());
        for tab in [&mut local, &mut remote] {
            assert_eq!(inspect(tab, &room).await["side"], "runner");
        }
    })
    .await;
}
