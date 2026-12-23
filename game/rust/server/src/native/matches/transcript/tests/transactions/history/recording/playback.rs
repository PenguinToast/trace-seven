mod admin;
mod branches;
mod retention;
pub(super) mod roundtrip;
mod sharing;
mod storage;
// Persistence failures are injected below the authenticated command layer.
use super::*;
use crate::native::matches::ARCHIVE;
use tokio_postgres::Client;

async fn head(db: &Client, s: &Session) -> i32 {
    db.query_one(
        "SELECT (data->>'head')::int FROM native_matches WHERE id=$1",
        &[&s.0],
    )
    .await
    .unwrap()
    .get(0)
}

async fn alter(db: &Client, s: &Session, rev: i32) -> Vec<u8> {
    let frame: Vec<u8> = db
        .query_one(
            "SELECT frame FROM native_steps WHERE id=$1 AND rev=$2",
            &[&s.0, &rev],
        )
        .await
        .unwrap()
        .get(0);
    let mut changed = frame.clone();
    let mid = frame.len() / 2;
    changed[mid] ^= 1;
    replace(db, s, rev, &changed).await;
    frame
}

async fn replace(db: &Client, s: &Session, rev: i32, frame: &[u8]) {
    assert_eq!(
        db.execute(
            "UPDATE native_steps SET frame=$1 WHERE id=$2 AND rev=$3",
            &[&frame, &s.0, &rev]
        )
        .await
        .unwrap(),
        1
    );
}

// playback:422
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_corrupt_opening_cannot_be_recreated_from_the_seed_or_read_through_a_cached_child() {
    testdb::replicas(|db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session(starter(&c, &r).await);
        let open = s.watch(&c).await;
        c.send("move", s.stamp(&open, json!({"key":"hold"}))).await;
        let after = s.watch(&c).await;
        assert_eq!(head(&db, &s).await, 1);
        let original = alter(&db, &s, 0).await;
        let cold = right.resume(&c);
        for op in ["watch", "history"] {
            cold.reject(op, json!({"match":s.0}), ARCHIVE).await;
        }
        right
            .resume(&r)
            .reject("log", s.stamp(&after, json!({})), ARCHIVE)
            .await;
        cold.reject("move", s.stamp(&after, json!({"key":"hold"})), ARCHIVE)
            .await;
        assert_eq!(head(&db, &s).await, 1);
        replace(&db, &s, 0, &original).await;
        assert_eq!(s.watch(&cold).await, after);
    })
    .await;
}

// playback:460
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn adjacent_undos_issue_branch_local_keys_and_rollback_the_entire_failed_fork() {
    testdb::replicas(|db,left,right|async move{
        let c=left.peer("first").await;
        let r=left.peer("second").await;
        let s=Session::kept(&c,&r).await;
        let mut before=s.watch(&c).await;
        for branch in [1,2] {
            let parent=head(&db,&s).await;
            s.act(&c,"credit").await;
            let child=head(&db,&s).await;
            assert!(child>parent);
            s.act(&c,"undo").await;
            let after=s.watch(&c).await;
            assert_eq!(after["brief"]["branch"],branch);
            assert_eq!(after["step"],parent);
            let stored:i32=db.query_one("SELECT parent FROM native_steps WHERE id=$1 AND rev=$2",&[&s.0,&child]).await.unwrap().get(0);
            assert_eq!(stored,parent);
            fresh(&after,&before);
            assert_eq!(s.watch(&right.resume(&c)).await,after);
            before=after;
        }
        s.act(&c,"credit").await;
        let committed=s.watch(&c).await;
        db.batch_execute("CREATE FUNCTION abort_undo() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'Cancel undo'; END $$;
        CREATE TRIGGER undo_before_commit AFTER UPDATE ON native_matches FOR EACH ROW EXECUTE FUNCTION abort_undo()").await.unwrap();
        c.reject("move",s.stamp(&committed,json!({"key":"undo"})),"Could not access").await;
        assert_eq!(s.watch(&c).await,committed);
        assert_eq!(s.watch(&right.resume(&c)).await,committed);
    }).await;
}

// playback:483
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_warm_undo_authenticates_the_actual_parent_payload_before_reopening_a_branch() {
    testdb::replicas(|db, left, _| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session::kept(&c, &r).await;
        let parent = head(&db, &s).await;
        s.act(&c, "credit").await;
        let child = head(&db, &s).await;
        let after = s.watch(&c).await;
        let intact = alter(&db, &s, parent).await;
        c.reject("move", s.stamp(&after, json!({"key":"undo"})), ARCHIVE)
            .await;
        assert_eq!(head(&db, &s).await, child);
        replace(&db, &s, parent, &intact).await;
        s.act(&c, "undo").await;
        assert_eq!(head(&db, &s).await, parent);
    })
    .await;
}

