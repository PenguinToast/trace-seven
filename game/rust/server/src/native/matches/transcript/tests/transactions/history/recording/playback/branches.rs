//! Database-backed read paths must agree when the same logical position has
//! a corrected authenticated payload, or a transaction abandons a branch.
use super::*;
use crate::native::matches::Match;

async fn page(s: &Session, p: &Peer, position: &Value, through: i32) -> Value {
    let mut args = s.stamp(position, json!({"details":true}));
    args["revision"] = through.into();
    p.send("log", args).await
}
async fn lines(s: &Session, p: &Peer, position: &Value, through: i32) -> Value {
    let mut args = s.stamp(position, json!({"structured":true}));
    args["revision"] = through.into();
    p.send("log", args).await
}

// recordingEpoch:11
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn both_log_readers_and_the_next_delta_follow_a_repaired_opening_at_an_unchanged_head() {
    testdb::replicas(|db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session(starter(&c, &r).await);
        // Use a real deal fact as the correction. The same logical opening
        // has an incomplete journal until its original bytes are restored.
        let original = opening_with(&db, &s, |facts| {
            facts["activity"]["events"]
                .as_array_mut()
                .unwrap()
                .pop()
                .unwrap();
        })
        .await;
        let before = s.watch(&c).await;
        let keep = Session::key(&before, "keep").to_owned();
        let old_page = page(&s, &c, &before, 0).await;
        let old_lines = lines(&s, &c, &before, 0).await;
        replace(&db, &s, 0, &original).await;
        let repaired = page(&s, &c, &before, 0).await;
        let expected = lines(&s, &c, &before, 0).await;
        assert_ne!(old_page, repaired);
        let n = old_lines.as_array().unwrap().len();
        assert_eq!(expected.as_array().unwrap().len(), n + 1);
        assert_eq!(
            &expected.as_array().unwrap()[..n],
            old_lines.as_array().unwrap()
        );
        let corrected = s.watch(&c).await;
        assert_eq!(corrected["step"], before["step"]);
        assert_eq!(corrected["view"]["logCount"], n + 1);
        assert_eq!(Session::key(&corrected, "keep"), keep);
        c.send("move", s.stamp(&before, json!({"key":keep}))).await;
        let current = s.watch(&c).await;
        let all = lines(&s, &c, &current, 1).await;
        assert_eq!(&all.as_array().unwrap()[..=n], expected.as_array().unwrap());
        Match::forget_cached_heads(&s.0);
        let cold = right.resume(&c);
        let resumed = s.watch(&cold).await;
        assert_eq!(resumed["view"]["decision"], "runner");
        assert_eq!(resumed, current);
        assert_eq!(page(&s, &cold, &resumed, 0).await, repaired);
        assert_eq!(lines(&s, &cold, &resumed, 1).await, all);
    })
    .await;
}

fn steps(page: &Value) -> Vec<i32> {
    page["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| i32::try_from(v["step"].as_i64().unwrap()).unwrap())
        .collect()
}

// rewindHistory:25
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn changing_seat_and_turning_back_one_page_does_not_authorize_a_broken_new_link() {
    testdb::replicas(|db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let s = Session(starter(&c, &r).await);
        let advance = || async {
            let v = s.watch(&c).await;
            c.send("move", s.stamp(&v, json!({"key":"hold"}))).await;
            s.watch(&c).await
        };
        let one = advance().await;
        assert_eq!(steps(&page(&s, &c, &one, 1).await), [0, 1]);
        assert_eq!(s.history(&r).await.len(), 1);
        assert_eq!(steps(&page(&s, &r, &one, 0).await), [0]);
        let two = advance().await;
        assert_eq!(s.history(&c).await.len(), 2);
        assert_eq!(steps(&page(&s, &c, &two, 2).await), [0, 1, 2]);
        advance().await;
        let last = advance().await;
        assert_eq!(last["step"], 4);
        assert_eq!(
            db.execute("DELETE FROM native_steps WHERE id=$1 AND rev=3", &[&s.0])
                .await
                .unwrap(),
            1
        );
        c.reject("log", s.stamp(&last, json!({"details":true})), ARCHIVE)
            .await;
    })
    .await;
}

