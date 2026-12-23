use super::*;
use tokio_postgres::Client;

async fn directory(db: &Client, owner: &str) -> Value {
    let who = crate::native::Identity {
        owner: owner.to_owned(),
        user: Some(owner.to_owned()),
        session: None,
    };
    crate::native::rooms::lobby(db, &who, &[], None)
        .await
        .unwrap()
        .0
}

async fn listing(db: &Client, owner: &str) -> Value {
    let directory = directory(db, owner).await;
    let rows = directory["rooms"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    rows[0].clone()
}

fn no_secrets(value: &Value, secrets: &[&str]) {
    let text = value.to_string();
    for secret in secrets {
        assert!(!text.contains(secret), "secret in public data: {secret}");
    }
}

fn check_view(board: &Value, scope: &str) {
    assert_eq!(board["perspective"], scope);
    readonly(board);
    for seat in ["corp", "runner"] {
        hand(board, seat, seat == scope || scope == "omni");
        assert_eq!(board["view"][seat]["deckOrder"].is_array(), scope == "omni");
    }
}

async fn old_consent(db: &Client, room: &str, kind: &str) {
    assert_eq!(
        db.execute(
            "UPDATE native_rooms SET data=jsonb_set(jsonb_set(data,'{seats,corp,ready}','true'),
        '{seats,corp,viewingConsent}',to_jsonb($2::text)) WHERE id=$1",
            &[&room, &kind]
        )
        .await
        .unwrap(),
        1
    );
}

async fn close(p: &Peer, s: &Session, scope: &str) {
    p.socket()
        .await
        .send("closeViewing", json!({"match":s.0,"scope":scope}))
        .await;
}

async fn end(c: &Peer, r: &Peer, s: &Session) {
    s.act(c, "concede").await;
    rematch(s, c, r, "rematch").await;
}

