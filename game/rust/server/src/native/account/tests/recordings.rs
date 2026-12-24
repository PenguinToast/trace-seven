//! Registration may change a guest's name and access deadline. Only the
//! owner digest authorizes the recording, including a position in a report.
use super::{browser::*, *};
use crate::native::{matches::archive_frame, recordings::test_archive};

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn claimed_archive_keeps_its_signed_seat_and_read_only_report_source() {
    kdf::replicas(|db, left, right| async move {
        let a = public_site(&left);
        let b = public_site(&right);
        let guest = a.account("").await.guest();
        let owner = digest(&format!(
            "guest\0{ORIGIN}\0{}",
            guest.split_once('=').unwrap().1
        ));
        let source = json!({
            "id":"recorded","at":8,"branch":1,"head":2,"revision":2,"version":"old-build",
            "title":"Guest game","winner":"runner","votes":[],"shares":[],
            "guestExpiresAt":9_000_000_000_000i64,"seed":"private-seed",
            "seats":{"corp":{"owner":"AI","name":"Corp","account":false},
                     "runner":{"owner":owner,"name":"Guest","account":false}}
        });
        let frame = |opening| trace7_archive::native_frame(&archive_frame(opening)).unwrap();
        let frames = vec![
            (0, -1, None, frame(true), false),
            (2, 0, Some("corp".to_owned()), frame(false), false),
        ];
        let mut expired = source.clone();
        expired["id"] = "expired".into();
        expired["guestExpiresAt"] = 1.into();
        test_archive(&db, &expired, frames.clone()).await;
        test_archive(&db, &source, frames).await;
        let evidence = "SELECT metadata,payload,retained,reported,xmin::text FROM native_archives
                        WHERE kind='match' AND id='recorded'";
        let signed = db.query_one(evidence, &[]).await.unwrap();
        db.execute(
            "INSERT INTO player_rewards(owner,id) VALUES($1,'bull_run')",
            &[&owner],
        )
        .await
        .unwrap();
        let mut anonymous = a.guest(&guest, 'a').await;
        let before = anonymous.watch(&source["id"]).await;
        assert_eq!(before["view"]["side"], "runner");
        assert!(before["brief"]["guestExpiresAt"].is_number());
        let name = "NewPlayer";
        let login = b
            .call("register", signup(&db, name).await, &guest)
            .await
            .login();
        let claimed = db.query_one(evidence, &[]).await.unwrap();
        let projection = db
            .query_one(
                "SELECT c,r,data::jsonb,(summary).guest_expires IS NULL,
                    (summary).search LIKE '%@NewPlayer%',
                    pg_relation_is_updatable('archived_matches'::regclass,true)=0
             FROM archived_matches WHERE id='recorded'",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(projection.get::<_, &str>(0), "AI");
        assert_eq!(projection.get::<_, &str>(1), owner);
        assert!(projection.get::<_, bool>(3) && projection.get::<_, bool>(4));
        assert!(
            projection.get::<_, bool>(5),
            "the archive projection must be read-only"
        );
        let mut expected = source.clone();
        expected.as_object_mut().unwrap().remove("guestExpiresAt");
        expected["seats"]["runner"]["account"] = true.into();
        expected["seats"]["runner"]["name"] = name.into();
        assert_eq!(projection.get::<_, Value>(2), expected);
        let mut player = a.socket(name, &login).await;
        let after = player.watch(&source["id"]).await;
        assert_eq!(before["view"], after["view"]);
        assert!(after["brief"].get("guestExpiresAt").is_none());
        assert!(!after.to_string().contains("private"));
        let report = |id: &str, side: &str| {
            json!({
                "page":"table","width":390,"height":844,"description":"Unexpected outcome",
                "position":{"match":id,"branch":1,"step":2,"perspective":side}
            })
        };
        let payload = report("recorded", "runner");
        let outsider = right.peer("Guest").await;
        outsider
            .reject("reportBug", payload.clone(), "unavailable")
            .await;
        player
            .reject("reportBug", report("expired", "runner"), "unavailable")
            .await;
        player
            .reject("reportBug", report("recorded", "corp"), "unavailable")
            .await;
        let id = player.send("reportBug", payload.clone()).await;
        let row = db
            .query_one(
                "SELECT reporter,context->'position' FROM admin_reports WHERE id=$1",
                &[&id.as_str().unwrap()],
            )
            .await
            .unwrap();
        assert_eq!(
            row.get::<_, &str>(0),
            digest(&format!("bug-report:{owner}"))
        );
        assert_eq!(
            row.get::<_, Value>(1),
            json!({"match":"recorded","step":2,"branch":1,
            "revision":2,"side":"runner","perspective":"runner"})
        );
        // An existing native match supersedes the archive even when its new
        // owner cannot be reached and the old report remains on file.
        db.batch_execute(
            "INSERT INTO native_matches(id,data,owners,updated)
            VALUES('recorded','{}',ARRAY['unrelated'],1)",
        )
        .await
        .unwrap();
        player.reject("reportBug", payload, "unavailable").await;
        player
            .reject("watch", json!({"match":"recorded"}), "unavailable")
            .await;
        let read = db.query_one(evidence, &[]).await.unwrap();
        assert_eq!(read.get::<_, &str>(4), claimed.get::<_, &str>(4));
        assert_eq!(read.get::<_, Value>(0), signed.get::<_, Value>(0));
        assert_eq!(read.get::<_, &[u8]>(1), signed.get::<_, &[u8]>(1));
        assert_eq!(read.get::<_, Vec<i32>>(2), [0, 2]);
        assert!(read.get::<_, Vec<i32>>(3).is_empty());
        let rewards: Vec<String> = db
            .query_one(
                "SELECT array_agg(id) FROM player_rewards WHERE owner=$1",
                &[&owner],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(rewards, ["bull_run"]);
    })
    .await;
}
