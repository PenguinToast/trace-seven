//! The replay deadline closes reads immediately. Retirement may then remove
//! the entire tree while retaining only the last accepted result and counts.
use super::*;
use crate::native::{
    matches::{
        Match,
        retention::{backfill_totals, maintain_at},
        store,
    },
    now,
};

const DAY: u64 = 86_400_000;

async fn raw(db: &Client, s: &Session) -> Value {
    db.query_one("SELECT data FROM native_matches WHERE id=$1", &[&s.0])
        .await
        .unwrap()
        .get(0)
}
async fn saved_steps(db: &Client, s: &Session) -> i64 {
    db.query_one("SELECT count(*) FROM native_steps WHERE id=$1", &[&s.0])
        .await
        .unwrap()
        .get(0)
}
async fn scan(db: &mut Client, s: &Session) -> (i32, Value) {
    let tx = db.transaction().await.unwrap();
    let m = Match::load(&tx, &s.0, "first", false).await.unwrap();
    (m.branch, m.match_totals(&tx).await.unwrap())
}
async fn clear_counts(db: &Client, s: &Session) {
    db.execute(
        "UPDATE native_matches SET data=data-'scorecard' WHERE id=$1",
        &[&s.0],
    )
    .await
    .unwrap();
    Match::forget_cached_heads(&s.0);
}

async fn private_finish(db: &Client) {
    db.execute("UPDATE accounts SET auto_share_replay=false", &[])
        .await
        .unwrap();
}

// replayRetention:11
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn expired_recording_closes_both_players_the_pending_vote_and_spectators_before_cleanup() {
    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let c = left.peer("first").await;
            let r = right.peer("Rook").await;
            let guest = right.peer("viewer").await;
            private_finish(&db).await;
            let room = c
                .send(
                    "room",
                    json!({"format":"starter","side":"corp","private":false,"spectators":true}),
                )
                .await;
            r.send("join", json!({"room":room,"side":"runner","name":"Rook"}))
                .await;
            for peer in [&c, &r] {
                peer.send("ready", json!({"room":room,"ready":true,"spectators":true}))
                    .await;
            }
            let s = Session(
                c.send("inspect", json!({"room":room})).await["match"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
            );
            let before = now();
            s.act(&c, "concede").await;
            let done = s.watch(&c).await;
            let end = done["brief"]["replayExpiresAt"].as_u64().unwrap();
            assert!((before + 90 * DAY..=now() + 90 * DAY).contains(&end));
            r.send("chat", json!({"match":s.0,"text":"Good game"}))
                .await;
            c.send("log", s.stamp(&done, json!({}))).await;
            c.send("rewind", s.stamp(&done, json!({"to":0}))).await;
            let pending = s.watch(&r).await;
            assert_eq!(pending["brief"]["replayExpiresAt"], end);
            let at = now();
            db.execute(
                "UPDATE native_matches SET data=jsonb_set(data,'{replayExpiresAt}',$2) WHERE id=$1",
                &[&s.0, &json!(at)],
            )
            .await
            .unwrap();
            for op in ["replay", "log", "watch", "history", "share", "rewind"] {
                let mut args = json!({});
                if op == "replay" {
                    args["perspective"] = "corp".into();
                }
                if op == "rewind" {
                    args["to"] = 0.into();
                }
                c.reject(op, s.stamp(&pending, args), "expired").await;
            }
            r.reject(
                "answer",
                s.stamp(
                    &pending,
                    json!({"agree":true,"proposal":pending["rewind"]["proposal"]}),
                ),
                "expired",
            )
            .await;
            guest
                .reject(
                    "spectate",
                    json!({"match":s.0,"perspective":"public"}),
                    "Table unavailable",
                )
                .await;
            assert_eq!(saved_steps(&db, &s).await, 2);
            maintain_at(&mut db, &s.0, at).await.unwrap();
            Match::forget_cached_heads(&s.0);
            right
                .resume(&c)
                .reject("watch", json!({"match":s.0}), "expired")
                .await;
            let result = &store::lobby(&db, "first").await.unwrap()[0];
            assert_eq!(result["replayExpired"], true);
            assert_eq!(result["opponent"]["name"], "Rook");
            assert_eq!(result["totals"]["corp"]["basicCredit"], 0);
            for key in [
                "id",
                "title",
                "at",
                "winner",
                "reason",
                "score",
                "identities",
                "totals",
            ] {
                assert_eq!(result[key], done["brief"][key], "{key}");
            }
            let data = raw(&db, &s).await;
            assert!(data["seed"].as_str().unwrap_or_default().is_empty());
            assert!(data["messages"].is_null() && data["rewind"].is_null());
            // The retained Rust seat includes the same two public fields
            // as the scorecard. No list, deck name, printing or registration
            // can survive removal of the replay.
            for side in ["corp", "runner"] {
                assert_eq!(
                    data["seats"][side]["deck"],
                    json!({
                        "identity":result["identities"][side], "format":result["deckFormats"][side],
                    })
                );
            }
            assert_eq!(data["lastActiveAt"], end - 90 * DAY);
            assert_eq!(data["publicSeats"], true);
            assert_eq!(saved_steps(&db, &s).await, 0);
            assert!(
                db.query_opt(
                    "SELECT 1 FROM native_rooms WHERE id=$1",
                    &[&room.as_str().unwrap()]
                )
                .await
                .unwrap()
                .is_none()
            );
        })
    })
    .await;
}

