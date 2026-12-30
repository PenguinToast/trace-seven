//! A policy sample belongs to the substantive decision. A policy plan may
//! commit its private memory only if the exact precomputation input survives.
use super::super::sample;
use crate::native::{
    matches::{
        Input, Match,
        opponent::{Mode, Offer},
    },
    rooms::deck::opponent,
    testdb::{self, Peer},
};
use serde_json::{Value, json};
use tokio_postgres::Client;
use trace7_live::manual::{
    Action,
    Side::{Corp, Runner},
};

async fn open(p: &Peer) -> String {
    let deck = opponent(&json!("starter-runner"), trace7_command::Side::Runner).unwrap();
    p.send(
        "solo",
        json!({"level":1,"side":"runner","enemy":"starter-corp","deck":deck}),
    )
    .await
    .as_str()
    .unwrap()
    .to_owned()
}

async fn runner(p: &Peer, id: &str, key: &str) {
    let state = p.send("watch", json!({"match":id})).await;
    let mut args =
        json!({"match":id,"revision":state["brief"]["revision"],"branch":state["brief"]["branch"]});
    let op = if key == "rewind" {
        args["to"] = 1.into();
        "rewind"
    } else {
        if key == "continue" {
            assert_eq!(state["view"]["phase"], "response");
        }
        args["key"] = if matches!(key, "keep" | "continue") {
            state["view"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["kind"] == key)
                .unwrap()["key"]
                .clone()
        } else {
            key.into()
        };
        "move"
    };
    p.send(op, args).await;
}

async fn corp(db: &mut Client, id: &str, a: Action) {
    let tx = db.transaction().await.unwrap();
    let mut m = Match::load(&tx, id, "first", true).await.unwrap();
    let (mut g, head) = m.position(&tx, m.head).await.unwrap();
    let i = g.menu(Corp).iter().position(|choice| *choice == a).unwrap();
    let choice = crate::native::matches::plan::Choice::single(&g, Corp, i).unwrap();
    m.advance_one(&tx, &mut g, &head, Corp, Input::Move(choice))
        .await
        .unwrap();
    m.persist(&tx).await.unwrap();
    tx.commit().await.unwrap();
}

async fn decision(db: &mut Client, id: &str) -> (i32, f64) {
    let tx = db.transaction().await.unwrap();
    let m = Match::load(&tx, id, "first", false).await.unwrap();
    let (game, head) = m.position(&tx, m.head).await.unwrap();
    let n = game.trusted_game().decision_number();
    let roll = sample(&m.seed, &game.observation(Corp).unwrap(), n).unwrap();
    let wire = m.snapshot(&game, &head, Runner).to_string();
    assert!(!wire.contains("decisionNumber"));
    assert!(!wire.contains("decision_number"));
    assert!(!wire.contains(&m.seed));
    (m.head, roll)
}

// moveStorage:17
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_private_roll_survives_preferences_responses_cold_recovery_and_the_same_play_on_a_fork() {
    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let p = left.peer("first").await;
            let id = open(&p).await;
            corp(&mut db, &id, Action::Keep).await;
            runner(&p, &id, "keep").await;
            let (opening, roll) = decision(&mut db, &id).await;
            runner(&p, &id, "funding").await;
            assert_eq!(decision(&mut db, &id).await.1, roll);
            for key in ["funding", "hold", "continue"] {
                runner(&p, &id, key).await;
            }
            let (at, after) = decision(&mut db, &id).await;
            assert_eq!(after, roll);
            assert!(at > opening);
            corp(&mut db, &id, Action::Credit).await;
            let next = decision(&mut db, &id).await;
            assert_ne!(next.1, roll);
            Match::forget_cached_heads(&id);
            assert_eq!(decision(&mut db, &id).await, next);
            let q = right.resume(&p);
            runner(&q, &id, "rewind").await;
            runner(&q, &id, "keep").await;
            let (at, repeated) = decision(&mut db, &id).await;
            assert!(at > opening);
            assert_eq!(repeated, roll);
            corp(&mut db, &id, Action::Credit).await;
            assert_eq!(decision(&mut db, &id).await.1, next.1);
            runner(&q, &id, "concede").await;
            let wire = q
                .send(
                    "replay",
                    json!({"match":id,"perspective":"runner","formatVersion":3}),
                )
                .await
                .to_string();
            assert!(!wire.contains("decisionNumber"));
            assert!(!wire.contains("decision_number"));
        })
    })
    .await;
}

async fn offer(db: &mut Client, p: &Peer, id: &str) -> Offer {
    let tx = db.transaction().await.unwrap();
    let offer = Offer::read(&tx, &p.identity, id, Some(0), Mode::Timer)
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    offer
}

async fn state(db: &mut Client, id: &str) -> (Value, Option<Box<trace7_ai::Memory>>) {
    let tx = db.transaction().await.unwrap();
    let m = Match::load(&tx, id, "first", false).await.unwrap();
    let (_, head) = m.position(&tx, m.head).await.unwrap();
    (json!(m), head.memory)
}

// moveStorage:69
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn planning_uses_no_transaction_and_a_stale_timer_cannot_append_or_replace_memory() {
    testdb::replicas(|mut db,left,_|Box::pin(async move{
        let p=left.peer("first").await;
        let id=open(&p).await;
        let stale=offer(&mut db,&p,&id).await;
        db.execute("UPDATE native_matches SET data=data || '{\"recordingEpoch\":1}'::jsonb WHERE id=$1",&[&id]).await.unwrap();
        // Every offer has released its read snapshot before planning, even
        // if later rejected. No locks or database references enter plan().
        let bad=stale.plan();
        let tx=db.transaction().await.unwrap();
        assert!(bad.apply(&tx,&p.identity).await.unwrap().is_none());
        tx.commit().await.unwrap();
        let (before,memory)=state(&mut db,&id).await;
        assert_eq!(before["revision"],0);
        assert!(memory.is_none());
        let fresh=offer(&mut db,&p,&id).await;
        let duplicate=offer(&mut db,&p,&id).await;
        let expected={
            let tx=db.transaction().await.unwrap();
            let mut m=Match::load(&tx,&id,"first",false).await.unwrap();
            let (game,head)=m.position(&tx,m.head).await.unwrap();
            tx.commit().await.unwrap();
            let candidate=m.plan_opponent(&game,&head).unwrap();
            assert!(head.memory.is_none());
            candidate.memory.unwrap()
        };
        let next=fresh.plan();
        let tx=db.transaction().await.unwrap();
        let update=next.apply(&tx,&p.identity).await.unwrap().unwrap();
        assert_eq!(update.notifications.len(),1);
        tx.commit().await.unwrap();
        Match::forget_cached_heads(&id);
        let saved=state(&mut db,&id).await;
        assert_eq!(saved.0["revision"],1);
        assert_eq!(saved.1.as_deref(),Some(expected.as_ref()));
        assert!(saved.0.get("memory").is_none());
        let retry=duplicate.plan();
        let tx=db.transaction().await.unwrap();
        assert!(retry.apply(&tx,&p.identity).await.unwrap().is_none());
        tx.commit().await.unwrap();
        assert_eq!(state(&mut db,&id).await,saved);
    })).await;
}
