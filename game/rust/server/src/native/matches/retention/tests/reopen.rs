//! A finished branch stays viewable when its recovery window closes.
//! Native archives keep authenticated deltas, including the abandoned branch
//! for authorized reports, until the recording itself expires.
use super::*;
use crate::native::{matches::REOPEN, now, testdb::Socket};

async fn deal(
    db: &Client,
    left: &testdb::Node,
    right: &testdb::Node,
) -> (Socket, Socket, Value, Value) {
    let mut c = left.peer("north").await.socket().await;
    let mut r = right.peer("south").await.socket().await;
    db.execute("UPDATE accounts SET auto_share_replay=false", &[])
        .await
        .unwrap();
    let (room, id) = c.deal(&mut r, false).await;
    (c, r, room, id)
}
fn request(board: &Value, fields: Value) -> Value {
    let mut p = Socket::stamp(board);
    p.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    p
}

async fn grant(c: &mut Socket, board: &Value) -> Value {
    let link = c
        .send(
            "setReplayLink",
            request(
                board,
                json!({"perspective":"corp","key":null,"guests":false}),
            ),
        )
        .await;
    assert!(link["key"].is_string());
    json!({"match":board["brief"]["id"],"key":link["key"]})
}

async fn state(db: &Client, id: &str) -> Match {
    db.query_one("SELECT data FROM native_matches WHERE id=$1", &[&id])
        .await
        .unwrap()
        .get::<_, Json<Match>>(0)
        .0
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_pending_vote_expires_before_cleanup_but_the_seat_link_and_rematch_survive() {
    testdb::replicas(|mut db, left, right| Box::pin(async move {
        let (mut c, mut r, room, id) = deal(&db, &left, &right).await;
        let key = id.as_str().unwrap();
        c.play(&id, "concede").await;
        let done = c.watch(&id).await;
        c.send("rewind", request(&done, json!({"to":0}))).await;
        r.send("chat", json!({"match":id,"text":"One moment"}))
            .await;
        let pending = r.watch(&id).await;
        let end = done["brief"]["reopenExpiresAt"].as_u64().unwrap();
        assert_eq!(pending["brief"]["reopenExpiresAt"], end);
        let m = state(&db, key).await;
        assert_eq!(end, m.last_active_at.unwrap() + REOPEN);
        assert_eq!(m.due(end - 1), None);
        assert_eq!(m.due(end), Some(Due::Finalize));
        assert!(pending["rewind"]["proposal"].is_string());
        db.execute("UPDATE native_matches SET data=jsonb_set(data,'{lastActiveAt}',to_jsonb($2::bigint)) WHERE id=$1",&[&key,&((now()-REOPEN) as i64)]).await.unwrap();
        r.reject(
            "answer",
            request(
                &pending,
                json!({"proposal":pending["rewind"]["proposal"],"agree":true}),
            ),
            "30 minutes",
        )
        .await;
        c.reject("rewind", request(&pending, json!({"to":0})), "30 minutes")
            .await;
        r.reject("history", Socket::stamp(&pending), "30 minutes")
            .await;
        for p in [&mut c, &mut r] {
            let result = p.watch(&id).await;
            assert!(result["rewind"].is_null());
            for k in ["winner", "replayExpiresAt"] {
                assert_eq!(result["brief"][k], done["brief"][k]);
            }
        }
        let own = c
            .send("replay", json!({"match":id,"perspective":"corp"}))
            .await;
        let linked = grant(&mut c, &pending).await;
        maintain_at(&mut db, key, now()).await.unwrap();
        assert_eq!(r.send("linkedReplay", linked).await, own);
        r.reject("replay", json!({"match":id,"perspective":"corp"}), "shared")
            .await;
        for p in [&mut c, &mut r] {
            p.send("rematch", Socket::stamp(&pending)).await;
        }
        assert!(c.send("inspect", json!({"room":room})).await["match"].is_null());
    })).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_concurrent_revocation_wins_the_finalization_race() {
    testdb::replicas(|mut db, left, right| Box::pin(async move {
        let (mut c, mut r, _, id) = deal(&db, &left, &right).await;
        c.play(&id, "concede").await;
        let done = c.watch(&id).await;
        let linked = grant(&mut c, &done).await;
        let key = id.as_str().unwrap();
        let at = state(&db, key).await.reopen_deadline().unwrap();
        r.send("linkedReplay", linked.clone()).await;
        let mut other = right.0.games.acquire().await.unwrap();
        let tx = other.transaction().await.unwrap();
        assert_eq!(tx.execute("UPDATE native_matches SET data=data #- '{replayLinks,corp}' WHERE id=$1 AND data#>>'{replayLinks,corp,key}'=$2", &[&key,&linked["key"].as_str().unwrap()]).await.unwrap(),1);
        maintain_at(&mut db, key, at).await.unwrap();
        assert_eq!(state(&db, key).await.due(at), Some(Due::Finalize));
        tx.commit().await.unwrap();
        maintain_at(&mut db, key, at).await.unwrap();
        let m = state(&db, key).await;
        assert_eq!(m.option("playbackOnly"), true);
        assert!(m.option("replayLinks")["corp"].is_null());
        r.reject("linkedReplay", linked, "unavailable").await;
    })).await;
}

async fn tapes(
    c: &mut Socket,
    r: &mut Socket,
    staff: &mut Socket,
    finish: &Value,
    report: &Value,
) -> Value {
    let id = &finish["brief"]["id"];
    let a = c
        .send("replay", json!({"match":id,"perspective":"corp"}))
        .await;
    let b = r
        .send("replay", json!({"match":id,"perspective":"runner"}))
        .await;
    let log = c
        .send("log", request(finish, json!({"details":true})))
        .await;
    let fork = staff
        .send(
            "adminReplay",
            json!({"match":id,"report":report,"admin":true}),
        )
        .await;
    assert_eq!(fork["perspective"], "omni");
    assert_ne!(a["perspective"], b["perspective"]);
    json!([a, b, log, fork])
}

async fn revisions(db: &Client, id: &str) -> Vec<(i32, Vec<u8>)> {
    db.query(
        "SELECT rev,frame FROM native_steps WHERE id=$1 ORDER BY rev",
        &[&id],
    )
    .await
    .unwrap()
    .into_iter()
    .map(|r| (r.get(0), r.get(1)))
    .collect()
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_the_latest_result_finalizes_both_seats_and_the_reported_fork() {
    testdb::replicas(|mut db, left, right| Box::pin(async move {
        let (mut c, mut r, _, id) = deal(&db, &left, &right).await;
        let key = id.as_str().unwrap();
        let mut staff = left.peer("staff").await.socket().await;
        db.execute("INSERT INTO admin_accounts(owner) VALUES('staff')", &[])
            .await
            .unwrap();
        c.play(&id, "keep").await;
        r.play(&id, "keep").await;
        let fork = c.watch(&id).await;
        c.play(&id, "draw").await;
        let draw = c.watch(&id).await;
        c.play(&id, "concede").await;
        let report=c.send("reportBug",json!({"description":"Unexpected board","width":390,"height":844,"page":"table","position":{"match":id,"branch":draw["brief"]["branch"],"step":draw["step"],"perspective":"corp"}})).await;
        db.execute("UPDATE native_matches SET data=jsonb_set(data,'{lastActiveAt}',to_jsonb((data->>'lastActiveAt')::bigint-60000)) WHERE id=$1",&[&key]).await.unwrap();
        let first = state(&db, key).await.reopen_deadline().unwrap();
        let lost = c.watch(&id).await;
        c.send("rewind", request(&lost, json!({"to":fork["step"]})))
            .await;
        let pending = r.watch(&id).await;
        r.send(
            "answer",
            request(
                &pending,
                json!({"proposal":pending["rewind"]["proposal"],"agree":true}),
            ),
        )
        .await;
        let resumed = c.watch(&id).await;
        assert!(resumed["brief"]["reopenExpiresAt"].is_null());
        assert_eq!(resumed["step"], fork["step"]);
        maintain_at(&mut db, key, first).await.unwrap();
        assert!(state(&db, key).await.option("playbackOnly").is_null());
        c.play(&id, "credit").await;
        r.play(&id, "concede").await;
        let done = c.watch(&id).await;
        let end = done["brief"]["reopenExpiresAt"].as_u64().unwrap();
        assert!(end > first);
        maintain_at(&mut db, key, end - 1).await.unwrap();
        let frames = revisions(&db, key).await;
        assert!(frames.iter().any(|(rev, _)| draw["step"] == *rev));
        let saved = state(&db, key).await;
        assert_eq!(saved.due(end), Some(Due::Finalize));
        let totals = saved.scorecard().unwrap().clone();
        assert_eq!(totals["corp"]["basicCredit"], 1);
        db.execute(
            "UPDATE native_matches SET data=data-'scorecard' WHERE id=$1",
            &[&key],
        )
        .await
        .unwrap();
        let before = tapes(&mut c, &mut r, &mut staff, &done, &report).await;
        maintain_at(&mut db, key, end).await.unwrap();
        maintain_at(&mut db, key, end).await.unwrap();
        let m = state(&db, key).await;
        assert_eq!(m.option("playbackOnly"), true);
        assert!(m.rewind.is_none() && m.free_rewind.is_none());
        assert_eq!(m.due(end), None);
        assert_eq!(m.scorecard(), Some(&totals));
        assert_eq!(revisions(&db, key).await, frames);
        assert_eq!(
            tapes(&mut c, &mut r, &mut staff, &done, &report).await,
            before
        );
        maintain_at(&mut db, key, m.replay_expires_at.unwrap())
            .await
            .unwrap();
        assert!(revisions(&db, key).await.is_empty());
    })).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_undated_finish_rejects_rewinds_and_corruption_on_a_later_page_aborts_retirement() {
    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let (mut c, _, _, id) = deal(&db, &left, &right).await;
            let key = id.as_str().unwrap();
            // Native branch reads span 256 revisions. Put the final edge past that boundary.
            for _ in 0..256 {
                let board = c.watch(&id).await;
                c.send("move", request(&board, json!({"key":"hold"}))).await;
            }
            c.play(&id, "concede").await;
            db.execute(
                "UPDATE native_matches SET data=data-'lastActiveAt' WHERE id=$1",
                &[&key],
            )
            .await
            .unwrap();
            let done = c.watch(&id).await;
            assert_eq!(done["brief"]["reopenExpiresAt"], 0);
            c.reject("rewind", request(&done, json!({"to":0})), "30 minutes")
                .await;
            let mut frames = revisions(&db, key).await;
            assert!(frames.len() > 256);
            let (head, original) = frames.last().unwrap().clone();
            frames.last_mut().unwrap().1[15] ^= 1;
            let replace = "UPDATE native_steps SET frame=$3 WHERE id=$1 AND rev=$2";
            db.execute(replace, &[&key, &head, &frames.last().unwrap().1])
                .await
                .unwrap();
            assert_eq!(
                maintain_at(&mut db, key, now()).await.unwrap_err(),
                crate::native::matches::ARCHIVE
            );
            assert_eq!(revisions(&db, key).await, frames);
            assert!(state(&db, key).await.option("playbackOnly").is_null());
            db.execute(replace, &[&key, &head, &original])
                .await
                .unwrap();
            maintain_at(&mut db, key, now()).await.unwrap();
            assert_eq!(state(&db, key).await.option("playbackOnly"), true);
        })
    })
    .await;
}