// replayRetention:59
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn alternating_writer_totals_equal_a_cold_journal_scan() {
    testdb::replicas(|mut db, left, right| {
        Match::isolated_heads(async move {
            let c = left.peer("first").await;
            let r = right.peer("second").await;
            let s = Session(starter(&c, &r).await);
            let other = right.resume(&c);
            s.watch(&other).await;
            s.act(&c, "keep").await;
            s.act(&r, "keep").await;
            s.act(&c, "draw").await;
            s.act(&other, "credit").await;
            s.act(&c, "concede").await;
            let card = raw(&db, &s).await["scorecard"].clone();
            assert_eq!(card["totals"]["corp"]["draws"], 2);
            assert_eq!(card["totals"]["corp"]["basicCredit"], 1);
            for peer in [&c, &r] {
                assert_eq!(s.watch(peer).await["brief"]["totals"], card["totals"]);
            }
            clear_counts(&db, &s).await;
            assert_eq!(scan(&mut db, &s).await, (0, card["totals"].clone()));
        })
    })
    .await;
}

// replayRetention:85
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn two_warm_rewinds_remove_both_discarded_draws_from_the_surviving_line() {
    testdb::replicas(|mut db, left, _| {
        Match::isolated_heads(async move {
            let c = left.peer("first").await;
            let r = left.peer("second").await;
            let s = Session::kept(&c, &r).await;
            let start = head(&db, &s).await;
            s.act(&c, "draw").await;
            let after = head(&db, &s).await;
            s.act(&c, "credit").await;
            super::branches::rewind(&s, &c, &r, after).await;
            s.act(&c, "draw").await;
            super::branches::rewind(&s, &c, &r, start).await;
            s.act(&c, "credit").await;
            s.act(&c, "concede").await;
            let card = raw(&db, &s).await["scorecard"].clone();
            assert_eq!(card["branch"], 2);
            assert_eq!(card["totals"]["corp"]["basicDraw"], 0);
            assert_eq!(card["totals"]["corp"]["basicCredit"], 1);
            clear_counts(&db, &s).await;
            assert_eq!(scan(&mut db, &s).await, (2, card["totals"].clone()));
        })
    })
    .await;
}