// spectating:270
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_public_board_with_invite_only_seats_requires_consent_again_on_renewal() {
    testdb::replicas(|db,node,_|async move{
        let c=node.peer("invitecorp").await;
        let r=node.peer("inviterunner").await;
        let viewer=node.peer("inviteviewer").await;
        let mut v=viewer.socket().await;
        let policy=json!({"private":true,"spectators":true,"publicSpectators":true,"fullInfo":true});
        let setup=patch(policy.clone(),json!({"format":"starter","side":"corp","title":"Invitational"}));
        for invalid in [json!({"spectators":false}),json!({"private":false})]{c.reject("room",patch(setup.clone(),invalid),"").await;}
        let room=c.send("room",setup).await.as_str().unwrap().to_owned();
        v.send("followLobby",json!({"watch":true})).await;
        let first=listing(&db,"inviteviewer").await;
        let entry=json!({"id":first["id"],"title":"Invitational","format":"starter","private":true,"seats":{},"identities":identities(),
            "viewing":"off","fullInfo":false,"publicFullInfo":false,"allowSpectatorChat":false});
        let live=patch(entry.clone(),json!({"viewing":"public","spectators":true,"publicSpectators":true,"allowSpectatorChat":true,"fullInfo":true}));
        let opened=inspect(&c,&room).await;
        assert_eq!(first,patch(live.clone(),json!({"lastActiveAt":opened["lastActiveAt"],"status":"open","identities":{"corp":identities()["corp"]}})));
        viewer.reject("join",json!({"room":first["id"],"side":"runner"}),"").await;
        assert_eq!(inspect(&r,&room).await["publicSpectators"],true);
        r.send("join",json!({"room":room,"side":"runner"})).await;
        let request=json!({"room":room,"ready":true,"spectators":true,"fullInfo":true});
        c.reject("ready",request.clone(),"public spectators").await;
        r.reject("ready",patch(request.clone(),json!({"publicSpectators":true,"fullInfo":false})),"full-information").await;
        old_consent(&db,&room,"full").await;
        r.reject("ready",patch(request.clone(),json!({"publicSpectators":true})),"opponent must review").await;
        let s=ready(&c,&r,&room,&policy).await;
        let seat=s.watch(&c).await;
        assert_eq!(seat["viewing"],"public");
        assert_eq!(seat["canCloseViewing"],true);
        assert!(seat.get("watchKey").is_none());
        let full_key=seat["fullKey"].as_str().unwrap();
        c.send("chat",json!({"match":s.0,"text":"Welcome to the table"})).await;
        viewer.reject("inspect",json!({"room":entry["id"]}),"").await;
        assert_eq!(listing(&db,"inviteviewer").await,patch(live.clone(),json!({"status":"playing","match":s.0,"lastActiveAt":inspect(&c,&room).await["lastActiveAt"]})));
        let watch=json!({"match":s.0});
        let board=v.send("spectate",watch.clone()).await;
        check_view(&board,"public");
        assert_eq!(board["chat"][0]["text"],"Welcome to the table");
        no_secrets(&board,&[&room,full_key]);
        reject(&mut v,"spectate",json!({"match":s.0,"perspective":"omni"}),"").await;
        let full=json!({"match":s.0,"perspective":"omni","fullKey":full_key});
        assert_eq!(v.send("spectate",full.clone()).await["perspective"],"omni");
        close(&r,&s,"full").await;
        closed(&mut v,&s).await;
        reject(&mut v,"spectate",full,"").await;
        assert_eq!(v.send("spectate",watch).await["perspective"],"public");
        end(&c,&r,&s).await;
        c.reject("ready",request,"public spectators").await;
        let renewed=inspect(&c,&room).await;
        assert!(renewed["lastActiveAt"].as_i64().unwrap()>=opened["lastActiveAt"].as_i64().unwrap());
        assert_eq!(listing(&db,"inviteviewer").await,patch(live,json!({"lastActiveAt":renewed["lastActiveAt"],"status":"preparing","fullInfo":false})));
        let next=ready(&c,&r,&room,&patch(policy,json!({"fullInfo":false}))).await;
        assert!(next.watch(&r).await.get("fullKey").is_none());
        v.send("spectate",json!({"match":next.0})).await;
        close(&c,&next,"all").await;
        closed(&mut v,&next).await;
        for n in 0..2 {
            let id=if n==0{next.0.clone()}else{
                end(&c,&r,&next).await;
                ready(&c,&r,&room,&json!({"private":true})).await.0
            };
            reject(&mut v,"spectate",json!({"match":id}),"").await;
            assert_eq!(listing(&db,"inviteviewer").await,patch(entry.clone(),json!({"status":"playing","lastActiveAt":inspect(&c,&room).await["lastActiveAt"]})));
        }
    }).await;
}

