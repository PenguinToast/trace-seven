//! Safety checks against real authenticated parent lines.
use super::*;
use crate::native::matches::preflight::{Counts, check};

pub(super) async fn expect(db: &mut Client, unchanged: u64, refreshed: u64, blocked: u64) {
    let before = image(db).await;
    let n = check(db, 0).await.unwrap();
    assert_eq!(
        n,
        Counts {
            unchanged,
            refreshed,
            blocked
        }
    );
    assert_eq!(
        image(db).await,
        before,
        "save checks must never write a row"
    );
}

pub(super) async fn image(db: &Client) -> Vec<(String, Value, i32, i32, Vec<u8>)> {
    db.query(
        "SELECT m.id,m.data,s.rev,s.parent,s.frame FROM native_matches m
       JOIN native_steps s USING(id) ORDER BY m.id,s.rev",
        &[],
    )
    .await
    .unwrap()
    .iter()
    .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)))
    .collect()
}

// Re-sign the entire line after an upgrade fixture changes a fact at its root.
// The rest of the chain is internally valid, including every delta and tag.
async fn change_root(db: &Client, s: &Session, mut change: impl FnMut(&mut Value)) {
    let m: Match = serde_json::from_value(solo::saved(db, s).await).unwrap();
    let mut old = None;
    let mut new = None;
    for rev in 0..=m.head {
        let b = m.binding(rev);
        let value = b
            .open_step(&frame(db, s, rev).await.1, old.as_ref())
            .unwrap();
        let (game, mut facts) = b.read_step::<Value>(&value).unwrap();
        if rev == 0 {
            change(&mut facts)
        }
        let (bytes, target) = b.save_step(&game, &facts, new.as_ref()).unwrap();
        overwrite(db, s, rev, &bytes).await;
        old = Some(value);
        new = Some(target);
    }
    Match::forget_cached_heads(&s.0);
}

// checkSaves:15
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn preflight_checks_every_rewindable_decision_but_only_on_the_selected_branch() {
    testdb::replicas(|mut db, left, _| async move {
        let c = left.peer("first").await;
        let s = independent(&mut db, "check-active").await;
        command(&s, &c, "hold").await;
        rewind(&s, &c, 0).await;
        command(&s, &c, "funding").await;
        // Discarded bytes have no authority over this branch.
        if db
            .query_opt("SELECT 1 FROM native_steps WHERE id=$1 AND rev=1", &[&s.0])
            .await
            .unwrap()
            .is_some()
        {
            overwrite(&db, &s, 1, b"discarded").await;
        }
        expect(&mut db, 1, 0, 0).await;
        let bad = fresh(&mut db, "bad ancestor").await;
        command(&bad, &c, "hold").await;
        let (_, mut bytes) = frame(&db, &bad, 0).await;
        *bytes.last_mut().unwrap() ^= 128;
        overwrite(&db, &bad, 0, &bytes).await;
        let seed = fresh(&mut db, "unrelated deck").await;
        let mut doc = solo::saved(&db, &seed).await;
        doc["seed"] = "other".into();
        solo::replace(&db, &seed, &doc).await;
        for ancestor in [false, true] {
            let s = fresh(&mut db, "unknown continuation").await;
            if ancestor {
                command(&s, &c, "hold").await;
            }
            change_root(&db, &s, |f| f["payment"] = json!({"version":0,"digest":0})).await;
        }
        expect(&mut db, 1, 0, 4).await;
        // Action order isn't saved. Semantic questions rebind even across
        // a changed release, a fork or a pending private preference.
        for state in ["current", "rewound", "timing", "previous", "compatible"] {
            let s = fresh(&mut db, state).await;
            match state {
                "previous" => change_root(&db, &s, |f| f["v"] = 7.into()).await,
                "compatible" => {
                    seed_version(&db, &s).await;
                }
                "timing" => {
                    let r = left.peer("second").await;
                    command(&s, &r, "funding").await;
                }
                "rewound" => {
                    let mut doc = solo::saved(&db, &s).await;
                    doc["revision"] = 1.into();
                    solo::replace(&db, &s, &doc).await;
                }
                _ => {}
            }
            let v = s.watch(&c).await;
            let m: Match = serde_json::from_value(solo::saved(&db, &s).await).unwrap();
            let (_, bytes) = frame(&db, &s, 0).await;
            let b = m.binding(0);
            let frame = b.open_step(&bytes, None).unwrap();
            let (game, _) = b.resume_step::<Value>(&frame).unwrap();
            for action in game.menu(Corp).iter().rev() {
                let key = board::SignedMenu::earlier_offer(&m, &game, Corp, action.clone());
                assert!(actions(&v).iter().any(|a| a["key"] == key));
            }
        }
        let end = independent(&mut db, "closed result").await;
        end.act(&c, "concede").await;
        for property in ["guestExpiresAt", "heistAbandoned"] {
            let x = fresh(&mut db, "retired game").await;
            let mut doc = solo::saved(&db, &x).await;
            if property == "heistAbandoned" {
                doc["heistSeed"] = "raid".into();
                doc[property] = true.into();
            } else {
                doc[property] = 1.into();
            }
            solo::replace(&db, &x, &doc).await;
        }
        expect(&mut db, 6, 1, 4).await;

        // A failed frame query is an operator error. It must not look like
        // a bad game or a successful check of only the readable branches.
        db.batch_execute(
            "CREATE TEMPORARY TABLE native_steps AS
             SELECT id,rev,parent FROM native_steps",
        )
        .await
        .unwrap();
        let error = check(&mut db, 0).await.unwrap_err();
        assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::UNDEFINED_COLUMN)
        );
    })
    .await;
}