// replayRetention:121
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_cold_backfill_must_compare_the_finished_branch_before_saving() {
    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let c = left.peer("first").await;
            let r = right.peer("second").await;
            private_finish(&db).await;
            let s = Session::kept(&c, &r).await;
            let start = head(&db, &s).await;
            Match::forget_cached_heads(&s.0);
            s.act(&c, "draw").await;
            s.act(&c, "concede").await;
            assert!(raw(&db, &s).await["scorecard"].is_null());
            let (old, first) = scan(&mut db, &s).await;
            assert_eq!(first["corp"]["basicDraw"], 1);
            super::branches::rewind(&s, &c, &r, start).await;
            s.act(&c, "credit").await;
            s.act(&c, "concede").await;
            let next = raw(&db, &s).await;
            backfill_totals(&db, &s.0, old, &first).await.unwrap();
            assert!(raw(&db, &s).await["scorecard"].is_null());
            let (branch, counts) = scan(&mut db, &s).await;
            assert_ne!(old, branch);
            backfill_totals(&db, &s.0, branch, &counts).await.unwrap();
            backfill_totals(&db, &s.0, branch, &first).await.unwrap();
            assert_eq!(
                raw(&db, &s).await["scorecard"],
                json!({"branch":branch,"totals":counts})
            );
            maintain_at(&mut db, &s.0, next["replayExpiresAt"].as_u64().unwrap())
                .await
                .unwrap();
            for owner in ["first", "second"] {
                let game = &store::lobby(&db, owner).await.unwrap()[0];
                assert_eq!(game["replayExpired"], true);
                assert_eq!(game["totals"]["corp"]["basicDraw"], 0);
                assert_eq!(game["totals"]["corp"]["basicCredit"], 1);
                assert_eq!(game["totals"]["corp"]["draws"], 1);
            }
        })
    })
    .await;
}

// replayRetention:164
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_accepted_rewind_cancels_the_old_expiry_without_leaking_an_orphan_or_deleting_a_reused_room()
 {
    testdb::replicas(|mut db,left,right|Box::pin(async move{
        let c=left.peer("first").await;
        let r=right.peer("second").await;
        private_finish(&db).await;
        let s=Session(starter(&c,&r).await);
        s.act(&c,"concede").await;
        let game=raw(&db,&s).await;
        // An older result without a deadline gets a single grace period.
        // Sweep again with an open vote to exercise the expiry race.
        let deadline=now()+DAY;
        db.execute("UPDATE native_matches SET data=data-'replayExpiresAt' WHERE id=$1",&[&s.0]).await.unwrap();
        maintain_at(&mut db,&s.0,deadline-90*DAY).await.unwrap();
        maintain_at(&mut db,&s.0,now()).await.unwrap();
        let initial=raw(&db,&s).await;
        assert_eq!(initial["replayExpiresAt"],deadline);
        assert_eq!(initial["seats"],game["seats"]);
        c.send("rewind",s.stamp(&s.watch(&c).await,json!({"to":0}))).await;
        let pending=s.watch(&r).await;
        let args=s.stamp(&pending,json!({"agree":true,"proposal":pending["rewind"]["proposal"]}));
        let mut other=right.0.accounts.acquire().await.unwrap();
        let tx=other.transaction().await.unwrap();
        Box::pin(crate::native::matches::handle(&tx,&r.identity,"answer",&args)).await.unwrap();
        maintain_at(&mut db,&s.0,deadline).await.unwrap();
        assert_eq!(saved_steps(&db,&s).await,2);
        tx.commit().await.unwrap();
        maintain_at(&mut db,&s.0,deadline).await.unwrap();
        let open=raw(&db,&s).await;
        assert!(open["replayExpiresAt"].is_null());
        assert!(open["winner"].is_null());
        s.act(&r,"concede").await;
        let final_game=raw(&db,&s).await;
        let next=final_game["replayExpiresAt"].as_u64().unwrap();
        assert!(next>deadline);
        let room=game["room"].as_str().unwrap();
        assert_eq!(db.execute("UPDATE native_rooms SET data=(data-'match') || '{\"title\":\"Next match\"}'::jsonb WHERE id=$1",&[&room]).await.unwrap(),1);
        maintain_at(&mut db,&s.0,next-1).await.unwrap();
        assert_eq!(saved_steps(&db,&s).await,3);
        maintain_at(&mut db,&s.0,next).await.unwrap();
        let summary=&store::lobby(&db,"second").await.unwrap()[0];
        assert_eq!(summary["winner"],"corp");
        assert_eq!(summary["score"],final_game["score"]);
        assert_eq!(summary["replayExpired"],true);
        assert_eq!(saved_steps(&db,&s).await,0);
        assert_eq!(db.query_one("SELECT data->>'title' FROM native_rooms WHERE id=$1",&[&room]).await.unwrap().get::<_,String>(0),"Next match");
    })).await;
}
