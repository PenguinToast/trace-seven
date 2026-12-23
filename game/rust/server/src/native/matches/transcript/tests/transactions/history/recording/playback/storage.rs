//! Committed publications and authenticated reads must describe the same
//! logical move, even if another worker saw a speculative revision first.
use super::*;
use crate::native::matches::{self, Match};

async fn counts(db: &Client, s: &Session) -> (i64, i64) {
    let row=db.query_one("SELECT (SELECT count(*) FROM native_matches WHERE id=$1),(SELECT count(*) FROM native_steps WHERE id=$1)",&[&s.0]).await.unwrap();
    (row.get(0), row.get(1))
}

// moveStorage:104
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn holding_out_of_turn_reuses_the_offer_and_recorded_parent_until_the_next_decision() {
    testdb::replicas(|db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let s = Session(starter(&c, &r).await);
        s.act(&c, "keep").await;
        let offered = s.watch(&r).await;
        let keep = s.stamp(&offered, json!({"key":Session::key(&offered,"keep")}));
        let get_parent = || async {
            db.query_one(
                "SELECT frame FROM native_steps WHERE id=$1 AND rev=1",
                &[&s.0],
            )
            .await
            .unwrap()
            .get::<_, Vec<u8>>(0)
        };
        let first = get_parent().await;
        db.execute(
            "UPDATE native_matches SET data=data||'{\"version\":\"earlier\"}'::jsonb WHERE id=$1",
            &[&s.0],
        )
        .await
        .unwrap();
        c.send("move", s.stamp(&s.watch(&c).await, json!({"key":"hold"})))
            .await;
        let waiting = get_match(&db, &s).await;
        assert_eq!(waiting.option("version"), "earlier");
        assert_eq!(waiting.head, 1);
        assert_eq!(json!(waiting.pending_timing)[Corp as usize]["hold"], true);
        assert_eq!(get_parent().await, first);
        Match::forget_cached_heads(&s.0);
        r.send("move", keep).await;
        let moved = get_match(&db, &s).await;
        assert!(moved.pending_timing.is_none());
        assert_eq!(moved.head, 2);
        assert_eq!(get_parent().await, first);
        let (game, head) = moved.position(&db, moved.head).await.unwrap();
        assert_eq!(head.test_frame().parent(), Some(1));
        let warm = s.watch(&c).await;
        assert_eq!(warm["view"], moved.snapshot(&game, &head, Corp)["view"]);
        Match::forget_cached_heads(&s.0);
        assert_eq!(s.watch(&right.resume(&c)).await, warm);
    })
    .await;
}

// moveStorage:132
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn one_new_link_publishes_only_after_commit_and_a_failed_receipt_rolls_back_the_whole_move() {
    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let c = left.peer("first").await;
            let r = right.peer("second").await;
            let s = Session(starter(&c, &r).await);
            let opening = s.watch(&c).await;
            let args = s.stamp(&opening, json!({"key":Session::key(&opening,"keep")}));
            let tx = db.transaction().await.unwrap();
            let mut update = Box::pin(matches::handle(&tx, &c.identity, "move", &args))
                .await
                .unwrap();
            left.0.portraits.attach(&tx, &mut update).await.unwrap();
            assert_eq!(s.watch(&c).await, opening);
            tx.commit().await.unwrap();
            let published = delivered(update.notifications, "first", &opening);
            assert_eq!(published, s.watch(&right.resume(&c)).await);
            let m = get_match(&db, &s).await;
            let (_, point) = m.position(&db, m.head).await.unwrap();
            assert!(point.progress.is_some());
            assert_eq!(point.parent, 0);
            assert_eq!(point.decision.as_ref().unwrap().by, Corp);
            assert_eq!(point.test_frame().step(), 1);
            assert_eq!(counts(&db, &s).await, (1, 2));
            let before = s.watch(&r).await;
            let args = s.stamp(&before, json!({"key":Session::key(&before,"keep")}));
            let tx = db.transaction().await.unwrap();
            let next = Box::pin(matches::handle(&tx, &r.identity, "move", &args))
                .await
                .unwrap();
            assert_eq!(delivered(next.notifications, "second", &before)["step"], 2);
            assert_eq!(s.watch(&r).await, before);
            // A receipt write fault aborts the transaction after the new head
            // has already been materialized and the reply prepared.
            assert!(
                tx.batch_execute("DO $$ BEGIN RAISE EXCEPTION 'receipt failed'; END $$")
                    .await
                    .is_err()
            );
            tx.rollback().await.unwrap();
            assert_eq!(counts(&db, &s).await, (1, 2));
            assert_eq!(published, s.watch(&c).await);
            assert_eq!(before, s.watch(&r).await);
            assert!(get_match(&db, &s).await.position(&db, 2).await.is_err());
        })
    })
    .await;
}

