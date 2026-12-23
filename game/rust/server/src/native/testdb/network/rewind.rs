use super::*;
use crate::native::testdb::{Node, fresh_offer};

async fn history(socket: &mut Socket, game: &Value) -> Vec<Value> {
    socket.send("history", json!({"match":game})).await["history"]
        .as_array()
        .unwrap()
        .clone()
}

fn proposal(board: &Value, agree: bool) -> Value {
    merge(
        Socket::stamp(board),
        json!({"proposal":board["rewind"]["proposal"],"agree":agree}),
    )
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn rewind_after_a_response_keeps_discards_private_and_requires_a_fresh_second_seat_confirmation()
 {
    replicas(|_, left, right| Box::pin(exercise(left, right))).await
}

async fn exercise(left: Node, right: Node) {
    let (north, south) = (left.member("Player_a").await, left.member("Player_b").await);
    let (mut a, mut b) = (north.socket().await, south.socket().await);
    let mut stranger = left.member("Player_c").await.socket().await;
    let (_, game) = a.deal(&mut b, false).await;
    let opening = a.watch(&game).await;
    a.answer(&opening, "keep").await;
    b.play(&game, "keep").await;
    for _ in 0..3 {
        a.play(&game, "credit").await;
    }
    a.play(&game, "end-turn").await;
    let discard = a.watch(&game).await;
    assert!(
        discard["view"]["promptMessage"]["key"]
            .as_str()
            .unwrap()
            .contains("Discard")
    );
    let selected = &discard["view"]["actions"][0];
    a.answer(&discard, "select").await;
    let mine = history(&mut a, &game).await;
    let theirs = history(&mut b, &game).await;
    let last = mine.last().unwrap();
    let item = theirs.last().unwrap();
    let private = &selected["labelMessage"];
    assert!(private.is_object());
    assert!(
        last["labelMessage"] == *private
            || last["labelMessage"]
                .to_string()
                .contains(&private.to_string())
    );
    assert_eq!(item["labelMessage"], json!({"key":"Corp decision"}));
    assert!(!item.to_string().contains(&private.to_string()));
    let event = &item["eventMessage"];
    assert_eq!(
        event["message"],
        json!({"key":"Corp discards {n}","args":{"n":1}})
    );
    assert_eq!(
        theirs
            .iter()
            .filter(
                |row| row["eventMessage"]["message"]["key"] == "Corp gains {credits}"
                    && row["eventMessage"]["message"]["args"]["credits"]["args"]["n"] == 1
            )
            .count(),
        3
    );
    assert_eq!(last["rev"], discard["brief"]["revision"]);
    for (i, row) in mine.iter().enumerate() {
        assert_eq!(row["rev"], i);
    }
    let mut masked = item.clone();
    for field in ["event", "eventMessage"] {
        masked.as_object_mut().unwrap().remove(field);
    }
    for op in ["chat", "history", "rewind", "answer"] {
        stranger
            .reject(op, json!({"match":game}), "table unavailable")
            .await;
    }
    for text in ["  ".to_owned(), "x".repeat(501)] {
        a.reject("chat", json!({"match":game,"text":text}), "")
            .await;
    }
    b.play(&game, "credit").await;
    let table = b.watch(&game).await;
    for i in 0..64 {
        b.send(
            "chat",
            json!({"match":game,"text":format!("Note {i}"),"side":"corp"}),
        )
        .await;
    }
    let message = json!({"match":game,"text":"  Can we redo the discard?  "});
    for _ in 0..2 {
        assert_eq!(
            a.request_id("chat", message.clone(), "ask").await["value"],
            65
        );
    }
    let board = b.watch(&game).await;
    let chat = board["chat"].as_array().unwrap();
    assert_eq!(chat.len(), 64);
    let first = chat[0]["at"].as_u64().unwrap();
    let end = chat[63]["at"].as_u64().unwrap();
    assert!(first > 0 && end >= first);
    assert_eq!(
        chat[0],
        json!({"n":2,"text":"Note 1","side":"runner","name":"Player_b","mine":true,"at":first})
    );
    assert_eq!(
        chat[63],
        json!({"n":65,"text":"Can we redo the discard?","side":"corp","name":"Player_a","at":end})
    );
    assert_eq!(Socket::stamp(&board), Socket::stamp(&table));
    a.send(
        "rewind",
        merge(
            Socket::stamp(&table),
            json!({"to":discard["brief"]["revision"]}),
        ),
    )
    .await;
    let pending = b.watch(&game).await;
    assert_eq!(pending["rewind"]["point"], masked);
    let owner_history = history(&mut a, &game).await;
    assert_eq!(
        a.watch(&game).await["rewind"]["point"],
        owner_history[owner_history.len() - 2]
    );
    let approval = proposal(&pending, true);
    a.reject("answer", approval.clone(), "").await;
    b.reject(
        "answer",
        merge(approval.clone(), json!({"proposal":"wrong"})),
        "",
    )
    .await;
    a.reject(
        "move",
        merge(Socket::stamp(&pending), json!({"key":"undo"})),
        "",
    )
    .await;
    let old_credit = table["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["kind"] == "credit")
        .unwrap();
    b.reject(
        "move",
        merge(Socket::stamp(&pending), json!({"key":old_credit["key"]})),
        "",
    )
    .await;
    b.reject(
        "rewind",
        merge(Socket::stamp(&pending), json!({"to":0})),
        "",
    )
    .await;
    drop((a, b));
    let (mut a, mut b) = (
        right.resume(&north).socket().await,
        right.resume(&south).socket().await,
    );
    assert_eq!(b.watch(&game).await, pending);
    b.send("chat", json!({"match":game,"text":"OK"})).await;
    let replies = [
        b.enqueue("answer", approval.clone()),
        b.enqueue("answer", approval.clone()),
    ];
    let mut accepted = 0;
    for id in replies {
        accepted += usize::from(b.next(|v| v["id"] == id).await["error"].is_null());
    }
    assert_eq!(accepted, 1);
    let restored = a.watch(&game).await;
    assert!(
        history(&mut b, &game)
            .await
            .iter()
            .all(|row| row["eventMessage"] != *event)
    );
    fresh_offer(&restored["view"], &discard["view"]);
    assert!(restored.get("rewind").is_none());
    assert_eq!(
        restored["lastRewind"],
        json!({"by":"corp","count":2,"branch":1,"turn":discard["view"]["turn"]})
    );
    assert_eq!(restored["undo"], false);
    assert_eq!(
        restored["chat"].as_array().unwrap().last().unwrap()["n"],
        66
    );
    assert_eq!(
        restored["brief"]["branch"],
        table["brief"]["branch"].as_i64().unwrap() + 1
    );
    b.reject(
        "rewind",
        merge(
            Socket::stamp(&restored),
            json!({"to":table["brief"]["revision"]}),
        ),
        "",
    )
    .await;
    for cancel in [true, false] {
        let request = merge(Socket::stamp(&b.watch(&game).await), json!({"to":0}));
        b.send("rewind", request).await;
        let p = if cancel { &mut b } else { &mut a };
        let state = p.watch(&game).await;
        a.reject("answer", merge(approval.clone(), Socket::stamp(&state)), "")
            .await;
        let p = if cancel { &mut b } else { &mut a };
        p.send("answer", proposal(&state, false)).await;
        assert_eq!(a.watch(&game).await["view"], restored["view"]);
    }
    let request = merge(Socket::stamp(&b.watch(&game).await), json!({"to":0}));
    b.send("rewind", request).await;
    let state = a.watch(&game).await;
    a.send("answer", proposal(&state, true)).await;
    fresh_offer(&a.watch(&game).await["view"], &opening["view"]);
    assert!(history(&mut a, &game).await.is_empty());
    a.play(&game, "keep").await;
    let fork = history(&mut a, &game).await;
    assert_eq!(fork.len(), 1);
    assert_eq!(fork[0]["rev"], 0);
    let request = merge(
        Socket::stamp(&a.watch(&game).await),
        json!({"to":discard["brief"]["revision"]}),
    );
    a.reject("rewind", request, "").await;
    b.play(&game, "concede").await;
    a.send("chat", json!({"match":game,"text":"Good game!"}))
        .await;
    assert_eq!(
        b.watch(&game).await["chat"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["text"],
        "Good game!"
    );
    let tape = b
        .send("replay", json!({"match":game,"perspective":"runner"}))
        .await;
    assert_eq!(tape["views"].as_array().unwrap().len(), 3);
}