// rewindHistory:91
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_aborted_draw_and_its_log_cannot_seed_a_committed_credit_at_the_same_revision() {
    use crate::native::matches::timeline::Input;
    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let c = left.peer("first").await;
            let r = left.peer("second").await;
            let s = Session::kept(&c, &r).await;
            let before = s.watch(&c).await;
            let mut m = get_match(&db, &s).await;
            let (mut game, point) = m.position(&db, m.head).await.unwrap();
            let draw = game
                .menu(Corp)
                .iter()
                .position(|a| *a == Action::Draw)
                .unwrap();
            let tx = db.transaction().await.unwrap();
            let input = Input::pick(&game, Corp, draw);
            m.advance_one(&tx, &mut game, &point, Corp, input)
                .await
                .unwrap();
            m.persist(&tx).await.unwrap();
            let query = json!({"match":s.0,"revision":m.head,"branch":m.branch,"details":true});
            let aborted = m.history(&tx, Corp, "log", &query).await.unwrap();
            let old = m.history(&tx, Corp, "history", &query).await.unwrap();
            tx.rollback().await.unwrap();
            assert_eq!(s.watch(&c).await, before);
            s.act(&c, "credit").await;
            let now = s.watch(&c).await;
            assert_eq!(now["step"], m.head);
            let committed = page(&s, &c, &now, m.head).await;
            let receipts = s.history(&c).await;
            assert_ne!(committed, aborted);
            assert_ne!(old["history"], json!(receipts));
            Match::forget_cached_heads(&s.0);
            let cold = right.resume(&c);
            assert_eq!(page(&s, &cold, &now, m.head).await, committed);
            assert_eq!(s.history(&cold).await, receipts);
        })
    })
    .await;
}

pub(super) async fn rewind(s: &Session, c: &Peer, r: &Peer, to: i32) {
    let current = s.watch(c).await;
    c.send("rewind", s.stamp(&current, json!({"to":to}))).await;
    if s.watch(r).await["rewind"].is_object() {
        agree(r, s).await;
    }
    assert_eq!(s.watch(c).await["step"], to);
}

// rewindHistory:118
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn readers_that_miss_two_rewinds_cannot_reuse_the_discarded_seats_draw_or_unshared_line() {
    testdb::replicas(|db, left, right| {
        Box::pin(async move {
            let c = left.peer("first").await;
            let r = left.peer("second").await;
            let s = Session::kept(&c, &r).await;
            let common = head(&db, &s).await;
            assert_eq!(common, 2);
            s.act(&c, "credit").await;
            let old = head(&db, &s).await;
            s.act(&c, "credit").await;
            for peer in [&c, &r] {
                let cold = right.resume(peer);
                let v = s.watch(&cold).await;
                assert_eq!(steps(&page(&s, &cold, &v, 4).await), [0, 1, common, old, 4]);
                assert_eq!(s.history(&cold).await.len(), 4);
            }
            rewind(&s, &c, &r, old).await;
            s.act(&c, "draw").await;
            rewind(&s, &c, &r, common).await;
            s.act(&c, "draw").await;
            let draw = head(&db, &s).await;
            let hand = s.watch(&c).await["view"]["corp"]["hand"].clone();
            let private =
                serde_json::to_string(&hand.as_array().unwrap().last().unwrap()["uid"]).unwrap();
            s.act(&c, "credit").await;
            let latest = head(&db, &s).await;
            for (own, peer) in [(true, &c), (false, &r)] {
                let reader = right.resume(peer);
                let now = s.watch(&reader).await;
                let receipts = s.history(&reader).await;
                assert_eq!(
                    history_caption(&receipts[receipts.len() - 2]),
                    if own { "Draw 1 card" } else { "Corp decision" }
                );
                for through in [old, latest] {
                    let warm = page(&s, &reader, &now, through).await;
                    let log = lines(&s, &reader, &now, through).await;
                    assert_eq!(
                        steps(&warm),
                        if through == old {
                            vec![0, 1, common]
                        } else {
                            vec![0, 1, common, draw, latest]
                        }
                    );
                    assert_eq!(
                        warm.to_string().contains(&private),
                        own && through == latest
                    );
                    Match::forget_cached_heads(&s.0);
                    assert_eq!(page(&s, peer, &now, through).await, warm);
                    assert_eq!(lines(&s, peer, &now, through).await, log);
                    assert_eq!(s.history(peer).await, receipts);
                }
            }
        })
    })
    .await;
}