// moveStorage:173
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn confirmed_finish_matches_a_cold_private_and_observer_read_and_rechecks_coaching_access() {
    testdb::replicas(|db, left, right| {
        Box::pin(async move {
            let c = left.peer("first").await;
            let r = left.peer("second").await;
            let coach = right.peer("third").await;
            let s = super::super::spectating::table(
                &c,
                &r,
                json!({"private":true,"spectators":true,"fullInfo":true}),
            )
            .await;
            let opening = s.watch(&r).await;
            let mut pushed = r
                .publish("move", s.stamp(&opening, json!({"key":"concede"})))
                .await;
            let first = pushed.remove(
                pushed
                    .iter()
                    .position(|n| matches!(n,Notice::Seat(snapshot) if snapshot.owner() == "first"))
                    .unwrap(),
            );
            let corp = delivered(vec![first], "first", &opening);
            let runner = delivered(pushed, "second", &opening);
            assert_eq!(corp["view"]["winner"], "corp");
            assert!(runner["view"].get("stops").is_none());
            let saved = get_match(&db, &s).await;
            let (_, point) = saved.position(&db, saved.head).await.unwrap();
            let public = point.perspective("public").unwrap();
            let omni = point.perspective("omni").unwrap();
            for seat in ["corp", "runner"] {
                assert!(public[seat]["hand"][0]["id"].is_null());
                assert!(omni[seat]["hand"][0]["id"].is_string());
            }
            let grant = json!({"match":s.0,"perspective":"omni","fullKey":opening["fullKey"]});
            coach.send("spectate", grant.clone()).await;
            Match::forget_cached_heads(&s.0);
            assert_eq!(s.watch(&right.resume(&c)).await, corp);
            assert_eq!(s.watch(&right.resume(&r)).await, runner);
            let cold = get_match(&db, &s).await;
            assert_eq!(json!(cold), json!(saved));
            let (_, again) = cold.position(&db, cold.head).await.unwrap();
            assert_eq!(again.perspective("public").unwrap(), public);
            assert_eq!(again.perspective("omni").unwrap(), omni);
            db.execute(
                "UPDATE native_matches SET data=data-'fullKey' WHERE id=$1",
                &[&s.0],
            )
            .await
            .unwrap();
            assert_eq!(get_match(&db, &s).await.revision, cold.revision);
            assert!(
                coach
                    .request("spectate", grant, "expired-grant")
                    .await
                    .is_err()
            );
        })
    })
    .await;
}

// moveStorage:205
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn stale_moves_cannot_recreate_a_deleted_table_or_leave_a_cached_orphan() {
    testdb::replicas(|mut db, left, _| {
        Box::pin(async move {
            let c = left.peer("first").await;
            let r = left.peer("second").await;
            let s = Session(starter(&c, &r).await);
            let opening = s.watch(&c).await;
            let args = s.stamp(&opening, json!({"key":Session::key(&opening,"keep")}));
            let m = get_match(&db, &s).await;
            db.execute("DELETE FROM native_matches WHERE id=$1", &[&s.0])
                .await
                .unwrap();
            assert_eq!(counts(&db, &s).await, (0, 0));
            assert!(c.request("move", args, "after-delete").await.is_err());
            assert!(m.position(&db, 0).await.is_err());
            let tx = db.transaction().await.unwrap();
            assert!(m.persist(&tx).await.is_err());
            tx.rollback().await.unwrap();
            assert_eq!(counts(&db, &s).await, (0, 0));
        })
    })
    .await;
}