// spectating:348
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn public_full_info_is_separate_from_redacted_access_on_the_observer_replica() {
    testdb::clustered(|db,left,right|async move{
        let c=left.member("northcorp").await;
        let r=left.member("southrunner").await;
        let policy=json!({"private":true,"spectators":true,"publicSpectators":true,"fullInfo":true,"publicFullInfo":true});
        let setup=patch(policy.clone(),json!({"format":"starter","side":"corp"}));
        for invalid in [json!({"publicSpectators":false}),json!({"fullInfo":false})]{c.reject("room",patch(setup.clone(),invalid),"").await;}
        let room=create(&c,&r,&policy).await;
        let request=patch(policy.clone(),json!({"room":room,"ready":true}));
        let mut missing=request.clone();missing.as_object_mut().unwrap().remove("publicFullInfo");
        for player in [&c,&r]{
            player.reject("ready",missing.clone(),"public full-information").await;
            player.reject("ready",patch(request.clone(),json!({"fullInfo":false})),"public full-information").await;
        }
        old_consent(&db,&room,"publicFull").await;
        r.reject("ready",request,"opponent must review").await;
        let s=ready(&c,&r,&room,&policy).await;
        let seat=s.watch(&c).await;
        let full=seat["fullKey"].as_str().unwrap();
        let mut viewer=right.member("fullviewer").await.socket().await;
        let mut coach=right.member("fullcoach").await.socket().await;
        let standard=viewer.send("spectate",json!({"match":s.0})).await;
        let listed=listing(&db,"fullviewer").await;
        assert_eq!(listed["match"],s.0);
        assert_eq!(listed["seats"],json!({}));
        for info in [&listed,&seat,&standard]{
            assert_eq!(info["private"],true);
            assert_eq!(info["viewing"],"public");
            assert_eq!(info["fullInfo"],true);
            assert_eq!(info["publicFullInfo"],true);
        }
        check_view(&standard,"public");
        no_secrets(&json!([listed,standard]),&[&room,full]);
        for scope in ["public","corp","runner","omni"]{
            let snap=coach.send("spectate",json!({"match":s.0,"perspective":scope})).await;
            check_view(&snap,scope);
            no_secrets(&snap,&[&room,full]);
            if scope=="omni"{check_log(&mut coach,&s,&snap).await;}
        }
        close(&r,&s,"full").await;
        closed(&mut coach,&s).await;
        let redacted=viewer.next(|msg|msg["snapshot"]["perspective"]=="public"&&msg["snapshot"]["fullInfo"]==false).await["snapshot"].clone();
        assert_eq!(redacted["brief"]["revision"],standard["brief"]["revision"]);
        for info in [redacted,listing(&db,"fullviewer").await]{
            assert_eq!(info["viewing"],"public");assert_eq!(info["fullInfo"],false);assert_eq!(info["publicFullInfo"],false);
        }
        reject(&mut coach,"spectatorLog",s.stamp(&standard,json!({"perspective":"omni"})),"live board").await;
        for extra in [json!({}),json!({"fullKey":full})]{
            reject(&mut coach,"spectate",patch(json!({"match":s.0,"perspective":"omni"}),extra),"unavailable").await;
        }
        assert_eq!(coach.send("spectate",json!({"match":s.0})).await["perspective"],"public");
        play(&s,&mut c.socket().await,"concede").await;
        assert_eq!(viewer.revision(&s.0,1).await["perspective"],"public");
        rematch(&s,&c,&r,"rematch").await;
        let next=ready(&c,&r,&room,&patch(policy,json!({"fullInfo":false,"publicFullInfo":false}))).await;
        assert!(next.watch(&r).await.get("fullKey").is_none());
        reject(&mut coach,"spectate",json!({"match":next.0,"perspective":"omni"}),"unavailable").await;
        assert_eq!(viewer.send("spectate",json!({"match":next.0})).await["publicFullInfo"],false);
    }).await;
}

async fn check_log(viewer: &mut Socket, s: &Session, view: &Value) {
    let request = s.stamp(view, json!({"perspective":view["perspective"]}));
    let messages = viewer
        .send(
            "spectatorLog",
            patch(request.clone(), json!({"structured":true})),
        )
        .await;
    assert_eq!(messages, Value::Array(expanded_messages(&view["view"])));
    let expected = messages
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["raw"].clone())
        .collect::<Vec<_>>();
    assert_eq!(viewer.send("spectatorLog", request).await, json!(expected));
}

