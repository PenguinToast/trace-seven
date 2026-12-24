//! A real room command, paused in PostgreSQL while the first command
//! channel retires. No process-wide signal or live game service is involved.
use super::*;
use crate::native::testdb::{connect, schema};
use sha2::{Digest, Sha256};
use tokio::time::{sleep, timeout};
use tokio_postgres::Client;

async fn until_blocked(db: &Client, query: &str) {
    timeout(Duration::from_secs(7), async {
        while db.query(query, &[]).await.unwrap().is_empty() {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("writer did not reach the intended lock");
}

async fn pilot(api: &Local, headers: &str) -> (Wire, Value) {
    let mut ws = api.ws(headers).await;
    send(
        &mut ws,
        json!({"op":"hello","protocol":1,"user":"pilot","handoff":true}),
    )
    .await;
    let hello = recv(&mut ws).await;
    assert!(hello["connectionId"].is_string(), "{hello}");
    let defaults = request(&mut ws, "roomDefaults", "wait", json!({})).await;
    assert!(defaults["error"].is_null(), "{defaults}");
    (ws, hello["connectionId"].clone())
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn shutdown_drains_a_locked_creation_before_restart_and_exact_retry_on_a_second_replica() {
    schema(|db,config|Box::pin(async move {
        crate::native::KEY.get_or_init(||[47;32]);
        // Replace the isolated schema installer's exclusive advisory lock with
        // both replica leases. Keep them alive for the full request lifetime.
        db.batch_execute("SELECT pg_advisory_unlock_all()").await.unwrap();
        let leases=[connect(&config).await,connect(&config).await];
        for lease in &leases{
            lease.batch_execute("SELECT pg_advisory_lock_shared(hashtext('netrunner'),hashtext(current_schema()))").await.unwrap();
        }
        let (left,worker)=Local::start(Node::new(&config),true);
        let right=Local::new(Node::new(&config),true);
        let cookie="t".repeat(43);
        let token=format!("{:x}",Sha256::digest(format!("https://{HOST}\0{cookie}")));
        let owner="a".repeat(64);
        db.execute("INSERT INTO accounts(owner,username,recovery,profile) VALUES($1,'pilot','stub','{}')",&[&owner]).await.unwrap();
        db.execute("INSERT INTO sessions(token,owner,expires) VALUES($1,$2,now()+interval '1 hour')",&[&token,&owner]).await.unwrap();
        let headers=format!("{}cookie: __Host-netrunner={cookie}\r\n",site(HOST));
        let ((mut player,connection),(mut idle,_),(mut returning,_))=tokio::join!(
            pilot(&left,&headers),pilot(&left,&headers),pilot(&right,&headers)
        );
        db.batch_execute("BEGIN; LOCK TABLE receipts IN ACCESS EXCLUSIVE MODE").await.unwrap();
        let frame=json!({"op":"room","id":"shutdown-room","side":"runner","format":"starter","connectionId":connection});
        send(&mut player,frame.clone()).await;
        until_blocked(&db,"SELECT 1 FROM pg_locks WHERE relation='receipts'::regclass AND NOT granted").await;
        let sockets=worker.sockets.clone();
        let drain=tokio::spawn(async move { sockets.drain().await });
        assert_eq!(recv(&mut player).await,json!({"restart":true}));
        assert_eq!(recv(&mut idle).await,json!({"restart":true}));
        // This edit crosses the restart notice on the wire. It cannot be
        // recovered on another socket if the retiring server ignores it.
        let privacy=json!({"audience":"private","multi":false,"solo":false,"created":false,
            "skirmish":false,"identities":false,"recent":false,"totals":false});
        let edit=json!({"op":"setPlayerPrivacy","id":"during","connectionId":connection,
            "privacy":privacy,"revision":0});
        send(&mut player,edit.clone()).await;
        send(&mut player,json!({"restartAck":true})).await;
        send(&mut player,json!({"op":"setPlayerPrivacy","id":"after","connectionId":connection,
            "privacy":privacy,"revision":1})).await;
        send(&mut idle,json!({"restartAck":true})).await;
        // An idle tab can reconnect even while another tab is locked in SQL.
        let closed=timeout(Duration::from_secs(3),idle.next()).await.unwrap().unwrap().unwrap();
        assert!(matches!(closed,Message::Close(Some(c)) if u16::from(c.code)==1001));
        idle.flush().await.unwrap();
        drain.await.unwrap();
        worker.app.stop().await;
        tokio::task::yield_now().await;
        // The listener is closing. Its account dispatcher must stop admitting
        // new work while its replacement serves the user's account.
        left.exchange("/api/account?passive",&headers,429).await;
        let (mut stream,_)=right.exchange("/api/account?passive",&headers,200).await;
        let mut body=Vec::new();
        timeout(Duration::from_secs(3),async{
            while !body.windows(7).any(|s|s==b"\"pilot\""){assert_ne!(stream.read_buf(&mut body).await.unwrap(),0);}
        }).await.unwrap();
        assert_eq!(db.query("SELECT pid FROM pg_locks
           WHERE locktype='advisory' AND mode='ShareLock' AND granted AND objsubid=2
           AND database=(SELECT oid FROM pg_database WHERE datname=current_database())
           AND classid=hashtext('netrunner')::oid AND objid=hashtext(current_schema())::oid",&[]).await.unwrap().len(),2);
        send(&mut returning,frame).await;
        until_blocked(&db,"SELECT 1 FROM pg_locks WHERE locktype='advisory' AND NOT granted
            AND objsubid=1 AND ((classid::bigint<<32)|objid::bigint)=
            (SELECT hashtextextended(current_schema()||':receipts:'||owner,0) FROM accounts WHERE username='pilot')").await;
        assert!(!worker.task.is_finished());
        db.batch_execute("ROLLBACK").await.unwrap();
        let retire=tokio::spawn(async move {
            worker.task.await.unwrap();
            worker.sockets.shutdown().await;
        });
        let mut room=None;
        let mut saved=false;
        timeout(Duration::from_secs(10),async{
            while let Some(frame)=player.next().await{
                match frame.unwrap(){
                    Message::Text(text)=>{
                        let ack:Value=serde_json::from_str(text.as_str()).unwrap();
                        if ack["id"]=="shutdown-room"{
                            assert!(room.is_none()&&ack["value"].is_string(),"{ack}");
                            room=Some(ack["value"].clone());
                        }
                        if ack["id"]=="during"{
                            assert!(room.is_some()&&!saved&&ack["value"]==1,"{ack}");
                            saved=true;
                        }
                        assert_ne!(ack["id"],"after");
                    },
                    Message::Close(Some(frame))=>{
                        assert!(room.is_some(),"lost creation reply during shutdown");
                        assert!(saved,"lost edit while pausing the socket");
                        assert_eq!(u16::from(frame.code),1001);
                        player.flush().await.unwrap();
                        return;
                    },
                    _=>{}
                }
            }
            panic!("missing restart frame");
        }).await.unwrap();
        drop(player);
        let retry=loop{
            let ack=recv(&mut returning).await;
            if ack["id"]=="shutdown-room"{break ack}
        };
        timeout(Duration::from_secs(10),retire).await.unwrap().unwrap();
        assert_eq!(retry["value"],room.unwrap());
        send(&mut returning,edit).await;
        loop {
            let ack=recv(&mut returning).await;
            if ack["id"]=="during"{
                assert_eq!(ack["value"],1,"{ack}");
                break;
            }
        }
        assert_eq!(db.query("SELECT id FROM native_rooms",&[]).await.unwrap().len(),1);
        assert_eq!(db.query("SELECT id FROM receipts WHERE id='shutdown-room'",&[]).await.unwrap().len(),1);
        assert_eq!(db.query("SELECT revision FROM player_cards WHERE revision=1",&[]).await.unwrap().len(),1);
        assert!(db.query("SELECT id FROM receipts WHERE id='after'",&[]).await.unwrap().is_empty());
        drop(leases);
    })).await;
}
