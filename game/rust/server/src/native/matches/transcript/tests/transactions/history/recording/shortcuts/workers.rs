//! Commands on different worker sessions share no game object. The SQL
//! parent and authenticated revision define the branch, even on warm hits.
use super::*;
mod interruptions;
mod saves;
use crate::native::matches::{self, Match};
use tokio_postgres::Client;
use trace7_live::manual::Frame as SavedFrame;

async fn fresh(db: &mut Client, seed: &str) -> Session {
    placed(db, seed, json!({}), |_| {}).await
}
async fn independent(db: &mut Client, seed: &str) -> Session {
    // Without an opposing seat, a requested fork is immediately accepted.
    let s = fresh(db, seed).await;
    let mut doc = solo::saved(db, &s).await;
    doc.as_object_mut().unwrap().remove("room");
    doc["seats"]["runner"]["owner"] = "AI".into();
    doc["seats"]["runner"]["account"] = false.into();
    db.execute(
        "UPDATE native_matches SET data=$2,owners=ARRAY['first'] WHERE id=$1",
        &[&s.0, &doc],
    )
    .await
    .unwrap();
    s
}
async fn frame(db: &Client, s: &Session, rev: i32) -> (i32, Vec<u8>) {
    let row = db
        .query_one(
            "SELECT parent,frame FROM native_steps WHERE id=$1 AND rev=$2",
            &[&s.0, &rev],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1))
}
async fn overwrite(db: &Client, s: &Session, rev: i32, bytes: &[u8]) {
    assert_eq!(
        db.execute(
            "UPDATE native_steps SET frame=$3 WHERE id=$1 AND rev=$2",
            &[&s.0, &rev, &bytes]
        )
        .await
        .unwrap(),
        1
    );
}
async fn rewind(s: &Session, c: &Peer, to: i32) {
    c.send("rewind", s.stamp(&s.watch(c).await, json!({"to":to})))
        .await;
}
async fn seed_version(db: &Client, s: &Session) -> Value {
    let mut doc = solo::saved(db, s).await;
    doc["version"] = "another-build".into();
    solo::replace(db, s, &doc).await;
    doc
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn exactly_one_runner_claims_a_room_and_other_matches_do_not_share_its_locks() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let room = c
            .send(
                "room",
                json!({"format":"starter","side":"corp","private":true}),
            )
            .await;
        let a = left.peer("a").await;
        let b = right.peer("b").await;
        let request = json!({"room":room,"side":"runner"});
        let (x, y) = tokio::join!(
            a.request("join", request.clone(), "claim-a"),
            b.request("join", request, "claim-b")
        );
        assert_ne!(x.is_ok(), y.is_ok(), "{x:?} {y:?}");
        let actual: String = db
            .query_one(
                "SELECT data#>>'{seats,runner,owner}' FROM native_rooms WHERE id=$1",
                &[&room.as_str().unwrap()],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(actual, if x.is_ok() { "a" } else { "b" });
        let r = right.peer("second").await;
        let second = right.resume(&c);
        let s = fresh(&mut db, "workers").await;
        s.act(&c, "keep").await;
        s.act(&r, "keep").await;
        let mut credits = s.watch(&c).await["view"]["corp"]["credits"]
            .as_i64()
            .unwrap();
        for p in [&c, &second] {
            s.act(p, "credit").await;
            credits += 1;
            assert_eq!(s.watch(p).await["view"]["corp"]["credits"], credits);
        }
        assert_eq!(s.watch(&c).await["step"], 4);
        let other = fresh(&mut db, "parallel").await;
        let tx = db.transaction().await.unwrap();
        let locked = Match::load(&tx, &s.0, "first", true).await.unwrap();
        assert_eq!(locked.head, 4);
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            other.act(&second, "keep"),
        )
        .await
        .unwrap();
        assert_eq!(other.watch(&r).await["step"], 1);
        tx.commit().await.unwrap();
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_rolled_back_head_and_an_unrelated_descendant_never_satisfy_a_warm_read() {
    testdb::replicas(|mut db, left, right| async move {
        let a = left.peer("first").await;
        let b = right.resume(&a);
        let s = independent(&mut db, "cross-pod").await;
        for (rev, p) in [&a, &a, &b, &a, &b].into_iter().enumerate() {
            command(&s, p, "hold").await;
            let (base, bytes) = frame(&db, &s, rev as i32 + 1).await;
            assert_eq!(base, rev as i32);
            assert!(SavedFrame::is_delta(&bytes));
        }
        let snap = s.watch(&a).await;
        let tx = db.transaction().await.unwrap();
        let req = s.stamp(&snap, json!({"key":"hold"}));
        matches::handle(&tx, &a.identity, "move", &req)
            .await
            .unwrap();
        assert_eq!(Match::load(&tx, &s.0, "first", true).await.unwrap().head, 6);
        tx.rollback().await.unwrap();
        assert_eq!(solo::saved(&db, &s).await["head"], 5);
        command(&s, &a, "hold").await;
        rewind(&s, &b, 2).await;
        command(&s, &a, "hold").await;
        let fork = solo::saved(&db, &s).await;
        assert_eq!(fork["branch"], 1);
        assert_eq!(fork["head"], 8);
        assert_eq!(frame(&db, &s, 8).await.0, 2);
        command(&s, &b, "hold").await;
        rewind(&s, &a, 2).await;
        let mut repeated = solo::saved(&db, &s).await;
        repeated["branch"] = 1.into();
        solo::replace(&db, &s, &repeated).await;
        command(&s, &a, "hold").await;
        command(&s, &b, "hold").await;
        seed_version(&db, &s).await;
        command(&s, &b, "hold").await;
        let current = s.watch(&a).await;
        let rev = current["step"].as_i64().unwrap() as i32;
        assert_eq!(frame(&db, &s, rev - 2).await.0, 2);
        let (_, bytes) = frame(&db, &s, rev).await;
        let mut invalid = bytes.clone();
        *invalid.last_mut().unwrap() ^= 1;
        overwrite(&db, &s, rev, &invalid).await;
        let args = s.stamp(&current, json!({"key":"hold"}));
        a.reject("move", args, matches::ARCHIVE).await;
        assert_eq!(solo::saved(&db, &s).await["head"], rev);
        overwrite(&db, &s, rev, &bytes).await;
        command(&s, &a, "hold").await;
        assert_eq!(frame(&db, &s, rev + 1).await.0, rev);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn inspecting_a_compatible_save_is_read_only_and_does_not_require_a_release_stamp() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = fresh(&mut db, "release").await;
        assert!(solo::saved(&db, &s).await.get("rulesRelease").is_none());
        let previous = seed_version(&db, &s).await;
        let cold = right.resume(&c);
        let current = s.watch(&cold).await;
        assert_eq!(current["step"], 0);
        let keep = Session::key(&current, "keep");
        assert_eq!(solo::saved(&db, &s).await, previous);
        cold.send("move", s.stamp(&current, json!({"key":keep})))
            .await;
        let resumed = solo::saved(&db, &s).await;
        assert_eq!(resumed["head"], 1);
        assert!(resumed.get("rulesRelease").is_none());
        s.act(&r, "keep").await;
        assert_eq!(solo::saved(&db, &s).await["head"], 2);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_unrecognized_future_hand_note_survives_the_original_frame_only() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = fresh(&mut db, "compat-01").await;
        let opening = s.watch(&c).await;
        let stamp = seed_version(&db, &s).await;
        let m: Match = serde_json::from_value(stamp).unwrap();
        let binding = m.binding(0);
        let (_, bytes) = frame(&db, &s, 0).await;
        let base = binding.open_step(&bytes, None).unwrap();
        let (game, mut facts): (_, Value) = binding.resume_step(&base).unwrap();
        facts["handNotes"] = json!({"corp":[{"animationCue":"dealComplete"}]});
        let (new, _) = binding.save_step(&game, &facts, None).unwrap();
        overwrite(&db, &s, 0, &new).await;
        let cold = right.resume(&c);
        s.act(&cold, "keep").await;
        assert_eq!(s.watch(&cold).await["view"]["decision"], "runner");
        s.act(&r, "concede").await;
        let (_, base) = frame(&db, &s, 0).await;
        let base = binding.open_step(&base, None).unwrap();
        let (_, facts): (_, Value) = binding.read_step(&base).unwrap();
        assert_eq!(
            facts["handNotes"]["corp"][0]["animationCue"],
            "dealComplete"
        );
        for (p, side) in [(&cold, "corp"), (&r, "runner")] {
            let tape = p
                .send("replay", json!({"match":s.0,"perspective":side}))
                .await;
            if side == "corp" {
                assert_eq!(
                    tape["views"][0]["corp"]["hand"][0]["id"],
                    opening["view"]["corp"]["hand"][0]["id"]
                );
            }
            for name in [
                "dealComplete",
                "animationCue",
                "handNotes",
                "hash",
                "parentDigest",
                "digest",
                "menu",
                "input",
            ] {
                assert!(
                    !tape.to_string().contains(&format!("\"{name}\"")),
                    "{name} visible to {side}"
                );
            }
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn replay_and_fork_ignore_a_different_current_deal() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let s = independent(&mut db, "state-checks").await;
        for _ in 0..2 {
            command(&s, &c, "hold").await;
        }
        let expected = s.watch(&c).await;
        let mut prior = seed_version(&db, &s).await;
        prior["setup"] = json!({"corp":{"credits":4321}});
        solo::replace(&db, &s, &prior).await;
        let b = right.resume(&c);
        assert_eq!(s.watch(&b).await["view"], expected["view"]);
        rewind(&s, &b, 0).await;
        command(&s, &b, "hold").await;
        let after = s.watch(&b).await;
        assert_eq!(after["view"]["corp"]["credits"], expected["view"]["corp"]["credits"]);
        let (base, bytes) = frame(&db, &s, after["step"].as_i64().unwrap() as i32).await;
        assert_eq!(base, 0);
        assert!(SavedFrame::is_delta(&bytes));
        let untrusted: bool = db
            .query_one(
                "SELECT EXISTS (SELECT FROM information_schema.columns WHERE table_schema=current_schema() AND table_name='native_steps' AND column_name='key')",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert!(!untrusted);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_identical_opening_with_an_advanced_random_cursor_uses_the_saved_mulligan() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let s = fresh(&mut db, "compat-01").await;
        let visible = s.watch(&c).await;
        let old = Session::key(&visible, "mulligan");
        let m: Match = serde_json::from_value(solo::saved(&db, &s).await).unwrap();
        let binding = m.binding(0);
        let (_, bytes) = frame(&db, &s, 0).await;
        let base = binding.open_step(&bytes, None).unwrap();
        let (mut current, facts): (_, Value) = binding.resume_step(&base).unwrap();
        let mut advanced = current.trusted_game().clone();
        let old_index = advanced.random_index;
        advanced.random(1);
        assert_ne!(advanced.random_index, old_index);
        let mut recorded = ManualMatch::opened(advanced);
        assert_eq!(current.menu(Corp), recorded.menu(Corp));
        for seat in [Corp, Runner] {
            assert_eq!(board::view(&current, seat), board::view(&recorded, seat));
        }
        let (changed, _) = binding.save_step(&recorded, &facts, None).unwrap();
        overwrite(&db, &s, 0, &changed).await;
        let expected = |game: &mut ManualMatch| {
            let index = game
                .menu(Corp)
                .iter()
                .position(|a| *a == Action::Mulligan)
                .unwrap();
            game.apply(Corp, game.revision(), index).unwrap();
            game.trusted_game()
                .corp
                .hand
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>()
        };
        let after = expected(&mut recorded);
        assert_ne!(after, expected(&mut current));
        let cold = right.resume(&c);
        let now = s.watch(&cold).await;
        let key = Session::key(&now, "mulligan");
        assert_ne!(key, old);
        invalid(&cold, s.stamp(&now, json!({"key":old}))).await;
        cold.send("move", s.stamp(&now, json!({"key":key}))).await;
        let hand = s.watch(&cold).await["view"]["corp"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(hand, after);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_replaced_first_offer_is_rejected_across_replicas_and_again_after_rewind() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let other = right.resume(&c);
        let r = right.peer("second").await;
        let s = fresh(&mut db, "offer").await;
        let prior = seed_version(&db, &s).await;
        let opening = frame(&db, &s, 0).await;
        let m: Match = serde_json::from_value(prior.clone()).unwrap();
        let binding = m.binding(0);
        let base = binding.open_step(&opening.1, None).unwrap();
        let (old, _): (_, Value) = binding.resume_step(&base).unwrap();
        // A removed command and a surviving one can both have occupied
        // slot zero. Only the surviving semantic offer keeps its key.
        let gone = board::SignedMenu::earlier_offer(&m, &old, Corp, Action::Credit);
        let kept = board::SignedMenu::earlier_offer(&m, &old, Corp, Action::Mulligan);
        let start = s.watch(&other).await;
        let kinds = |v: &Value| {
            actions(v)
                .iter()
                .map(|a| a["kind"].clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(kinds(&start), ["keep", "mulligan"]);
        assert_eq!(Session::key(&start, "mulligan"), kept);
        assert!(actions(&start).iter().all(|a| a["key"] != gone));
        invalid(&c, s.stamp(&start, json!({"key":gone}))).await;
        assert_eq!(solo::saved(&db, &s).await, prior);
        command(&s, &r, "funding").await;
        let refreshed = s.watch(&c).await;
        assert_eq!(actions(&refreshed), actions(&start));
        s.act(&c, "keep").await;
        let next = s.watch(&other).await;
        assert_eq!(next["step"], 1);
        assert!(actions(&next).is_empty());
        rewind(&s, &other, 0).await;
        let waiting = s.watch(&r).await;
        if let Some(proposal) = waiting.get("rewind") {
            r.send(
                "answer",
                s.stamp(
                    &waiting,
                    json!({"proposal":proposal["proposal"],"agree":true}),
                ),
            )
            .await;
        }
        let fork = s.watch(&c).await;
        assert_eq!(fork["step"], 0);
        assert_eq!(kinds(&fork), kinds(&start));
        invalid(&other, s.stamp(&fork, json!({"key":kept}))).await;
        s.act(&other, "mulligan").await;
        assert_eq!(frame(&db, &s, 0).await, opening);
        assert_eq!(solo::saved(&db, &s).await["branch"], 1);
    })
    .await;
}