// spectating:422
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn watch_key_is_checked_again_at_read_time_and_is_distinct_from_the_replay_link() {
    testdb::replicas(|db,node,_|async move{
        let c=node.peer("linkcorp").await;
        let r=node.peer("linkrunner").await;
        let guest=node.peer("linkguest").await;
        let mut viewer=guest.socket().await;
        let policy=json!({"private":true,"spectators":true});
        let room=create(&c,&r,&policy).await;
        let s=ready(&c,&r,&room,&policy).await;
        let seat=s.watch(&c).await;
        assert_eq!(seat["viewing"],"invite");
        assert_eq!(seat["canCloseViewing"],true);
        let key=seat["watchKey"].as_str().unwrap();
        assert!(!key.is_empty()&& key!=s.0 && key!=room);
        assert_eq!(s.watch(&r).await["watchKey"],key);
        assert_eq!(inspect(&guest,&room).await["watchKey"],key);
        no_secrets(&directory(&db,"linkguest").await,&[key]);
        for extra in [json!({}),json!({"watchKey":s.0}),json!({"watchKey":room}),json!({"watchKey":key,"perspective":"runner"})]{
            reject(&mut viewer,"spectate",patch(json!({"match":s.0}),extra),"unavailable").await;
        }
        let snap=viewer.send("spectate",json!({"match":s.0,"watchKey":key})).await;
        no_secrets(&snap,&[key]);
        check_log(&mut viewer,&s,&snap).await;
        s.act(&c,"concede").await;
        let link=c.send("setReplayLink",json!({"match":s.0,"branch":0,"guests":false,"perspective":"corp","key":null})).await;
        assert!(link["key"].is_string());
        reject(&mut viewer,"spectate",json!({"match":s.0,"watchKey":link["key"]}),"unavailable").await;
        reject(&mut viewer,"linkedReplay",json!({"match":s.0,"key":key}),"unavailable").await;
        assert_eq!(db.execute("UPDATE native_matches SET data=jsonb_set(data,'{watchKey}','\"changed\"') WHERE id=$1",&[&s.0]).await.unwrap(),1);
        reject(&mut viewer,"spectatorLog",s.stamp(&snap,json!({"perspective":"public"})),"live board").await;
        assert_eq!(db.execute("UPDATE native_matches SET data=data-'watchKey' WHERE id=$1",&[&s.0]).await.unwrap(),1);
        reject(&mut viewer,"spectate",json!({"match":s.0}),"unavailable").await;
    }).await;
}

// spectating:459
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_full_information_invitation_expires_on_rematch_and_cannot_authorize_the_next_board() {
    testdb::replicas(|db,node,_|async move{
        let c=node.peer("oldcorp").await;
        let r=node.peer("oldrunner").await;
        let guest=node.peer("oldguest").await;
        let mut viewer=guest.socket().await;
        let policy=json!({"private":true,"spectators":true,"fullInfo":true});
        let room=create(&c,&r,&policy).await;
        c.reject("ready",json!({"room":room,"ready":true,"spectators":true}),"full").await;
        let s=ready(&c,&r,&room,&policy).await;
        let seat=s.watch(&c).await;
        let key=seat["fullKey"].as_str().unwrap();
        let watch=seat["watchKey"].as_str().unwrap();
        assert!(!key.is_empty()&&key!=s.0&&key!=room);
        assert!(!watch.is_empty()&&key!=watch);
        assert_eq!(s.watch(&r).await["fullKey"],key);
        reject(&mut c.socket().await,"spectate",json!({"match":s.0,"fullKey":key,"perspective":"omni"}),"seat").await;
        r.send("chat",json!({"match":s.0,"text":"Hello everyone"})).await;
        let info=inspect(&guest,&room).await;
        assert_eq!(info["match"],s.0);
        no_secrets(&info,&[key]);
        let entry=listing(&db,"oldguest").await;
        assert_eq!(entry,json!({"id":entry["id"],"title":info["title"],"format":"starter","private":true,"status":"playing","seats":{},"identities":identities(),
            "lastActiveAt":info["lastActiveAt"],"viewing":"invite","fullInfo":true,"publicFullInfo":false,"allowSpectatorChat":true}));
        for extra in [json!({}),json!({"fullKey":room}),json!({"fullKey":s.0}),json!({"fullKey":watch})]{
            reject(&mut viewer,"spectate",patch(json!({"match":s.0,"perspective":"omni"}),extra),"").await;
        }
        for scope in ["corp","runner","omni","public"]{
            let board=viewer.send("spectate",json!({"match":s.0,"fullKey":key,"perspective":scope})).await;
            check_view(&board,scope);
            assert_eq!(board["chat"][0]["text"],"Hello everyone");
            no_secrets(&board,&[&room,key,watch]);
            check_log(&mut viewer,&s,&board).await;
        }
        play(&s,&mut c.socket().await,"concede").await;
        let result=viewer.revision(&s.0,1).await;
        assert_eq!(directory(&db,"oldguest").await["rooms"],json!([]));
        assert_eq!(result["view"]["winner"],"runner");
        assert_eq!(result["perspective"],"public");
        for p in [&c,&r]{
            p.socket().await.send("rematch",s.stamp(&result,json!({}))).await;
        }
        closed(&mut viewer,&s).await;
        reject(&mut viewer,"spectate",json!({"match":s.0,"fullKey":key,"perspective":"omni"}),"").await;
        let next=ready(&c,&r,&room,&policy).await;
        let seat=next.watch(&r).await;
        let next_key=seat["fullKey"].as_str().unwrap();
        assert!(!next_key.is_empty()&&next_key!=key);
        reject(&mut viewer,"spectate",json!({"match":next.0,"fullKey":key,"perspective":"omni"}),"").await;
        reject(&mut viewer,"spectate",json!({"match":next.0,"watchKey":watch}),"").await;
        let new=listing(&db,"oldguest").await;
        assert_eq!(new,patch(entry,json!({"lastActiveAt":inspect(&c,&room).await["lastActiveAt"]})));
        let invitation=json!({"match":next.0,"fullKey":next_key,"perspective":"omni"});
        viewer.send("spectate",invitation.clone()).await;
        close(&c,&next,"all").await;
        closed(&mut viewer,&next).await;
        reject(&mut viewer,"spectate",invitation,"").await;
    }).await;
}

