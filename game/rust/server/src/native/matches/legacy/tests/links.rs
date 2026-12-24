//! Replay links stored in a sealed recording belong to one seat on one
//! branch. Only the separate grant state may change after retirement.
use super::frame;
use crate::native::{recordings::test_archive, testdb};
use serde_json::{Value, json};
use tokio_postgres::Client;

const CORP: &str = "corp-old-000000000000001";
const RUNNER: &str = "runner-old-0000000000001";
const EVIDENCE: &str = "SELECT metadata,payload,replay_links FROM native_archives
                       WHERE kind='match' AND id='recorded'";

fn finished() -> Value {
    json!({
        "id":"recorded","branch":1,"head":2,"revision":2,"winner":"runner",
        "title":"Earlier game","at":1,"version":"old-build","seed":"private-seed",
        "room":"room","votes":[],"shares":[],"replayRevealed":true,
        "seats":{"corp":{"owner":"North","name":"Corp","account":true},
                 "runner":{"owner":"South","name":"Runner","account":true}},
        "replayLinks":{
            "branch":1,
            "corp":{"key":CORP,"perspective":"corp","guests":true},
            "runner":{"key":RUNNER,"perspective":"runner","guests":false}
        }
    })
}

async fn save(db: &Client, game: &Value) {
    let packed = |opening| trace7_archive::native_frame(&frame(opening)).unwrap();
    test_archive(
        db,
        game,
        vec![
            (0, -1, None, packed(true), false),
            (2, 0, Some("corp".into()), packed(false), false),
        ],
    )
    .await;
}

fn target() -> Value {
    json!({"match":"recorded","branch":1})
}

fn watch(key: &str) -> Value {
    // No fields from the link holder can widen the stored perspective.
    json!({"match":"recorded","key":key,"perspective":"omni","formatVersion":3,"stats":true})
}

fn publish(key: &Value, guests: bool) -> Value {
    json!({"match":"recorded","branch":1,"key":key,"perspective":"runner","guests":guests})
}

