//! Verify command ownership at the real socket FIFO while PostgreSQL is
//! blocking the archive request. Native reads have no child-process owner.
use super::*;
use crate::native::{rooms::deck::opponent, testdb::Socket};
use tokio::time::{Duration, sleep, timeout};
use tokio_postgres::Transaction;

async fn solo(socket: &mut Socket) -> Value {
    let deck = opponent(&json!("starter-corp"), trace7_command::Side::Corp).unwrap();
    socket
        .send(
            "solo",
            json!({"side":"corp","level":1,"deck":deck,"enemy":"starter-runner"}),
        )
        .await
}

/// Wait on the exact lock dependency instead of assuming any elapsed time
/// means an archive request has reached the database.
async fn blocked(tx: &Transaction<'_>, reader: &Socket, game: &Value) -> (String, i32) {
    tx.batch_execute("LOCK TABLE native_steps IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let id = reader.enqueue("history", json!({"match":game}));
    let pid = timeout(Duration::from_secs(4), async {
        loop {
            if let Some(row) = tx
                .query_opt(
                    "SELECT pid FROM pg_locks WHERE relation='native_steps'::regclass
                 AND NOT granted AND pg_backend_pid()=ANY(pg_blocking_pids(pid)) LIMIT 1",
                    &[],
                )
                .await
                .unwrap()
            {
                break row.get(0);
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("history never reached this recording");
    (id, pid)
}

// archiveQueue:49
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_blocked_archive_read_keeps_socket_order_without_blocking_another_seats_commit() {
    testdb::replicas(|mut db, left, _| {
        Box::pin(async move {
            let mut reader = left.peer("Reader").await.socket().await;
            let mut other = left.peer("Other").await.socket().await;
            let game = solo(&mut reader).await;
            let tx = db.transaction().await.unwrap();
            let (history, _) = blocked(&tx, &reader, &game).await;
            let speed = reader.enqueue("playSpeed", json!({"speed":1}));
            let room = timeout(
                Duration::from_secs(3),
                other.send(
                    "room",
                    json!({"format":"starter","side":"corp","private":false}),
                ),
            )
            .await
            .expect("an unrelated write stalled behind history");
            assert!(room.is_string());
            assert!(
                timeout(
                    Duration::from_millis(50),
                    reader.next(|frame| frame["id"] == speed || frame["id"] == history)
                )
                .await
                .is_err()
            );
            tx.rollback().await.unwrap();
            let first = reader
                .next(|frame| frame["id"] == speed || frame["id"] == history)
                .await;
            assert_eq!(first["id"], history);
            assert!(first["value"]["history"].is_array(), "{first}");
            assert!(reader.next(|frame| frame["id"] == speed).await["error"].is_null());
            other
                .reject("history", json!({"match":game}), "unavailable")
                .await;
            db.execute("DELETE FROM sessions WHERE owner='Reader'", &[])
                .await
                .unwrap();
            let id = reader.enqueue("history", json!({"match":game}));
            let denied = reader
                .next(|frame| frame["id"] == id || frame["close"].is_number())
                .await;
            assert_eq!(denied["close"], 4001);
        })
    })
    .await
}

// archiveQueue:37
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_interrupted_history_read_leaves_the_live_board_and_next_read_available() {
    testdb::replicas(|mut db, left, _| {
        Box::pin(async move {
            let mut reader = left.peer("Reader").await.socket().await;
            let game = solo(&mut reader).await;
            let tx = db.transaction().await.unwrap();
            let (history, pid) = blocked(&tx, &reader, &game).await;
            let cancelled: bool = tx
                .query_one("SELECT pg_cancel_backend($1)", &[&pid])
                .await
                .unwrap()
                .get(0);
            assert!(cancelled);
            let err = reader.next(|frame| frame["id"] == history).await;
            assert!(
                err["error"].is_string()
                    && !err["error"].as_str().unwrap().contains("pg_cancel_backend"),
                "{err}"
            );
            tx.rollback().await.unwrap();
            assert_eq!(reader.watch(&game).await["brief"]["id"], game);
            assert!(reader.send("history", json!({"match":game})).await["history"].is_array());
        })
    })
    .await
}

// archiveQueue:12
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_reused_request_id_cannot_move_an_outstanding_read_to_a_different_socket() {
    testdb::replicas(|mut db, left, _| {
        Box::pin(async move {
            let owner = left.peer("Reader").await;
            let mut a = owner.socket().await;
            let mut b = left.peer("Other").await.socket().await;
            let game = solo(&mut a).await;
            let tx = db.transaction().await.unwrap();
            let (id, _) = blocked(&tx, &a, &game).await;
            // A denied request keeps its own caller and authorization while a
            // different read is pending. A socket close cannot transfer a reply.
            left.guest("guest")
                .reject(
                    "adminReplay",
                    json!({"admin":false}),
                    "Sign in to use this feature.",
                )
                .await;
            drop(a);
            tx.rollback().await.unwrap();
            let denied = b.request_id("history", json!({"match":game}), &id).await;
            assert_eq!(denied["error"], "Table unavailable");
            assert!(denied.get("value").is_none());
            let mut again = owner.socket().await;
            let response = again
                .request_id("history", json!({"match":game}), &id)
                .await;
            assert!(response["value"]["history"].is_array());
        })
    })
    .await
}
