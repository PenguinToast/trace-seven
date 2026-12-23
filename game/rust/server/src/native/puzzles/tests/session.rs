//! Puzzle command fixtures. All work is performed by the native dispatcher
//! against one fresh schema. Only fixture setup and inspection use SQL.
pub(super) use crate::native::testdb::{Peer, replicas};
pub(super) use serde_json::{Value, json};
pub(super) use tokio_postgres::Client;
pub(super) const OFFICIAL: &str = "pocket-change";

pub(super) async fn definition(db: &Client, id: &str) -> Value {
    db.query_one("SELECT definition FROM puzzle_catalog WHERE id=$1", &[&id])
        .await
        .unwrap()
        .get(0)
}

pub(super) fn address(row: &Value) -> Value {
    json!({"draft":row["id"],"revision":row["revision"]})
}

pub(super) fn edit(row: &Value, puzzle: &Value) -> Value {
    let mut fields = address(row);
    fields["puzzle"] = puzzle.clone();
    fields
}

pub(super) fn grant(row: &Value, visibility: &str) -> Value {
    let mut fields = address(row);
    fields["visibility"] = visibility.into();
    fields
}

pub(super) async fn create(author: &Peer, p: &Value) -> Value {
    author.send("savePuzzleDraft", json!({"puzzle":p})).await
}

pub(super) async fn publish(author: &Peer, row: &Value, visibility: &str) -> Value {
    author.send("publishPuzzle", grant(row, visibility)).await
}

pub(super) async fn posted(db: &Client, id: &Value) -> usize {
    db.query(
        "SELECT 1 FROM puzzle_comments WHERE puzzle=$1",
        &[&id.as_str().unwrap()],
    )
    .await
    .unwrap()
    .len()
}

pub(super) async fn watch(peer: &Peer, id: &Value) -> Value {
    peer.send("watch", json!({"match":id})).await
}

pub(super) fn stamp(snapshot: &Value) -> Value {
    let brief = &snapshot["brief"];
    json!({"match":brief["id"],"revision":brief["revision"],"branch":brief["branch"]})
}

pub(super) async fn play(peer: &Peer, id: &Value, kind: &str) -> Value {
    let state = watch(peer, id).await;
    let mut fields = stamp(&state);
    fields["key"] = state["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == kind)
        .map(|a| a["key"].clone())
        .unwrap_or_else(|| kind.into());
    peer.send("move", fields).await
}

pub(super) async fn until_solver(peer: &Peer, id: &Value, solver: &str) -> Value {
    for _ in 0..200 {
        let state = watch(peer, id).await;
        assert!(state["brief"].get("puzzlePlan").is_none());
        assert!(state.get("botError").is_none(), "{}", state["botError"]);
        if state["view"]["decision"] == solver || state["view"]["winner"].is_string() {
            return state;
        }
        let rev = i32::try_from(state["brief"]["revision"].as_i64().unwrap()).unwrap();
        assert!(
            peer.opponent(id.as_str().unwrap(), rev).await,
            "timer stuck at {}",
            state["view"]["phase"]
        );
    }
    panic!("opponent never reached the solver turn")
}

pub(super) async fn saved(db: &Client, id: &Value) -> Value {
    db.query_one(
        "SELECT data FROM native_matches WHERE id=$1",
        &[&id.as_str().unwrap()],
    )
    .await
    .unwrap()
    .get(0)
}

pub(super) async fn deadline(db: &mut Client, id: &Value, key: &str) {
    let game = id.as_str().unwrap();
    assert_eq!(
        db.execute(
            "UPDATE native_matches SET data=jsonb_set(data,ARRAY[$2::text],'1') WHERE id=$1",
            &[&game, &key]
        )
        .await
        .unwrap(),
        1
    );
    crate::native::matches::retention::maintain_at(db, game, crate::native::now())
        .await
        .unwrap();
}

pub(super) use crate::native::testdb::fresh_offer;

pub(super) async fn submit(peer: &Peer, state: &Value, movement: &Value) {
    let mut fields = stamp(state);
    fields["key"] = crate::native::matches::solver_key(&state["view"], movement);
    peer.send("move", fields).await;
}

pub(super) async fn solve(peer: &Peer, id: &Value, definition: &Value) -> Value {
    let side = definition["side"].as_str().unwrap();
    for step in definition["moves"].as_array().unwrap() {
        let state = until_solver(peer, id, side).await;
        submit(peer, &state, step).await;
    }
    until_solver(peer, id, side).await
}

/// A walkthrough is recording-only. Match the opening board and each
/// visible fact, without manufacturing authenticated live controls.
pub(super) fn demo_opening(tape: &Value, live: &Value) {
    assert_eq!(tape["actions"], json!([]));
    assert!(!live["actions"].as_array().unwrap().is_empty());
    let mut expected = live.clone();
    for key in [
        "actions",
        "responses",
        "nextActions",
        "nextUnavailable",
        "prepare",
        "unavailable",
        "pause",
        "holding",
        "manualWindows",
        "manualFunding",
        "reviewPrograms",
        "stops",
        "window",
    ] {
        expected.as_object_mut().unwrap().remove(key);
    }
    // Live games advertise receipt support even before the first event.
    assert_eq!(expected["receipts"], true);
    assert_eq!(expected["events"], json!([]));
    expected.as_object_mut().unwrap().remove("receipts");
    expected.as_object_mut().unwrap().remove("events");
    assert_eq!(expected["eventCount"], 0);
    expected.as_object_mut().unwrap().remove("eventCount");
    expected["actions"] = json!([]);
    // The expanded legacy replay reader supplies captions alongside the
    // structured messages. Compare the actual data independently of locale.
    let mut recorded = tape.clone();
    if let Some(legacy) = recorded.as_object_mut().unwrap().remove("log") {
        assert!(live.get("log").is_none());
        let messages = recorded["logMessages"].as_array_mut().unwrap();
        assert_eq!(legacy.as_array().unwrap().len(), messages.len());
        for message in messages {
            assert!(message.as_object_mut().unwrap().remove("raw").is_some());
        }
    }
    assert_eq!(recorded, expected);
}