fn revoke(key: &Value) -> Value {
    json!({"match":"recorded","branch":1,"key":key,"revoke":true})
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn sealed_links_preserve_guest_policy_and_only_the_published_seat() {
    testdb::replicas(|db, left, right| async move {
        let corp = left.peer("North").await;
        let runner = left.peer("South").await;
        let reader = right.peer("Reader").await;
        let guest = right.guest("visitor");
        let game = finished();
        save(&db, &game).await;
        assert_eq!(
            corp.send("replayLink", target()).await,
            game["replayLinks"]["corp"]
        );
        assert_eq!(
            runner.send("replayLink", target()).await,
            game["replayLinks"]["runner"]
        );
        guest.reject("linkedReplay", watch(RUNNER), "Sign in").await;
        guest
            .reject("linkedReplay", watch("unrelated"), "unavailable")
            .await;

        let tape = reader.send("linkedReplay", watch(RUNNER)).await;
        assert_eq!(tape["perspective"], "runner");
        assert_eq!(tape["branch"], 1);
        assert_eq!(
            tape["steps"][1]["move"],
            json!({"kind":"private","actor":"corp"})
        );
        assert!(tape["steps"][0]["board"]["corp"]["hand"][0]["id"].is_null());
        // Even the opposing player receives the published view through this URL.
        assert_eq!(corp.send("linkedReplay", watch(RUNNER)).await, tape);
        let other = guest.send("linkedReplay", watch(CORP)).await;
        assert_eq!(other["perspective"], "corp");
        assert_eq!(
            other["steps"][0]["board"]["corp"]["hand"][0]["id"],
            "private-card"
        );
        for result in [&tape, &other] {
            assert!(result.get("opponentClicks").is_none());
            let text = result.to_string();
            for secret in [
                CORP,
                RUNNER,
                "private-seed",
                "deckOrder",
                "not-a-wire-field",
            ] {
                assert!(!text.contains(secret));
            }
        }
        for op in ["watch", "replay", "replayLink", "setReplayLink"] {
            let mut args = publish(&json!(RUNNER), true);
            args["formatVersion"] = 3.into();
            assert!(
                reader
                    .request(op, args, &format!("private-{op}"))
                    .await
                    .is_err(),
                "{op}"
            );
        }
        for perspective in ["corp", "omni"] {
            let mut expand = publish(&json!(RUNNER), true);
            expand["perspective"] = perspective.into();
            runner.reject("setReplayLink", expand, "own view").await;
        }
        // Visible grant metadata alone must never authorize playback or rotation.
        db.execute(
            "UPDATE native_archives SET payload=set_byte(payload,0,get_byte(payload,0) # 1)
             WHERE kind='match' AND id='recorded'",
            &[],
        )
        .await
        .unwrap();
        guest.reject("linkedReplay", watch(CORP), "recording").await;
        runner.reject("replayLink", target(), "recording").await;
        runner
            .reject("setReplayLink", publish(&json!(RUNNER), true), "recording")
            .await;
        assert!(
            db.query_one(EVIDENCE, &[])
                .await
                .unwrap()
                .get::<_, Option<Value>>(2)
                .is_none()
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn rotated_and_revoked_keys_cannot_be_resurrected_by_retries_or_the_original_document() {
    testdb::replicas(|db, left, right| async move {
        let corp = left.peer("North").await;
        let runner = left.peer("South").await;
        let other_tab = right.resume(&runner);
        let guest = right.guest("visitor");
        save(&db, &finished()).await;
        let original = db.query_one(EVIDENCE, &[]).await.unwrap();
        let rotate = publish(&json!(RUNNER), true);
        let mut stale_branch = rotate.clone();
        stale_branch["branch"] = 0.into();
        runner
            .reject("setReplayLink", stale_branch, "rewound")
            .await;
        let new = runner
            .request("setReplayLink", rotate.clone(), "rotate")
            .await
            .unwrap();
        assert_ne!(new["key"], RUNNER);
        assert_eq!(new["guests"], true);
        assert_eq!(
            other_tab
                .request("setReplayLink", rotate.clone(), "rotate")
                .await
                .unwrap(),
            new
        );
        let key = new["key"].as_str().unwrap();
        assert_eq!(
            guest.send("linkedReplay", watch(key)).await["perspective"],
            "runner"
        );
        runner
            .reject("linkedReplay", watch(RUNNER), "unavailable")
            .await;
        other_tab
            .reject("setReplayLink", revoke(&json!(RUNNER)), "link changed")
            .await;
        corp.reject("setReplayLink", revoke(&new["key"]), "link changed")
            .await;

        assert!(
            runner
                .send("setReplayLink", revoke(&new["key"]))
                .await
                .is_null()
        );
        assert!(other_tab.send("replayLink", target()).await.is_null());
        guest
            .reject("linkedReplay", watch(key), "unavailable")
            .await;
        assert_eq!(
            guest.send("linkedReplay", watch(CORP)).await["perspective"],
            "corp"
        );
        assert!(
            corp.send("setReplayLink", revoke(&json!(CORP)))
                .await
                .is_null()
        );
        // An empty overlay must still supersede both original grants.
        guest
            .reject("linkedReplay", watch(CORP), "unavailable")
            .await;
        runner
            .reject("linkedReplay", watch(RUNNER), "unavailable")
            .await;
        other_tab
            .reject_id("setReplayLink", rotate, "rotate", "link changed")
            .await;
        runner
            .reject("setReplayLink", publish(&new["key"], false), "link changed")
            .await;
        guest
            .reject("setReplayLink", publish(&Value::Null, false), "unavailable")
            .await;
        let fresh = other_tab
            .send("setReplayLink", publish(&Value::Null, false))
            .await;
        assert!(fresh["key"].is_string());
        assert_ne!(fresh["key"], new["key"]);
        assert_ne!(fresh["key"], RUNNER);
        assert_eq!(runner.send("replayLink", target()).await, fresh);
        assert!(corp.send("replayLink", target()).await.is_null());
        corp.reject("linkedReplay", watch(key), "unavailable").await;
        assert_eq!(
            corp.send("linkedReplay", watch(fresh["key"].as_str().unwrap()))
                .await["perspective"],
            "runner"
        );
        guest
            .reject(
                "linkedReplay",
                watch(fresh["key"].as_str().unwrap()),
                "Sign in",
            )
            .await;
        let updated = db.query_one(EVIDENCE, &[]).await.unwrap();
        assert_eq!(original.get::<_, Value>(0), updated.get::<_, Value>(0));
        assert_eq!(original.get::<_, &[u8]>(1), updated.get::<_, &[u8]>(1));
        assert!(updated.get::<_, Option<Value>>(2).is_some());
        let receipts = db
            .query("SELECT result::text FROM receipts", &[])
            .await
            .unwrap();
        assert!(!receipts.iter().any(|row| {
            row.get::<_, Option<&str>>(0)
                .is_some_and(|r| r.contains(key) || r.contains(fresh["key"].as_str().unwrap()))
        }));
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_archive_grant_cannot_outlive_its_branch_deadlines_or_native_replacement() {
    testdb::replicas(|db, left, right| async move {
        let player = left.guest("South");
        let viewer = right.guest("visitor");
        let mut solo = finished();
        solo.as_object_mut().unwrap().remove("room");
        solo["seats"]["corp"] = json!({"owner":"AI","name":"AI","account":false});
        solo["seats"]["runner"]["account"] = false.into();
        solo["guestExpiresAt"] = 9_000_000_000_000i64.into();
        solo["replayLinks"] =
            json!({"branch":1,"runner":{"key":RUNNER,"perspective":"omni","guests":true}});
        save(&db, &solo).await;
        let full = viewer.send("linkedReplay", watch(RUNNER)).await;
        assert_eq!(full["perspective"], "omni");
        assert_eq!(
            full["steps"][0]["board"]["corp"]["deckOrder"],
            json!(["a", "b", "c"])
        );
        for (field, value) in [
            ("branch", json!(2)),
            ("guestExpiresAt", json!(1)),
            ("replayExpiresAt", json!(1)),
            ("replayExpired", json!(true)),
            ("winner", Value::Null),
            ("heist", json!({"job":"lab"})),
        ] {
            let mut blocked = solo.clone();
            blocked[field] = value;
            save(&db, &blocked).await;
            viewer
                .reject("linkedReplay", watch(RUNNER), "unavailable")
                .await;
        }
        save(&db, &solo).await;
        assert_eq!(viewer.send("linkedReplay", watch(RUNNER)).await, full);
        let native = json!({"id":"recorded","at":3,"revision":4,"head":4,"branch":1,"score":{},
            "seed":"different","title":"Current game","winner":"corp",
            "seats":{"corp":{"owner":"AI","name":"AI","account":false},
                     "runner":{"owner":"different","name":"Runner","account":true}}});
        db.execute(
            "INSERT INTO native_matches(id,data,owners,updated)
             VALUES('recorded',$1,ARRAY['different'],3)",
            &[&native],
        )
        .await
        .unwrap();
        viewer
            .reject("linkedReplay", watch(RUNNER), "unavailable")
            .await;
        player.reject("replayLink", target(), "unavailable").await;
        player
            .reject("setReplayLink", revoke(&json!(RUNNER)), "unavailable")
            .await;
        assert!(
            db.query_one(EVIDENCE, &[])
                .await
                .unwrap()
                .get::<_, Option<Value>>(2)
                .is_none()
        );
    })
    .await;
}