// checkSaves:92
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn unfinished_consent_keeps_a_terminal_parent_playable_until_the_rewind_closes() {
    testdb::replicas(|mut db, left, _| async move {
        let c = left.peer("first").await;
        left.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[])
            .await
            .unwrap();
        let s = fresh(&mut db, "terminal").await;
        s.act(&c, "concede").await;
        let view = s.watch(&c).await;
        assert_eq!(view["view"]["winner"], "runner");
        expect(&mut db, 1, 0, 0).await;
        change_root(&db, &s, |f| f["v"] = 9.into()).await;
        expect(&mut db, 0, 1, 0).await;
        change_root(&db, &s, |f| f["payment"] = json!({"version":0,"digest":0})).await;
        expect(&mut db, 0, 0, 1).await;
        // Also reject a missing opening before even asking for consent.
        let start = frame(&db, &s, 0).await.1;
        overwrite(&db, &s, 0, b"").await;
        let original = solo::saved(&db, &s).await;
        let args = s.stamp(&view, json!({"to":0}));
        assert!(
            c.request("rewind", args.clone(), "missing-parent")
                .await
                .is_err()
        );
        assert_eq!(solo::saved(&db, &s).await, original);
        overwrite(&db, &s, 0, &start).await;
        for (n, restriction) in [
            json!({"shares":["corp","runner"]}),
            json!({"votes":["corp","runner"]}),
            json!({"replayRevealed":true}),
            json!({"shares":["runner"],"grantedView":"runner"}),
            json!({"guestExpiresAt":1}),
            json!({"replayExpiresAt":1}),
        ]
        .into_iter()
        .enumerate()
        {
            let mut closed = original.clone();
            closed
                .as_object_mut()
                .unwrap()
                .extend(restriction.as_object().unwrap().clone());
            solo::replace(&db, &s, &closed).await;
            expect(&mut db, 0, 0, 0).await;
            assert!(
                c.request("rewind", args.clone(), &format!("closed-{n}"))
                    .await
                    .is_err()
            );
            assert_eq!(solo::saved(&db, &s).await, closed);
        }
        let mut waiting = original;
        waiting["shares"] = json!(["corp"]);
        solo::replace(&db, &s, &waiting).await;
        expect(&mut db, 0, 0, 1).await;
    })
    .await;
}

// checkSaves:141
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn missing_frames_block_an_open_game_and_a_reopenable_result_until_expiry() {
    testdb::replicas(|mut db, left, _| async move {
        let live = independent(&mut db, "open").await;
        let closed = independent(&mut db, "complete").await;
        closed.act(&left.peer("first").await, "concede").await;
        overwrite(&db, &live, 0, b"").await;
        db.execute("DELETE FROM native_steps WHERE id=$1", &[&closed.0])
            .await
            .unwrap();
        expect(&mut db, 0, 0, 2).await;
        let mut doc = solo::saved(&db, &closed).await;
        doc["replayExpired"] = true.into();
        solo::replace(&db, &closed, &doc).await;
        expect(&mut db, 0, 0, 1).await;
        let mut doc = solo::saved(&db, &live).await;
        doc["guestExpiresAt"] = 1.into();
        solo::replace(&db, &live, &doc).await;
        expect(&mut db, 0, 0, 0).await;
    })
    .await;
}