// spectating:519
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn one_account_on_two_sockets_receives_different_views_from_the_remote_replica() {
    testdb::clustered(|db, left, right| async move {
        let c = left.member("corp_player").await;
        let r = left.member("runner_player").await;
        let guest = right.member("observer").await;
        let mut viewer = guest.socket().await;
        let mut coach = right.resume(&guest).socket().await;
        let room = create(&c, &r, &json!({"private":false,"fullInfo":true})).await;
        c.reject(
            "ready",
            json!({"room":room,"ready":true,"spectators":true}),
            "full",
        )
        .await;
        let s = ready(
            &c,
            &r,
            &room,
            &json!({"private":false,"spectators":true,"fullInfo":true}),
        )
        .await;
        let seat = s.watch(&c).await;
        let key = seat["fullKey"].as_str().unwrap();
        let full = json!({"match":s.0,"fullKey":key,"perspective":"omni"});
        viewer.send("spectate", json!({"match":s.0})).await;
        coach.send("spectate", full.clone()).await;
        let mut cs = c.socket().await;
        let mut rs = r.socket().await;
        play(&s, &mut cs, "keep").await;
        let normal = viewer.revision(&s.0, 1).await;
        let trusted = coach.revision(&s.0, 1).await;
        no_secrets(&directory(&db, "observer").await, &[key]);
        assert_eq!(normal["spectator"]["runner"], "@runner_player");
        check_view(&normal, "public");
        check_view(&trusted, "omni");
        reject(
            &mut viewer,
            "spectatorLog",
            s.stamp(&normal, json!({"perspective":"omni"})),
            "",
        )
        .await;
        rs.send("closeViewing", json!({"match":s.0,"scope":"full"}))
            .await;
        closed(&mut coach, &s).await;
        assert!(s.watch(&c).await.get("fullKey").is_none());
        reject(
            &mut coach,
            "spectatorLog",
            s.stamp(&trusted, json!({"perspective":"omni"})),
            "",
        )
        .await;
        reject(&mut coach, "spectate", full, "").await;
        play(&s, &mut rs, "keep").await;
        assert_eq!(viewer.revision(&s.0, 2).await["perspective"], "public");
        reject(
            &mut cs,
            "closeViewing",
            json!({"match":s.0,"scope":"all"}),
            "public",
        )
        .await;
        assert_eq!(listing(&db, "observer").await["match"], s.0);
        play(&s, &mut cs, "credit").await;
        assert_eq!(viewer.revision(&s.0, 3).await["perspective"], "public");
    })
    .await;
}
