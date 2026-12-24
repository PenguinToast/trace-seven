//! Reconnect races exercise separate command pools and private socket queues
//! against an isolated schema. Locks put each retry at a known commit point.
use super::{browser::*, *};
use crate::native::{
    rooms::deck::opponent,
    testdb::{Node, Peer, Socket, clustered, replicas},
};
use tokio::time::{sleep, timeout};
use tokio_postgres::Transaction;
use trace7_command::Side;

async fn blocked(tx: &Transaction<'_>, lock: &str, blocker: Option<i32>) -> i32 {
    timeout(Duration::from_secs(5), async {
        loop {
            let rows = tx
                .query(
                    "SELECT pid FROM pg_locks WHERE locktype=$1 AND NOT granted
                AND coalesce($2,pg_backend_pid())=ANY(pg_blocking_pids(pid))",
                    &[&lock, &blocker],
                )
                .await
                .unwrap();
            if let Some(row) = rows.first() {
                return row.get(0);
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("writer never waited for {lock}"))
}

fn deal(connection: &Value) -> Value {
    json!({"side":"corp","level":1,
        "deck":opponent(&json!("starter-corp"),Side::Corp).unwrap(),
        "enemy":"starter-runner","connectionId":connection})
}

fn keep(board: &Value, connection: &Value) -> Value {
    let mut decision = Socket::stamp(board);
    decision["key"] = board["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == "keep")
        .unwrap()["key"]
        .clone();
    decision["connectionId"] = connection.clone();
    decision
}

async fn login(db: &Client, node: &Node, pilot: &Peer) -> Socket {
    let identity = &pilot.identity;
    let token = secret().unwrap();
    db.execute(
        "INSERT INTO sessions(token,owner,expires) VALUES($1,$2,now()+interval '1 hour')",
        &[&token, &identity.owner],
    )
    .await
    .unwrap();
    let identity = Identity::fixture(identity.owner.clone(), identity.user.clone(), Some(token));
    node.join(identity).socket().await
}

fn begin(socket: &Socket, op: &str, id: &str, mut command: Value) {
    command["op"] = op.into();
    command["id"] = id.into();
    socket.write(command);
}

async fn idempotent(socket: &mut Socket, op: &str, id: &str, body: &Value) -> Value {
    let v = socket.request_id(op, body.clone(), id).await;
    assert!(v["error"].is_null(), "{op} {id} {v}");
    v["value"].clone()
}

async fn reject(socket: &mut Socket, op: &str, id: &str, body: &Value, message: &str) {
    let v = socket.request_id(op, body.clone(), id).await;
    assert!(
        v["error"]
            .as_str()
            .is_some_and(|s| s.to_lowercase().contains(message)),
        "{op} {id} {v}"
    );
}

async fn only_game(db: &Client, game: &Value) {
    assert_eq!(
        db.query_one("SELECT id FROM native_matches", &[])
            .await
            .unwrap()
            .get::<_, String>(0),
        *game
    );
    assert_eq!(
        db.query("SELECT 1 FROM game_start_guards", &[])
            .await
            .unwrap()
            .len(),
        1
    );
}

const MISSING: &str = "confirm the previous request";

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn disconnected_start_authorization_commits_before_an_early_replica_retry() {
    replicas(async |mut db, left, right| {
        let pilot = left.member("pilot").await;
        let (first, connection) = pilot.connected().await;
        let mut retry = right.resume(&pilot).socket().await;
        retry.send("roomDefaults", json!({})).await;
        let body = deal(&connection);
        let tx = db.transaction().await.unwrap();
        tx.batch_execute("LOCK TABLE receipts IN ACCESS EXCLUSIVE MODE")
            .await
            .unwrap();
        begin(&first, "solo", "deal", body.clone());
        let writer = blocked(&tx, "relation", None).await;
        drop(first);
        begin(&retry, "solo", "deal", body);
        blocked(&tx, "advisory", Some(writer)).await;
        tx.rollback().await.unwrap();
        let v = retry.next(|v| v["id"] == "deal").await;
        assert!(v["value"].is_string(), "{v}");
        only_game(&db, &v["value"]).await;
        assert_eq!(retry.watch(&v["value"]).await["brief"]["id"], v["value"]);
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_original_login_can_retry_a_start_and_receipt_eviction_never_deals_twice() {
    replicas(async |db, left, right| {
        let pilot = left.member("pilot").await;
        let (first, connection) = pilot.connected().await;
        drop(first);
        let body = deal(&connection);
        let mut other = right.member("other").await.socket().await;
        reject(&mut other, "solo", "new-deal", &body, MISSING).await;
        let mut replacement = login(&db, &right, &pilot).await;
        reject(&mut replacement, "solo", "new-deal", &body, MISSING).await;
        let mut a = pilot.socket().await;
        let mut b = right.resume(&pilot).socket().await;
        let mut fake = body.clone();
        fake["connectionId"] = "fa1916d4-2114-4640-a915-1bb4fd2c3f8a".into();
        reject(&mut a, "solo", "new-deal", &fake, MISSING).await;
        let (one, two) = tokio::join!(
            idempotent(&mut a, "solo", "new-deal", &body),
            idempotent(&mut b, "solo", "new-deal", &body)
        );
        assert_eq!(one, two);
        let mut changed = body.clone();
        changed["side"] = "runner".into();
        reject(
            &mut b,
            "solo",
            "new-deal",
            &changed,
            "request id already used",
        )
        .await;
        assert_eq!(
            db.execute("DELETE FROM receipts WHERE id='new-deal'", &[])
                .await
                .unwrap(),
            1
        );
        reject(&mut a, "solo", "new-deal", &body, MISSING).await;
        only_game(&db, &one).await;
        changed["side"] = "invalid".into();
        reject(&mut a, "solo", "bad", &changed, "").await;
        only_game(&db, &one).await;
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn puzzle_retry_reuses_one_guest_attempt_but_a_multiplayer_vote_cannot_be_replayed() {
    replicas(async |db, left, right| {
        let (mut left, mut right) = (left, right);
        for node in [&mut left, &mut right] {
            std::sync::Arc::get_mut(&mut node.0).unwrap().public = true;
        }
        let cookie = public_site(&left).account("").await.guest();
        let (mut guest, hello) = public_site(&left)
            .open(&cookie, json!({"token":"a".repeat(64)}))
            .await;
        assert!(hello["connectionId"].is_string());
        let mut retry = public_site(&right).guest(&cookie, 'a').await;
        let request = json!({"connectionId":hello["connectionId"],"puzzle":"third-from-the-top"});
        let puzzle = idempotent(&mut retry, "solo", "puzzle", &request).await;
        assert_eq!(
            idempotent(&mut guest, "solo", "puzzle", &request).await,
            puzzle
        );
        assert_eq!(
            idempotent(&mut retry, "solo", "reopen", &request).await,
            puzzle
        );
        assert_eq!(
            db.query_one(
                "SELECT attempts FROM account_attempts WHERE pool='guest'",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i32>(0),
            1
        );

        let owner = left.member("host").await;
        let (mut host, connection) = owner.connected().await;
        let mut rival = right.member("rival").await.socket().await;
        let (_, game) = host.deal(&mut rival, false).await;
        host.play(&game, "concede").await;
        let mut vote = Socket::stamp(&host.watch(&game).await);
        vote["connectionId"] = connection;
        let mut rejoined = right.resume(&owner).socket().await;
        reject(&mut rejoined, "rematch", "vote", &vote, MISSING).await;
        let votes: Value = db
            .query_one(
                "SELECT coalesce(data->'votes','[]') FROM native_matches WHERE id=$1",
                &[&game.as_str().unwrap()],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(votes, json!([]));
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn accepted_move_survives_disconnect_and_early_retry_advances_the_board_once() {
    clustered(async |mut db, left, right| {
        let pilot = left.member("pilot").await;
        let (mut first, connection) = pilot.connected().await;
        let mut rival = right.member("opponent").await.socket().await;
        let (_, game) = first.deal(&mut rival, false).await;
        let decision = keep(&first.watch(&game).await, &connection);
        let mut retry = right.resume(&pilot).socket().await;
        retry.watch(&game).await;
        let tx = db.transaction().await.unwrap();
        tx.query_one(
            "SELECT 1 FROM native_matches WHERE id=$1 FOR UPDATE",
            &[&game.as_str().unwrap()],
        )
        .await
        .unwrap();
        begin(&first, "move", "keep", decision.clone());
        let writer = blocked(&tx, "transactionid", None).await;
        drop(first);
        begin(&retry, "move", "keep", decision);
        blocked(&tx, "advisory", Some(writer)).await;
        tx.rollback().await.unwrap();
        assert_eq!(retry.next(|v| v["id"] == "keep").await["value"], 1);
        assert_eq!(
            rival.revision(game.as_str().unwrap(), 1).await["brief"]["side"],
            "runner"
        );
        assert_eq!(retry.watch(&game).await["brief"]["revision"], 1);
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn two_reconnects_apply_once_and_pruned_receipts_do_not_repeat_holds() {
    clustered(async |db, left, right| {
        let pilot = left.member("pilot").await;
        let (mut original, connection) = pilot.connected().await;
        let mut rival = right.member("opponent").await.socket().await;
        let (_, game) = original.deal(&mut rival, false).await;
        let opening = original.watch(&game).await;
        let decision = keep(&opening, &connection);
        drop(original);
        let (mut a, hello) = pilot.connected().await;
        let mut b = right.resume(&pilot).socket().await;
        let (one, two) = tokio::join!(
            idempotent(&mut a, "move", "missed", &decision),
            idempotent(&mut b, "move", "missed", &decision)
        );
        assert_eq!((one, two), (json!(1), json!(1)));
        let current = rival.revision(game.as_str().unwrap(), 1).await;
        assert_eq!(current["brief"]["revision"], 1);
        assert_eq!(
            db.execute("DELETE FROM receipts WHERE id='missed'", &[])
                .await
                .unwrap(),
            1
        );
        reject(&mut a, "move", "missed", &decision, "board changed").await;
        let mut toggle = Socket::stamp(&current);
        toggle["connectionId"] = hello;
        toggle["key"] = "hold".into();
        idempotent(&mut a, "move", "setting", &toggle).await;
        let held = a.watch(&game).await["view"]["holding"].clone();
        assert_ne!(held, opening["view"]["holding"]);
        assert_eq!(
            db.execute("DELETE FROM receipts WHERE id='setting'", &[])
                .await
                .unwrap(),
            1
        );
        reject(&mut b, "move", "setting", &toggle, MISSING).await;
        assert_eq!(b.watch(&game).await["view"]["holding"], held);
        assert_eq!(
            db.query("SELECT 1 FROM native_steps WHERE rev>0", &[])
                .await
                .unwrap()
                .len(),
            1
        );
        assert!(
            db.query(
                "SELECT 1 FROM receipts WHERE id IN ('setting','missed')",
                &[]
            )
            .await
            .unwrap()
            .is_empty()
        );
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_expiring_session_rolls_back_a_move_blocked_at_receipt_insertion() {
    replicas(async |mut db, left, right| {
        let pilot = left.member("pilot").await;
        let (mut first, connection) = pilot.connected().await;
        let game = first.send("solo", deal(&connection)).await;
        let opening = first.watch(&game).await;
        let (device, hello) = pilot.connected().await;
        let tx = db.transaction().await.unwrap();
        tx.batch_execute("LOCK TABLE receipts IN SHARE MODE")
            .await
            .unwrap();
        begin(&device, "move", "expiring", keep(&opening, &hello));
        blocked(&tx, "relation", None).await;
        drop(device);
        // Expiration uses the time of the final check rather than the
        // transaction start. Let the blocked writer proceed past expiry.
        tx.execute(
            "UPDATE sessions SET expires=statement_timestamp()-interval '1 second' WHERE owner=$1",
            &[&pilot.identity.owner],
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let mut renewed = login(&db, &right, &pilot).await;
        let current = renewed.watch(&game).await;
        assert_eq!(Socket::stamp(&current), Socket::stamp(&opening));
        assert!(
            db.query("SELECT 1 FROM receipts WHERE id='expiring'", &[])
                .await
                .unwrap()
                .is_empty()
        );
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn failed_private_delivery_preserves_the_receipt_and_only_reconnects_affected_players() {
    replicas(async |db, left, right| {
        let pilot = left.member("pilot").await;
        let (mut first, connection) = pilot.connected().await;
        let mut other = left.member("unrelated").await.socket().await;
        let game = first.send("solo", deal(&connection)).await;
        let decision = keep(&first.watch(&game).await, &connection);
        db.batch_execute(
            "ALTER TABLE sessions RENAME TO saved_sessions;
            CREATE FUNCTION check_delivery() RETURNS boolean LANGUAGE plpgsql AS $$
            BEGIN
                -- The Rust service checks the live session again *inside* the move
                -- transaction. Fail only a fresh delivery after its receipt commits.
                IF EXISTS (SELECT FROM receipts WHERE id='keep' AND
                    xmin::text::bigint IS DISTINCT FROM txid_current_if_assigned()) THEN
                    RAISE EXCEPTION 'delivery unavailable';
                END IF;
                RETURN TRUE;
            END $$;
            CREATE VIEW sessions AS SELECT * FROM saved_sessions WHERE check_delivery()",
        )
        .await
        .unwrap();
        // After commit, a failed recheck must reconnect before unlocking
        // the old board. The same request recovers its receipt on the next node.
        first.clear_pending();
        begin(&first, "move", "keep", decision.clone());
        assert_eq!(first.next(|v| v["close"].is_number()).await["close"], 1012);
        assert!(first.pending().iter().all(|v| v["id"] != "keep"));
        assert!(first.snapshots().next().is_none());
        db.query_one("SELECT 1 FROM receipts WHERE id='keep'", &[])
            .await
            .unwrap();
        db.batch_execute("DROP VIEW sessions; ALTER TABLE saved_sessions RENAME TO sessions")
            .await
            .unwrap();
        let mut restored = right.resume(&pilot).socket().await;
        assert_eq!(
            idempotent(&mut restored, "move", "keep", &decision).await,
            1
        );
        assert_eq!(restored.watch(&game).await["brief"]["revision"], 1);
        other.send("roomDefaults", json!({})).await;
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn credential_changes_revoke_a_blocked_command_even_without_notification() {
    replicas(|mut db, left, right| {
        Box::pin(async move {
            let pilot = left.member("pilot").await;
            let (mut player, connection) = pilot.connected().await;
            let game = player.send("solo", deal(&connection)).await;
            let opening = player.watch(&game).await;
            let owner = &pilot.identity.owner;
            db.query_one(
                "SELECT pg_advisory_lock(hashtextextended(current_schema() || ':receipts:' || $1,0))",
                &[owner],
            )
            .await
            .unwrap();
            let tx = db.transaction().await.unwrap();
            tx.query_one(
                "SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':account:' || $1,0))",
                &[owner],
            )
            .await
            .unwrap();
            tx.execute("DELETE FROM sessions WHERE owner=$1", &[owner])
                .await
                .unwrap();
            begin(&player, "move", "revoked", keep(&opening, &connection));
            blocked(&tx, "advisory", None).await;
            tx.commit().await.unwrap();
            assert_eq!(player.next(|v| v["close"].is_number()).await["close"], 4001);
            db.query_one(
                "SELECT pg_advisory_unlock(hashtextextended(current_schema() || ':receipts:' || $1,0))",
                &[owner],
            )
            .await
            .unwrap();
            let mut renewed = login(&db, &right, &pilot).await;
            assert_eq!(
                Socket::stamp(&renewed.watch(&game).await),
                Socket::stamp(&opening)
            );
            assert!(
                db.query("SELECT 1 FROM receipts WHERE id='revoked'", &[])
                    .await
                    .unwrap()
                    .is_empty()
            );
        })
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn private_seats_cross_replicas_without_sharing_lists_orders_or_private_cards() {
    kdf::clustered(|db, left, right| {
        Box::pin(async move {
            let (a, b) = (public_site(&left), public_site(&right));
            let corp_cookie = a
                .call("register", signup(&db, "corp_player").await, "")
                .await
                .login();
            let runner_cookie = b
                .call("register", signup(&db, "run_player").await, "")
                .await
                .login();
            let (mut corp, hello) = a.open(&corp_cookie, json!({"user":"corp_player"})).await;
            assert!(hello["connectionId"].is_string());
            let mut runner = b.socket("run_player", &runner_cookie).await;
            let (room, game) = corp.deal(&mut runner, false).await;
            let info = corp.send("inspect", json!({"room":room})).await;
            assert_eq!(info["seats"]["corp"]["online"], true);
            assert_eq!(info["seats"]["runner"]["online"], true);
            let id = game.as_str().unwrap();
            let opening = corp.watch(&game).await;
            let mut move_request = keep(&opening, &hello["connectionId"]);
            let receipt = idempotent(&mut corp, "move", "keep", &move_request).await;
            let delivered = runner.revision(id, 1).await;
            assert_eq!(receipt, delivered["brief"]["revision"]);
            assert_eq!(delivered["brief"]["side"], "runner");
            for (board, deck, side) in [
                (&opening, "starter-corp", Side::Corp),
                (&delivered, "starter-runner", Side::Runner),
            ] {
                assert_eq!(
                    board["decklist"],
                    opponent(&json!(deck), side).unwrap()["cards"]
                );
                for seat in ["corp", "runner"] {
                    assert!(board["view"][seat].get("deckOrder").is_none());
                }
            }
            runner.answer(&delivered, "keep").await;
            let confirmed = corp.revision(id, 2).await;
            for (board, side) in [(&delivered, "corp"), (&confirmed, "runner")] {
                let hand = board["view"][side]["hand"].as_array().unwrap();
                assert!(!hand.is_empty() && hand.iter().all(|p| p["id"].is_null()));
            }
            drop(corp);
            let mut restored = b.socket("corp_player", &corp_cookie).await;
            assert_eq!(restored.watch(&game).await, confirmed);
            assert_eq!(
                idempotent(&mut restored, "move", "keep", &move_request).await,
                receipt
            );
            assert_eq!(restored.watch(&game).await["brief"]["revision"], 2);
            move_request["key"] = "concede".into();
            reject(
                &mut restored,
                "move",
                "keep",
                &move_request,
                "request id already used",
            )
            .await;
            let mut second = a.socket("corp_player", &corp_cookie).await;
            let message = json!({"match":game,"text":"Both devices retried the same chat."});
            let (one, two) = tokio::join!(
                idempotent(&mut restored, "chat", "post", &message),
                idempotent(&mut second, "chat", "post", &message)
            );
            assert_eq!((one, two), (json!(1), json!(1)));
            let chat = runner.watch(&game).await["chat"].clone();
            assert!(chat[0]["at"].is_number());
            assert_eq!(
                chat,
                json!([{"side":"corp","n":1,"name":"corp_player","text":message["text"],"at":chat[0]["at"]}])
            );
            assert_eq!(second.watch(&game).await["chat"][0]["mine"], true);
            let (mut impostor, notice) = a.open(&runner_cookie, json!({"user":"corp_player"})).await;
            assert_eq!(notice["auth"], "changed");
            assert_eq!(
                impostor.next(|v| v["close"].is_number()).await["close"],
                4001
            );
            assert_eq!(
                a.call("logout", json!({"user":"run_player"}), &runner_cookie)
                    .await
                    .status,
                200
            );
            assert_eq!(runner.next(|v| v["close"].is_number()).await["close"], 4001);
            assert!(b.account(&runner_cookie).await.body["user"].is_null());
            assert_eq!(restored.watch(&game).await["brief"]["side"], "corp");
        })
    })
    .await
}