async fn get_match(db: &Client, s: &Session) -> crate::native::matches::Match {
    let raw: Value = db
        .query_one("SELECT data FROM native_matches WHERE id=$1", &[&s.0])
        .await
        .unwrap()
        .get(0);
    serde_json::from_value(raw).unwrap()
}

async fn opening_with(db: &Client, s: &Session, patch: impl FnOnce(&mut Value)) -> Vec<u8> {
    let m = get_match(db, s).await;
    let b = m.binding(0);
    let old: Vec<u8> = db
        .query_one(
            "SELECT frame FROM native_steps WHERE id=$1 AND rev=0",
            &[&s.0],
        )
        .await
        .unwrap()
        .get(0);
    let opening = b.open_step(&old, None).unwrap();
    let (game, mut facts) = b.read_step::<Value>(&opening).unwrap();
    patch(&mut facts);
    let (bytes, _) = b.save_step(&game, &facts, None).unwrap();
    replace(db, s, 0, &bytes).await;
    old
}

async fn replay(p: &Peer, s: &Session, seat: &str) -> Value {
    p.send(
        "replay",
        json!({"match":s.0,"perspective":seat,"formatVersion":3}),
    )
    .await
}

async fn agree(p: &Peer, s: &Session) {
    let pending = s.watch(p).await;
    p.send(
        "answer",
        s.stamp(
            &pending,
            json!({"agree":true,"proposal":pending["rewind"]["proposal"]}),
        ),
    )
    .await;
}

// playback:240
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_undated_opening_and_a_timing_change_never_rewrite_decision_times_on_a_fork() {
    testdb::replicas(|db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[])
            .await
            .unwrap();
        let s = Session(starter(&c, &r).await);
        opening_with(&db, &s, |facts| {
            assert!(facts.as_object_mut().unwrap().remove("at").is_some());
        })
        .await;
        assert!(s.watch(&c).await.get("recordedAt").is_none());
        s.act(&c, "keep").await;
        let kept = s.watch(&c).await;
        let start = get_match(&db, &s).await.last_active_at.unwrap();
        let recorded = start / 1000 * 1000;
        assert_eq!(kept["recordedAt"], recorded);
        let r = right.resume(&r);
        r.send("move", s.stamp(&kept, json!({"key":"hold"}))).await;
        assert!(s.watch(&r).await.get("recordedAt").is_none());
        assert_eq!(get_match(&db, &s).await.last_active_at, Some(start));
        s.act(&r, "concede").await;
        let last = s.watch(&c).await;
        let times = |v: Value| {
            v["steps"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["recordedAt"].clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            times(replay(&c, &s, "corp").await),
            [Value::Null, recorded.into(), last["recordedAt"].clone()]
        );
        c.send("rewind", s.stamp(&last, json!({"to":kept["step"]})))
            .await;
        agree(&r, &s).await;
        let c = right.resume(&c);
        let restored = s.watch(&c).await;
        assert_eq!(restored["recordedAt"], recorded);
        assert!(get_match(&db, &s).await.last_active_at.unwrap() >= start);
        s.act(&c, "concede").await;
        let end = s.watch(&c).await;
        let page = c.send("log", s.stamp(&end, json!({"details":true}))).await;
        let expected = [Value::Null, recorded.into(), end["recordedAt"].clone()];
        assert_eq!(times(page), expected);
        let tape = replay(&r, &s, "runner").await;
        assert_eq!(
            tape["steps"][1]["move"],
            json!({"kind":"private","actor":"corp"})
        );
        assert_eq!(times(tape), expected);
    })
    .await;
}

// playback:542
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn compressed_seat_replays_return_opponent_clicks_only_on_a_requested_v3_scorecard() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use flate2::read::GzDecoder;
    testdb::replicas(|_, left, _| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session(starter(&c, &r).await);
        s.act(&c, "concede").await;
        for (mut req, expected) in [
            (json!({"stats":true}), false),
            (json!({"formatVersion":3}), false),
            (json!({"formatVersion":3,"stats":true}), true),
        ] {
            req["match"] = s.0.clone().into();
            req["perspective"] = "corp".into();
            req["compression"] = "gzip".into();
            let compressed = c.send("replay", req).await;
            assert_eq!(compressed["encoding"], "gzip");
            let data = STANDARD
                .decode(compressed["data"].as_str().unwrap())
                .unwrap();
            let tape: Value = serde_json::from_reader(GzDecoder::new(&data[..])).unwrap();
            assert_eq!(tape.get("opponentClicks").is_some(), expected);
            if expected {
                assert_eq!(
                    tape["opponentClicks"],
                    json!({"basicDraw":0,"basicCredit":0})
                );
            }
        }
    })
    .await;
}

