use crate::native::testdb::{Socket, clustered};
use serde_json::{Value, json};

fn listed<'a>(v: &'a Value, room: &Value) -> Option<&'a Value> {
    v["rooms"].as_array()?.iter().find(|r| r["id"] == *room)
}

async fn status(host: &mut Socket, id: &Value, online: bool) {
    host.next(|v| listed(v, id).is_some_and(|r| r["seats"]["runner"]["online"] == online))
        .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_the_last_tab_offline_and_first_return_change_an_opponents_room_presence() {
    clustered(|_, left, right| {
        Box::pin(async move {
            let mut host = left.member("host").await.socket().await;
            let peer = right.member("runner").await;
            let mut runner = peer.socket().await;
            let id = host
                .send(
                    "room",
                    json!({"format":"starter","side":"corp","private":true}),
                )
                .await;
            runner
                .send("join", json!({"room":id,"side":"runner"}))
                .await;
            status(&mut host, &id, true).await;
            host.clear_pending();
            let mut bystander = left.member("bystander").await.socket().await;
            bystander.send("followLobby", json!({"watch":true})).await;
            let mut second = left.resume(&peer).socket().await;
            second.send("inspect", json!({"room":id})).await;
            let lobby = bystander.next(|v| v["lobby"].is_object()).await;
            assert_eq!(lobby["lobby"]["rooms"][0]["seats"], json!({}));
            drop(second);
            drop(runner);
            status(&mut host, &id, false).await;
            let _rejoined = peer.socket().await;
            status(&mut host, &id, true).await;
            host.send("roomDefaults", json!({})).await;
            assert!(
                host.pending().iter().all(|v| listed(v, &id).is_none()),
                "{:?}",
                host.pending()
            );
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn changing_seats_rotates_chat_before_join_match_and_rematch() {
    clustered(|_,left,right|Box::pin(async move {
        let mut corp=left.member("corp").await.socket().await;
        let mut runner=right.member("runner").await.socket().await;
        let mut viewer=right.member("viewer").await.socket().await;
        let id=corp.send("room",json!({"private":false,"spectators":true,"fullInfo":true,"side":"corp","format":"starter"})).await;
        let inspect=json!({"room":id});
        let initial=corp.send("inspect",inspect.clone()).await["chatId"].clone();
        assert!(initial.is_string());
        let join=json!({"room":id,"side":"runner"});
        runner.send("join",join.clone()).await;
        let chat=corp.send("inspect",inspect.clone()).await["chatId"].clone();
        assert_eq!(chat,initial);
        let note=json!({"room":id,"chatId":chat,"text":"Remember to ready up","side":"runner"});
        viewer.reject("roomChat",note.clone(),"").await;
        corp.send("roomChat",note.clone()).await;
        let notice=runner.next(|v|listed(v,&id).is_some_and(|r|r["chat"].as_array().is_some_and(|a|a.len()==1))).await;
        let lines=&listed(&notice,&id).unwrap()["chat"];
        assert_eq!(*lines,json!([{"side":"corp","text":note["text"],"n":1,"name":"corp","at":lines[0]["at"]}]));
        let public=viewer.send("inspect",inspect.clone()).await;
        let update=viewer.next(|v|listed(v,&id).is_some()).await;
        for info in [&public,listed(&update,&id).unwrap()]{
            assert!(info.get("chatId").is_none() && info.get("chat").is_none(),"{info}");
        }
        runner.send("leave",inspect.clone()).await;
        let waiting=corp.send("inspect",inspect.clone()).await;
        assert_eq!(waiting["chat"],json!([]));
        assert_ne!(waiting["chatId"],initial);
        viewer.send("join",join).await;
        let replacement=viewer.send("inspect",inspect.clone()).await;
        assert_eq!(replacement["chat"],json!([]));
        assert_ne!(replacement["chatId"],chat);
        corp.reject("roomChat",note,"seats changed").await;
        let greeting=json!({"room":id,"chatId":replacement["chatId"],"text":"Good luck!"});
        viewer.send("roomChat",greeting.clone()).await;
        for p in [&mut corp,&mut viewer]{
            p.send("ready",json!({"room":id,"ready":true,"private":false,"spectators":true,"fullInfo":true})).await;
        }
        let active=corp.send("inspect",inspect.clone()).await;
        let game=&active["match"];
        assert!(game.is_string()&&active.get("chat").is_none(),"{active}");
        assert_eq!(active["chatId"],replacement["chatId"]);
        assert_eq!(viewer.send("inspect",inspect.clone()).await["chatId"],replacement["chatId"]);
        assert!(runner.send("inspect",inspect.clone()).await.get("chatId").is_none());
        let start=corp.watch(game).await["chat"].clone();
        assert_eq!(start,json!([{"n":1,"side":"runner","text":"Good luck!","name":"viewer","at":start[0]["at"]}]));
        assert_eq!(corp.send("chat",json!({"match":game,"text":"Thanks!"})).await,2);
        let key=viewer.watch(game).await["fullKey"].clone();
        let spectator=runner.send("spectate",json!({"match":game,"perspective":"omni","fullKey":key})).await;
        assert_eq!(spectator["chat"].as_array().unwrap().iter().map(|line|line["text"].as_str().unwrap()).collect::<Vec<_>>(),["Good luck!","Thanks!"]);
        corp.play(game,"concede").await;
        for p in [&mut corp,&mut viewer]{
            let board=p.watch(game).await;
            p.send("rematch",Socket::stamp(&board)).await;
        }
        let fresh=corp.send("inspect",inspect).await;
        assert_ne!(fresh["chatId"],replacement["chatId"]);
        assert_eq!(fresh["chat"],json!([]));
        viewer.reject("roomChat",greeting,"seats changed").await;
    })).await;
}
