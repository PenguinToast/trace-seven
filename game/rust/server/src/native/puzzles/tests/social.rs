//! tests/server/puzzleSocial.test.ts
use super::session::*;
use crate::native::commands::Error;
use tokio::time::{Duration, sleep, timeout};

const POST: &str = "postPuzzleComment";
const DELETE: &str = "deletePuzzleComment";
const PAGE: &str = "puzzleComments";

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn changing_publication_retires_comments_without_revoking_an_existing_attempt() {
    replicas(async |db, left, right| {
        let guest = left.guest("guest");
        let author = left.peer("author").await;
        let player = right.peer("player").await;
        let mut p = definition(&db, OFFICIAL).await;
        let draft = create(&author, &p).await;
        let shared = publish(&author, &draft, "public").await;
        let puzzle = &shared["publication"]["id"];
        let query = json!({"puzzle":puzzle});
        player.send("solo", query.clone()).await;
        for _ in 0..2 {
            player
                .request(
                    POST,
                    json!({"puzzle":puzzle,"text":"My first solve!"}),
                    "retry",
                )
                .await
                .unwrap();
        }
        let args = json!({"puzzles":[puzzle]});
        let stats = guest.send("puzzleStats", args.clone()).await;
        assert_eq!(stats[puzzle.as_str().unwrap()]["comments"], 1);
        assert!(!stats.to_string().contains("My first solve!"));
        let row = &guest.send(PAGE, query.clone()).await["comments"][0];
        assert_eq!(row["name"], "player");
        assert_eq!(row["canDelete"], false);
        assert!(row.get("owner").is_none());
        guest
            .reject(POST, json!({"puzzle":puzzle,"text":"hello"}), "Sign in")
            .await;
        author
            .send(DELETE, json!({"puzzle":puzzle,"n":row["n"]}))
            .await;
        author
            .send(POST, json!({"puzzle":puzzle,"text":"Author tip"}))
            .await;
        let tip = &player.send(PAGE, query.clone()).await["comments"][0];
        assert_eq!(tip["author"], true);
        assert_eq!(tip["canDelete"], false);
        player
            .reject(
                DELETE,
                json!({"puzzle":puzzle,"n":tip["n"],"author":true}),
                "available",
            )
            .await;
        let link = publish(&author, &shared, "link").await;
        assert_eq!(
            player.send("communityPuzzle", query.clone()).await["public"],
            false
        );
        assert_eq!(player.send("puzzleStats", args).await, json!({}));
        for op in [PAGE, POST] {
            player
                .reject(
                    op,
                    json!({"puzzle":puzzle,"text":"Hidden","puzzleKey":link["publication"]["key"]}),
                    "available",
                )
                .await;
        }
        p["title"] = "Revised".into();
        let changed = author.send("savePuzzleDraft", edit(&link, &p)).await;
        let edition = &publish(&author, &changed, "public").await["publication"]["id"];
        assert_ne!(edition, puzzle);
        assert_eq!(posted(&db, puzzle).await, 0);
        assert_eq!(
            guest.send(PAGE, json!({"puzzle":edition})).await,
            json!({"comments":[],"more":false})
        );
        assert_eq!(player.send("communityPuzzle", query).await["public"], false);
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn paginated_comments_keep_the_cursor_and_recheck_admin_membership_and_rate_limits() {
    replicas(async |db, left, _| {
        let writer = left.peer("writer").await;
        let reader = left.peer("reader").await;
        db.execute("INSERT INTO puzzle_comments(puzzle,owner,text,created_at) SELECT $1,'writer',i::text,now()-interval '1 day' FROM generate_series(1,26) i ORDER BY i",&[&OFFICIAL]).await.unwrap();
        let first = reader.send(PAGE, json!({"puzzle":OFFICIAL})).await;
        assert_eq!(first["more"], true);
        let rows = first["comments"].as_array().unwrap();
        assert_eq!(rows.len(), 25);
        writer
            .send(POST, json!({"puzzle":OFFICIAL,"text":"New comment"}))
            .await;
        let before = &rows.last().unwrap()["n"];
        let query = json!({"puzzle":OFFICIAL,"before":before});
        let rest = reader.send(PAGE, query.clone()).await;
        assert_eq!(rest["comments"].as_array().unwrap().len(), 1);
        assert_eq!(rest["comments"][0]["text"], "1");
        assert_eq!(rest["more"], false);
        writer
            .send(DELETE, json!({"puzzle":OFFICIAL,"n":before}))
            .await;
        db.batch_execute(
            "INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='reader'",
        )
        .await
        .unwrap();
        assert_eq!(
            reader.send(PAGE, query).await["comments"][0]["canDelete"],
            true
        );
        reader
            .send(
                DELETE,
                json!({"puzzle":OFFICIAL,"n":rest["comments"][0]["n"]}),
            )
            .await;
        db.batch_execute("DELETE FROM admin_accounts")
            .await
            .unwrap();
        reader
            .reject(
                DELETE,
                json!({"puzzle":OFFICIAL,"n":rows[0]["n"]}),
                "available",
            )
            .await;
        for i in 0..4 {
            writer
                .send(
                    POST,
                    json!({"puzzle":OFFICIAL,"text":format!("Comment {i}")}),
                )
                .await;
        }
        writer
            .reject(
                POST,
                json!({"puzzle":"branch-office","text":"Another"}),
                "wait",
            )
            .await;
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn concurrent_draft_deletion_locks_the_revision_and_retires_comments_once() {
    replicas(async |db, left, right| {
        let author = left.peer("author").await;
        let other = right.peer("reader").await;
        let second = right.resume(&author);
        let created = create(&author, &definition(&db, OFFICIAL).await).await;
        let shared = publish(&author, &created, "public").await;
        let puzzle = &shared["publication"]["id"];
        other
            .send(POST, json!({"puzzle":puzzle,"text":"A clue"}))
            .await;
        let op = "deletePuzzleDraft";
        other
            .reject(op, json!({"draft":shared["id"]}), "no longer available")
            .await;
        author
            .reject(op, address(&created), "This draft changed")
            .await;
        author
            .reject(
                op,
                json!({"draft":shared["id"],"revision":shared["revision"].to_string()}),
                "This draft changed",
            )
            .await;
        assert_eq!(
            other.send(PAGE, json!({"puzzle":puzzle})).await["comments"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let remove = || author.request(op, address(&shared), "retire");
        let (a, b) = tokio::join!(remove(), second.request(op, address(&shared), "retire"));
        for reply in [a, b, remove().await] {
            assert_eq!(reply.unwrap(), Value::Null);
        }
        author
            .reject_id(op, address(&created), "retire", "Request ID already used")
            .await;
        assert_eq!(posted(&db, puzzle).await, 0);
        assert_eq!(author.send("puzzleDrafts", json!({})).await, json!([]));
        other
            .reject(
                POST,
                json!({"puzzle":puzzle,"text":"Late clue"}),
                "no longer available",
            )
            .await;
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn replica_receipts_prevent_reposting_and_cannot_bypass_session_revocation() {
    replicas(async |db, left, right| {
        let a = left.peer("writer").await;
        let b = right.resume(&a);
        let fields = json!({"puzzle":OFFICIAL,"text":"  One\n\tcomment  "});
        let (x, y) = tokio::join!(
            a.request(POST, fields.clone(), "once"),
            b.request(POST, fields.clone(), "once")
        );
        assert_eq!([x.unwrap(), y.unwrap()], [Value::Null, Value::Null]);
        let rows = db
            .query("SELECT text FROM puzzle_comments", &[])
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get::<_, String>(0), "One\n\tcomment");
        a.reject_id(
            POST,
            json!({"puzzle":OFFICIAL,"text":""}),
            "once",
            "Request ID already used",
        )
        .await;
        let mut old = fields.clone();
        old["connectionId"] = "old".into();
        b.reject_id(POST, old, "missing", "confirm the previous request")
            .await;
        for text in [
            "  ".into(),
            "hidden\u{202e}".into(),
            "a\0b".into(),
            "🂡".repeat(251),
        ] {
            a.reject(
                POST,
                json!({"puzzle":OFFICIAL,"text":text}),
                "Enter a message",
            )
            .await;
        }
        assert_eq!(
            db.query("SELECT 1 FROM receipts", &[]).await.unwrap().len(),
            1
        );
        db.batch_execute("DELETE FROM sessions WHERE owner='writer'")
            .await
            .unwrap();
        assert!(matches!(
            b.request(POST, fields, "once").await,
            Err(Error::Expired)
        ));
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn disconnect_while_the_receipt_is_blocked_rolls_back_the_comment_and_the_receipt() {
    replicas(async |mut db, left, _| {
        let writer = left.peer("writer").await;
        writer.send("roomDefaults", json!({})).await;
        let tx = db.transaction().await.unwrap();
        tx.batch_execute("LOCK TABLE receipts IN SHARE MODE")
            .await
            .unwrap();
        let disconnect = async {
            timeout(Duration::from_secs(5),async {
                    while tx.query("SELECT 1 FROM pg_locks WHERE relation='receipts'::regclass AND mode='RowExclusiveLock' AND NOT granted",&[]).await.unwrap().is_empty() {
                        sleep(Duration::from_millis(10)).await;
                    }
                }).await.expect("the command did not reach the receipt write");
            writer.disconnect();
            tx.rollback().await.unwrap();
        };
        let send = writer.request(
            POST,
            json!({"puzzle":OFFICIAL,"text":"Cancelled"}),
            "pending",
        );
        let (result, ()) = tokio::join!(send, disconnect);
        assert!(matches!(result, Err(Error::Expired)));
        db.query("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':receipts:' || owner, 0)) FROM accounts WHERE username='writer'",&[]).await.unwrap();
        for sql in ["SELECT 1 FROM receipts", "SELECT 1 FROM puzzle_comments"] {
            assert!(db.query(sql, &[]).await.unwrap().is_empty());
        }
    })
    .await;
}