async fn admin(db: &Client, p: Peer) -> Peer {
    db.batch_execute("INSERT INTO admin_accounts(owner) VALUES('staff')")
        .await
        .unwrap();
    p
}

async fn report_position(s: &Session, c: &Peer, position: &Value) -> Value {
    let id=c.send("reportBug",json!({"description":"Unexpected board","width":390,"height":844,"page":"table",
        "position":{"match":s.0,"branch":position["brief"]["branch"],"step":position["step"],"perspective":"corp"}})).await;
    json!({"match":s.0,"admin":true,"report":id,"formatVersion":3})
}

async fn stored(db: &Client, s: &Session, rev: i32) -> Vec<u8> {
    db.query_one(
        "SELECT frame FROM native_steps WHERE id=$1 AND rev=$2",
        &[&s.0, &rev],
    )
    .await
    .unwrap()
    .get(0)
}

// playback:280
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn undoing_a_reported_opening_neither_modifies_nor_redirects_its_saved_game() {
    testdb::replicas(|db,left,right|async move{
        let c=left.peer("first").await;
        let r=left.peer("second").await;
        let staff=admin(&db,left.peer("staff").await).await;
        let s=Session(starter(&c,&r).await);
        s.act(&c,"keep").await;
        let after=s.watch(&c).await;
        let request=report_position(&s,&c,&after).await;
        let before=staff.send("adminReplay",request.clone()).await;
        assert_eq!(before["reportedMove"],1);
        let payload=stored(&db,&s,1).await;
        let m=get_match(&db,&s).await;
        let parent=m.binding(0).open_step(&stored(&db,&s,0).await,None).unwrap();
        let frame=m.binding(1).open_step(&payload,Some(&parent)).unwrap();
        assert_eq!(frame.parent(),Some(0));
        assert!(trace7_live::manual::Frame::is_delta(&payload));
        db.batch_execute("CREATE FUNCTION immutable() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'Rewrote branch'; END $$;
        CREATE TRIGGER frozen_steps BEFORE INSERT OR DELETE OR UPDATE ON native_steps FOR EACH ROW EXECUTE FUNCTION immutable()").await.unwrap();
        c.send("rewind",s.stamp(&after,json!({"to":0}))).await;
        if s.watch(&r).await["rewind"].is_object(){agree(&r,&s).await;}
        assert_eq!(head(&db,&s).await,0);
        assert_eq!(stored(&db,&s,1).await,payload);
        assert_eq!(right.resume(&staff).send("adminReplay",request).await,before);
    }).await;
}

// playback:321
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn future_authenticated_fields_stay_out_of_actions_logs_replays_and_the_next_revision() {
    testdb::replicas(|db,left,right|async move{
        let c=left.peer("first").await;
        let r=left.peer("second").await;
        let s=Session(starter(&c,&r).await);
        let before=s.watch(&c).await;
        let future=json!({"futureDetail":{"line":"dummy 🎴 \\ \"\n","\u{2028}":true,"n":90_071_992_547_409_u64}});
        let original=opening_with(&db,&s,|facts|{
            facts["futureDetail"]=future.clone();
            facts["caption"]=future.clone();
        }).await;
        let m=get_match(&db,&s).await;
        let b=m.binding(0);
        let updated=stored(&db,&s,0).await;
        let opening=b.open_step(&updated,None).unwrap();
        assert!(!opening.matches_wire(&b,&original));
        let (_,facts)=b.read_step::<Value>(&opening).unwrap();
        assert_eq!(facts["futureDetail"],future);
        let c=right.resume(&c);
        assert_eq!(s.watch(&c).await,before);
        for options in [json!({"details":true}),json!({"structured":true})]{
            let log=c.send("log",s.stamp(&before,options)).await;
            assert!(!log.to_string().contains("futureDetail"));
        }
        s.act(&c,"keep").await;
        let after=s.watch(&c).await;
        assert!(!after.to_string().contains("futureDetail"));
        let b=m.binding(1);
        let bytes=stored(&db,&s,1).await;
        let frame=b.open_step(&bytes,Some(&opening)).unwrap();
        let (_,decoded)=b.read_step::<Value>(&frame).unwrap();
        assert!(!decoded.to_string().contains("futureDetail"));
        assert!(b.open_step(&bytes,Some(&m.binding(0).open_step(&original,None).unwrap())).is_err());
        assert_eq!(s.watch(&left.resume(&c)).await,after);
        s.act(&c,"concede").await;
        assert!(!replay(&c,&s,"corp").await.to_string().contains("futureDetail"));
    }).await;
}
