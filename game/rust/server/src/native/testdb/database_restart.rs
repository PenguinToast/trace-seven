use super::{Socket, replicas};
use crate::native::rooms::deck::opponent;
use serde_json::json;
use trace7_command::Side;

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn interrupted_move_retries_original_bytes_and_commits_exactly_once() {
    replicas(async |db, left, right| {
        let seat = left.peer("pilot").await;
        let (mut player, connection) = seat.connected().await;
        let start = json!({"side":"corp","level":1,
            "deck":opponent(&json!("starter-corp"),Side::Corp).unwrap(),
            "enemy":"starter-runner","connectionId":connection});
        let game = player.request_id("solo", start.clone(), "deal").await["value"].clone();
        assert!(game.is_string());
        let opening = player.watch(&game).await;
        let mut decision = Socket::stamp(&opening);
        decision["key"] = opening["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["kind"] == "keep")
            .unwrap()["key"]
            .clone();
        decision["connectionId"] = connection.clone();

        // Inject PostgreSQL's admin-shutdown state at the receipt insert,
        // after the move has written its step. Only this disposable schema
        // is affected. No PostgreSQL process or shared service is stopped.
        db.batch_execute(
            "CREATE FUNCTION fail_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
            BEGIN
                IF NOT EXISTS (SELECT FROM native_steps WHERE rev > 0) THEN
                    RAISE EXCEPTION 'No step to roll back';
                END IF;
                RAISE EXCEPTION USING ERRCODE='57P01';
            END $$;
            CREATE TRIGGER interrupt BEFORE INSERT ON receipts FOR EACH ROW
            WHEN (NEW.id = 'keep') EXECUTE FUNCTION fail_receipt()",
        )
        .await
        .unwrap();
        let mut message = decision.clone();
        message["op"] = "move".into();
        message["id"] = "keep".into();
        player.write(message);
        let reply = player
            .next(|v| v["id"] == "keep" || !v["close"].is_null())
            .await;
        assert_eq!(reply["close"], 1012, "{reply}");
        assert!(reply["id"].is_null());
        drop(player);
        db.batch_execute("DROP TRIGGER interrupt ON receipts")
            .await
            .unwrap();
        let (mut restored, next) = right.resume(&seat).connected().await;
        assert_ne!(next, connection);
        assert_eq!(
            restored.request_id("solo", start, "deal").await["value"],
            game
        );
        assert_eq!(
            Socket::stamp(&restored.watch(&game).await),
            Socket::stamp(&opening)
        );
        assert_eq!(
            db.query("SELECT 1 FROM native_matches", &[])
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            db.query_one("SELECT id FROM receipts", &[])
                .await
                .unwrap()
                .get::<_, String>(0),
            "deal"
        );
        assert!(
            db.query("SELECT 1 FROM native_steps WHERE rev>0", &[])
                .await
                .unwrap()
                .is_empty()
        );
        let next_rev = opening["brief"]["revision"].as_i64().unwrap() + 1;
        for _ in 0..2 {
            let reply = restored.request_id("move", decision.clone(), "keep").await;
            assert_eq!(reply["value"], next_rev, "{reply}");
        }
        decision["key"] = "concede".into();
        assert_eq!(
            restored.request_id("move", decision, "keep").await["error"],
            "Request ID already used"
        );
        assert_eq!(restored.watch(&game).await["brief"]["revision"], next_rev);
        assert_eq!(
            db.query("SELECT 1 FROM receipts WHERE id='keep'", &[])
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            db.query("SELECT 1 FROM native_steps WHERE rev>0", &[])
                .await
                .unwrap()
                .len(),
            1
        );
    })
    .await
}
