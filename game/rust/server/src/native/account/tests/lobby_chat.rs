use super::browser::*;
use crate::native::{
    receipts,
    testdb::{Socket, clustered},
};
use serde_json::{Value, json};
use tokio_postgres::Client;

fn chat(socket: &Socket) -> &Value {
    socket
        .pending()
        .iter()
        .rev()
        .find_map(|v| v.get("lobbyChat"))
        .expect("missing lobby transcript")
}

async fn follow(socket: &mut Socket, watch: bool) {
    socket.send("followLobby", json!({"watch":watch})).await;
}

async fn count(db: &Client) -> i64 {
    db.query_one("SELECT count(*) FROM lobby_messages", &[])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn signed_directory_chat_follows_subscriptions_deduplicates_and_enforces_limits_across_replicas()
 {
    clustered(|mut db, left, right| Box::pin(async move {
        let api = public_site(&left);
        let mut guest = api.guest(&api.account("").await.guest(), 'a').await;
        let host = left.member("pilot").await;
        let mut sender = host.socket().await;
        let mut listener = right.member("navigator").await.socket().await;
        for op in ["followLobby", "lobbyChat", "roomChat"] {
            guest
                .reject(op, json!({"watch":true,"text":"hi"}), "sign in")
                .await;
        }
        sender
            .reject("lobbyChat", json!({"text":"hi"}), "open multiplayer")
            .await;
        for p in [&mut sender, &mut listener] {
            follow(p, true).await;
            assert_eq!(chat(p), &json!([]));
        }
        for text in ["  ".into(), "a".repeat(501), "trick\u{202e}text".into()] {
            sender
                .reject("lobbyChat", json!({"text":text}), "enter a message")
                .await;
        }
        let body = json!({"name":"impostor","text":" Hello! ","at":1,"mine":false});
        let first = sender.request_id("lobbyChat", body.clone(), "once").await;
        let n = first["value"].as_i64().expect("message number");
        let visible = listener
            .next(|v| v["lobbyChat"][0]["text"] == "Hello!")
            .await["lobbyChat"]
            .clone();
        let line = chat(&sender)[0].clone();
        assert!(line["at"].as_i64().unwrap() > 1);
        assert_eq!(
            line,
            json!({"n":n,"name":"pilot","mine":true,"text":"Hello!","at":line["at"]})
        );
        assert_eq!(
            visible,
            json!([{"n":n,"name":"pilot","text":"Hello!","at":line["at"]}])
        );
        let mut other = right.resume(&host).socket().await;
        follow(&mut other, true).await;
        assert_eq!(chat(&other), &json!([line]));
        assert_eq!(
            other.request_id("lobbyChat", body, "once").await["value"],
            n
        );
        follow(&mut listener, false).await;
        listener.clear_pending();
        for i in 0..5 {
            sender
                .send("lobbyChat", json!({"text":format!("Message {i}")}))
                .await;
        }
        other
            .reject("lobbyChat", json!({"text":"One too many"}), "few seconds")
            .await;
        listener.send("roomDefaults", json!({})).await;
        assert!(
            listener
                .pending()
                .iter()
                .all(|v| v.get("lobbyChat").is_none())
        );
        assert!(
            guest
                .pending()
                .iter()
                .all(|v| v.get("lobbyChat").is_none() && v["lobby"].get("chat").is_none())
        );
        db.execute("INSERT INTO lobby_messages(owner,text,created_at)
                SELECT owner,'Older',now()-interval '10 minutes' FROM lobby_messages CROSS JOIN generate_series(1,6)",&[]).await.unwrap();
        follow(&mut listener, true).await;
        assert_eq!(chat(&listener).as_array().unwrap().len(), 32);
        listener.send("lobbyChat", json!({"text":"Latest"})).await;
        let lines = chat(&listener).as_array().unwrap();
        assert_eq!(lines.len(), 32);
        assert_eq!(lines.last().unwrap()["text"], "Latest");
        assert_eq!(count(&db).await, 32);
        db.execute(
            "UPDATE lobby_messages SET created_at=now()-interval '25 hours'",
            &[],
        )
        .await
        .unwrap();
        follow(&mut listener, true).await;
        assert_eq!(chat(&listener), &json!([]));
        receipts::sweep_transient(&mut db).await.unwrap();
        assert_eq!(count(&db).await, 0);
    })).await
}
