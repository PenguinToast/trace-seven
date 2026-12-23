use super::super::*;
use crate::native::{
    matches::{Input, store, test_seats},
    rooms::deck::opponent,
    testdb::{self, Peer},
};
use serde_json::{Value, json};
use tokio_postgres::Client;
use trace7_command::Side as Seat;
use trace7_live::manual::Side::{Corp, Runner};

#[test]
fn only_a_fixed_hard_practice_bot_may_inspect_the_other_registration() {
    let mut seats = test_seats();
    let player = opponent(&json!("spar-hb"), Seat::Corp).unwrap();
    seats["corp"]["deck"] = player.clone();
    seats["runner"]["deck"] = opponent(&json!("spar-shaper"), Seat::Runner).unwrap();
    seats["runner"]["owner"] = "AI".into();
    let mut m: Match = serde_json::from_value(json!({
        "id":"decks","seed":"decks","at":1,"head":0,"revision":0,"branch":0,
        "title":"Practice","seats":seats,"score":{},"level":2
    }))
    .unwrap();
    let expected: List = serde_json::from_value(player["cards"].clone()).unwrap();
    assert!(!expected.is_empty());
    assert_eq!(m.practice_list(Runner), Some(expected));
    assert_eq!(m.practice_list(Corp), None);
    for level in [0, 1, 3] {
        m.settings.insert("level".into(), level.into());
        assert!(m.practice(Runner));
        assert_eq!(m.practice_list(Runner), None);
    }
    m.settings.insert("level".into(), 2.into());
    for (k, v) in [
        ("chapter", json!(1)),
        ("lesson", json!("firstRun")),
        ("puzzle", json!("p")),
        ("room", json!("r")),
    ] {
        m.settings.insert(k.into(), v);
        assert!(!m.practice(Runner));
        assert_eq!(m.practice_list(Runner), None);
        m.settings.remove(k);
    }
}

fn seen(n: u8) -> Memory {
    let m: Memory = serde_json::from_value(json!({"knowledge":{"shown":{"palisade":n}}})).unwrap();
    assert_ne!(m, Memory::default());
    m
}
async fn starter(p: &Peer) -> String {
    let deck = opponent(&json!("starter-corp"), Seat::Corp).unwrap();
    p.send(
        "solo",
        json!({"level":1,"side":"corp","deck":deck,"enemy":"starter-runner"}),
    )
    .await
    .as_str()
    .unwrap()
    .into()
}

async fn read(db: &mut Client, key: &str) -> Match {
    let tx = db.transaction().await.unwrap();
    let m = Match::load(&tx, key, "first", false).await.unwrap();
    tx.commit().await.unwrap();
    m
}

// Seed the same typed memory that the bot would commit, keeping the human
// move constant so the AI policy cannot change the checkpoint under test.
async fn hold(db: &mut Client, key: &str, n: u8) {
    let tx = db.transaction().await.unwrap();
    let mut m = Match::load(&tx, key, "first", true).await.unwrap();
    let (mut game, mut point) = m.position(&tx, m.head).await.unwrap();
    point.memory = Some(Box::new(seen(n)));
    m.advance_one(&tx, &mut game, &point, Corp, Input::Preference("hold"))
        .await
        .unwrap();
    m.persist(&tx).await.unwrap();
    tx.commit().await.unwrap();
}

async fn step(db: &mut Client, key: &str, at: i32, from: Option<u32>, n: Option<u8>) {
    let tx = db.transaction().await.unwrap();
    let m = Match::load(&tx, key, "first", false).await.unwrap();
    let (_, point) = m.position(&tx, at).await.unwrap();
    assert_eq!(point.test_frame().parent(), from);
    assert_eq!(point.memory.as_deref(), n.map(seen).as_ref());
    tx.commit().await.unwrap();
}

async fn act(p: &Peer, key: &str, mut args: Value) {
    let v = p.send("watch", json!({"match":key})).await;
    args["match"] = key.into();
    for field in ["branch", "revision"] {
        args[field] = v["brief"][field].clone();
    }
    p.send(
        if args["to"].is_null() {
            "move"
        } else {
            "rewind"
        },
        args,
    )
    .await;
}

async fn retire(db: &mut Client, key: &str) {
    let tx = db.transaction().await.unwrap();
    let mut m = Match::load(&tx, key, "first", true).await.unwrap();
    m.title = "Skirmish · Adaptive".into();
    m.seats[Runner].name = "Adaptive".into();
    m.settings.insert("level".into(), 3.into());
    m.settings
        .insert("adaptive".into(), json!({"tier":2,"observer":seen(2)}));
    m.persist(&tx).await.unwrap();
    tx.commit().await.unwrap();
}
fn resumed(m: &Match) {
    assert_eq!(m.option("level"), 1);
    assert_eq!(m.seats[Runner].name, "Operator");
    assert_eq!(m.title, "Skirmish · Operator");
    assert!(m.winner.is_none());
    assert!(m.settings.get("adaptive").is_none());
    assert_eq!(m.practice_list(Runner), None);
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn retired_live_and_reopened_games_keep_the_bot_memory_without_observer_knowledge() {
    testdb::replicas(|mut db, left, right| async move {
        let p = left.peer("first").await;
        let key = starter(&p).await;
        hold(&mut db, &key, 1).await;
        retire(&mut db, &key).await;
        let p = right.resume(&p);
        resumed(&read(&mut db, &key).await);
        let open = store::lobby(&db, "first").await.unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0]["level"], 1);
        act(&p, &key, json!({"key":"concede"})).await;
        retire(&mut db, &key).await;
        let next = p.send("rematch", json!({"match":key})).await;
        resumed(&read(&mut db, next.as_str().unwrap()).await);
        let closed = read(&mut db, &key).await;
        assert_eq!(closed.option("level"), 3);
        assert_eq!(closed.winner, Some(Runner.into()));
        assert_eq!(closed.seats[Runner].name, "Adaptive");
        act(&p, &key, json!({"to":1})).await;
        resumed(&read(&mut db, &key).await);
        step(&mut db, &key, 1, Some(0), Some(1)).await;
        act(&p, &key, json!({"key":"funding"})).await;
        step(&mut db, &key, 4, Some(1), Some(1)).await;
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn unchanged_memory_tracks_the_saved_parent_across_restart_and_multiple_forks() {
    testdb::replicas(|mut db, left, right| async move {
        let p = left.peer("first").await;
        let key = starter(&p).await;
        for (i, n) in [1, 1, 1, 2].into_iter().enumerate() {
            hold(&mut db, &key, n).await;
            step(&mut db, &key, 1 + i as i32, Some(i as u32), Some(n)).await;
        }
        let p = right.resume(&p);
        act(&p, &key, json!({"to":3})).await;
        assert_eq!(read(&mut db, &key).await.head, 3);
        step(&mut db, &key, 3, Some(2), Some(1)).await;
        act(&p, &key, json!({"key":"funding"})).await;
        // The old sibling remains an authenticated, immutable frame. Its
        // changed memory is not the base of the newly committed action.
        step(&mut db, &key, 4, Some(3), Some(2)).await;
        step(&mut db, &key, 6, Some(3), Some(1)).await;
        act(&p, &key, json!({"to":0})).await;
        assert_eq!(read(&mut db, &key).await.head, 0);
        step(&mut db, &key, 0, None, None).await;
        act(&p, &key, json!({"key":"hold"})).await;
        step(&mut db, &key, 8, Some(0), None).await;
    })
    .await;
}
