use super::super::*;
use crate::native::testdb::{Socket, replicas};

fn feed(peer: &Socket) -> Vec<Value> {
    peer.pending()
        .iter()
        .filter_map(|v| v.get("pointer").cloned())
        .collect()
}
async fn flush(peers: &mut [&mut Socket]) {
    for p in peers {
        p.send("roomDefaults", json!({})).await;
    }
}
fn send(p: &Socket, game: &Value, revision: i64, target: Value) {
    p.pointer(
        json!({"pointer":{"side":"runner","match":game,"revision":revision,"target":target}}),
    );
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn both_seats_must_consent_and_only_authorized_current_targets_reach_granted_viewers() {
    replicas(|db,node,_| Box::pin(async move {
        let mut corp=node.member("North").await.socket().await;
        let mut runner=node.member("South").await.socket().await;
        let mut viewer=node.member("Viewer").await.socket().await;
        let mut stranger=node.member("Other").await.socket().await;
        let room=corp.send("room",json!({"side":"corp","format":"starter","spectators":true,"fullInfo":true,"livePointers":true})).await;
        let inspect=json!({"room":room});
        runner.send("join",json!({"room":room,"side":"runner"})).await;
        assert_eq!(runner.send("inspect",inspect.clone()).await["livePointers"],true);
        let mut ready=json!({"room":room,"ready":true,"spectators":true,"fullInfo":true});
        corp.reject("ready",ready.clone(),"agree to live pointers").await;
        db.execute("UPDATE native_rooms SET data=jsonb_set(data,'{seats,corp}',data#>'{seats,corp}' || '{\"ready\":true,\"viewingConsent\":\"full\"}'::jsonb) WHERE id=$1",&[&room.as_str().unwrap()]).await.unwrap();
        ready["livePointers"]=true.into();
        runner.reject("ready",ready.clone(),"opponent must review").await;
        for p in [&mut corp,&mut runner] {p.send("ready",ready.clone()).await;}
        let id=corp.send("inspect",inspect.clone()).await["match"].clone();
        let board=corp.watch(&id).await;
        let revision=board["brief"]["revision"].as_i64().unwrap();
        assert_eq!(board["livePointers"],true);
        for p in [&corp,&runner,&viewer,&stranger] {p.pointer(json!({"pointerWatch":id}));}
        let public=viewer.send("spectate",json!({"match":id,"watchKey":board["watchKey"]})).await;
        assert_eq!(public["livePointers"],true);
        flush(&mut [&mut corp,&mut runner,&mut viewer,&mut stranger]).await;
        let target=json!({"kind":"server","id":"hq","x":25,"y":75});
        for p in [&viewer,&stranger] {send(p,&id,revision,target.clone());}
        send(&corp,&id,revision,json!({"kind":"card","id":board["view"]["corp"]["hand"][0]["uid"],"x":25,"y":75}));
        send(&corp,&id,revision,json!({"kind":"server","id":"hq","x":101,"y":75}));
        send(&corp,&id,revision+1,target.clone());
        send(&corp,&id,revision,json!({"kind":"server","id":"hq","x":25,"y":75,"secret":"discard me"}));
        send(&corp,&id,revision,Value::Null);
        flush(&mut [&mut corp,&mut runner,&mut viewer,&mut stranger]).await;
        let expected=[target.clone(),Value::Null].map(|where_|json!({"side":"corp","match":id,"revision":revision,"target":where_}));
        assert!(feed(&corp).is_empty());
        assert!(feed(&stranger).is_empty());
        assert_eq!(feed(&runner),expected);
        assert_eq!(feed(&viewer),expected);
        assert_eq!(corp.watch(&id).await["brief"]["revision"],revision);
        viewer.send("spectate",json!({"match":id,"fullKey":board["fullKey"],"perspective":"omni"})).await;
        corp.send("closeViewing",json!({"match":id,"scope":"full"})).await;
        send(&runner,&id,revision,target.clone());
        flush(&mut [&mut corp,&mut runner,&mut viewer,&mut stranger]).await;
        assert_eq!(feed(&corp),[json!({"side":"runner","match":id,"revision":revision,"target":target})]);
        assert_eq!(feed(&viewer),expected);
        corp.play(&id,"keep").await;
        send(&corp,&id,revision,target.clone());
        runner.play(&id,"concede").await;
        let ended=corp.watch(&id).await;
        send(&corp,&id,ended["brief"]["revision"].as_i64().unwrap(),target);
        flush(&mut [&mut corp,&mut runner,&mut viewer,&mut stranger]).await;
        assert_eq!(feed(&runner),expected);
        for p in [&mut corp,&mut runner] {
            let stamp=Socket::stamp(&p.watch(&id).await);
            p.send("rematch",stamp).await;
        }
        assert_eq!(runner.send("inspect",inspect).await["livePointers"],true);
        ready["livePointers"]=false.into();
        runner.reject("ready",ready,"agree to live pointers").await;
    })).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn spectator_policy_alone_does_not_enable_or_prohibit_seat_pointers() {
    replicas(|_,node,_| Box::pin(async move {
        let mut corp=node.member("North").await.socket().await;
        let mut runner=node.member("South").await.socket().await;
        for enabled in [None,Some(false),Some(true)]{
            let mut setup=json!({"side":"corp","format":"starter"});
            if let Some(value)=enabled {setup["livePointers"]=value.into();}
            let room=corp.send("room",setup).await;
            runner.send("join",json!({"room":room,"side":"runner"})).await;
            for p in [&mut corp,&mut runner]{p.send("ready",json!({"room":room,"ready":true,"livePointers":true})).await;}
            let game=corp.send("inspect",json!({"room":room})).await["match"].clone();
            let board=corp.watch(&game).await;
            let live=enabled.unwrap_or(false);
            assert_eq!(board["livePointers"]==true,live);
            assert!(board.get("viewing").is_none());
            runner.clear_pending();
            runner.pointer(json!({"pointerWatch":game}));
            runner.watch(&game).await;
            corp.pointer(json!({"pointerWatch":game}));
            let pointer=json!({"match":game,"revision":board["brief"]["revision"],"target":{"kind":"server","id":"rd","x":30,"y":60}});
            corp.pointer(json!({"pointer":pointer}));
            corp.watch(&game).await;
            runner.watch(&game).await;
            let mut expected=pointer;
            expected["side"]="corp".into();
            assert_eq!(feed(&runner),if live {vec![expected]} else {vec![]});
        }
    })).await;
}
