//! Waiting-room and live spectator permissions use distinct handles. Check
//! both regular replies and unsolicited updates on the receiving replica.
use crate::native::testdb::{Socket, clustered};
use serde_json::{Value, json};
async fn follow(p: &mut Socket, room: &Value) -> Value {
    // Only a fresh feed can answer this subscription. A previous chat
    // update from the same waiting room can still be in the receive queue.
    p.send("roomDefaults", json!({})).await;
    let previous = |v: &Value| v["spectatorRoom"]["id"] == *room;
    while p.pending().iter().any(previous) {
        p.next(previous).await;
    }
    p.send("followSpectators", json!({"room":room,"watch":true}))
        .await;
    p.next(|v| v["spectatorRoom"]["id"] == *room).await["spectatorRoom"].take()
}

async fn handoff(p: &mut Socket) -> Value {
    p.next(|v| v["spectatorRoom"]["match"].is_string()).await["spectatorRoom"].take()
}

async fn denied(p: &mut Socket, op: &str, args: Value) {
    let res = p.request(op, args).await;
    assert!(res["error"].is_string(), "unexpected {op} success {res}");
}
fn last(chat: &Value) -> &Value {
    chat.as_array()
        .and_then(|l| l.last())
        .unwrap_or(&Value::Null)
}
fn texts(v: &Value) -> Vec<&str> {
    v["chat"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|line| line["text"].as_str().unwrap())
        .collect()
}

async fn received(p: &mut Socket, id: &Value, text: &str) -> Value {
    p.next(|v| {
        let b = &v["snapshot"];
        b["brief"]["id"] == *id && last(&b["chat"])["text"] == text
    })
    .await["snapshot"]
        .take()
}

async fn waiting(p: &mut Socket, id: &Value, text: &str) -> Value {
    let v = p
        .next(|v| {
            v["rooms"].as_array().is_some_and(|rs| {
                rs.iter()
                    .any(|r| r["id"] == *id && last(&r["chat"])["text"] == text)
            })
        })
        .await;
    let room = v["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == *id)
        .unwrap();
    last(&room["chat"]).clone()
}

async fn alias(p: &mut Socket) -> Value {
    p.next(|v| v["rooms"][0]["id"].is_string()).await["rooms"][0].take()
}

async fn feed_closed(p: &mut Socket, id: &Value) {
    assert_eq!(
        follow(p, id).await,
        json!({"id":id,"lines":[],"closed":true})
    );
}

async fn ready(host: &mut Socket, runner: &mut Socket, id: &Value, mut policy: Value) {
    policy["room"] = id.clone();
    policy["ready"] = true.into();
    for p in [host, runner] {
        p.send("ready", policy.clone()).await;
    }
}

async fn rematch(host: &mut Socket, runner: &mut Socket, id: &Value) {
    for p in [host, runner] {
        let board = p.watch(id).await;
        p.send("rematch", Socket::stamp(&board)).await;
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn signed_in_followers_share_sender_quota_and_retry_identity_across_replicas() {
    clustered(|_, left, right| Box::pin(async move {
        let mut guest = left.guest(&"a".repeat(64)).socket().await;
        let mut host = left.member("host").await.socket().await;
        let p = right.member("viewer").await;
        let mut viewer = p.socket().await;
        let mut other = left.resume(&p).socket().await;
        let room = host
            .send(
                "room",
                json!({"side":"corp","format":"starter","private":false}),
            )
            .await;
        for op in ["followSpectators", "spectatorChat"] {
            guest
                .reject(
                    op,
                    json!({"room":room,"watch":true,"text":"Hello"}),
                    "sign in",
                )
                .await;
        }
        denied(
            &mut viewer,
            "spectatorChat",
            json!({"room":room,"text":"Hello"}),
        )
        .await;
        assert_eq!(
            follow(&mut viewer, &room).await,
            json!({"id":room,"lines":[]})
        );
        for text in [
            Value::Null,
            json!("  "),
            json!("x".repeat(501)),
            json!("bad\u{202e}text"),
        ] {
            denied(
                &mut viewer,
                "spectatorChat",
                json!({"room":room,"text":text}),
            )
            .await;
        }
        let text = "x".repeat(500);
        let body = json!({"room":room,"name":"host","side":"runner","text":format!(" {text} "),"at":1,"mine":false});
        let n = viewer
            .request_id("spectatorChat", body.clone(), "once")
            .await["value"]
            .take();
        assert_eq!(n, 1);
        let mut sent = waiting(&mut host, &room, &text).await;
        assert!(sent["at"].as_i64().unwrap() > 1);
        assert_eq!(
            sent,
            json!({"n":n,"name":"viewer","text":text,"at":sent["at"]})
        );
        sent["mine"] = true.into();
        assert_eq!(follow(&mut other, &room).await["lines"], json!([sent]));
        assert_eq!(
            other.request_id("spectatorChat", body, "once").await["value"],
            n
        );
        viewer
            .send("followSpectators", json!({"room":room,"watch":false}))
            .await;
        denied(
            &mut viewer,
            "spectatorChat",
            json!({"room":room,"text":"Unsubscribed"}),
        )
        .await;
        viewer.clear_pending();
        for i in 1..6 {
            let text = format!("Message {i}");
            let n = other
                .send("spectatorChat", json!({"room":room,"text":text}))
                .await;
            assert_eq!(waiting(&mut host, &room, &text).await["n"], n);
        }
        denied(
            &mut other,
            "spectatorChat",
            json!({"room":room,"text":"Seventh"}),
        )
        .await;
        let mut listener = right.member("listener").await.socket().await;
        assert_eq!(
            follow(&mut listener, &room).await["lines"]
                .as_array()
                .unwrap()
                .len(),
            6
        );
        host.send("leave", json!({"room":room})).await;
        let closed = listener
            .next(|f| f["spectatorRoom"]["closed"] == true)
            .await;
        assert_eq!(
            closed["spectatorRoom"],
            json!({"id":room,"lines":[],"closed":true})
        );
        viewer.send("roomDefaults", json!({})).await;
        assert!(
            viewer
                .pending()
                .iter()
                .all(|v| v.get("spectatorRoom").is_none())
        );
    })).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn private_handoff_keeps_messages_and_sender_identity_out_of_other_rooms_and_replays() {
    clustered(|_, left, right| {
        Box::pin(async move {
            let mut c = left.member("host").await.socket().await;
            let mut r = left.member("opponent").await.socket().await;
            let disabled = c
                .send(
                    "room",
                    json!({"side":"corp","format":"starter","private":true}),
                )
                .await;
            let mut v = right.member("viewer").await.socket().await;
            feed_closed(&mut v, &disabled).await;
            feed_closed(&mut v, &json!("bad:address")).await;
            c.send("leave", json!({"room":disabled})).await;
            let room = c
                .send(
                    "room",
                    json!({"side":"corp","format":"starter","private":true,"spectators":true}),
                )
                .await;
            r.send("join", json!({"room":room,"side":"runner"})).await;
            let opaque =
                v.next(|f| f["rooms"][0]["status"] == "preparing").await["rooms"][0]["id"].take();
            assert_ne!(opaque, room);
            feed_closed(&mut v, &opaque).await;
            denied(
                &mut v,
                "spectatorChat",
                json!({"room":opaque,"text":"Outside"}),
            )
            .await;
            let mut bystander = right.member("bystander").await.socket().await;
            follow(&mut v, &room).await;
            let n = v
                .send("spectatorChat", json!({"room":room,"text":"Good luck"}))
                .await;
            ready(&mut c, &mut r, &room, json!({"spectators":true})).await;
            let id = c.send("inspect", json!({"room":room})).await["match"].take();
            let seat = c.watch(&id).await;
            let key = &seat["watchKey"];
            assert!(key.is_string());
            let expected = json!({"id":room,"lines":[],"match":id,"watchKey":key});
            assert_eq!(handoff(&mut v).await, expected);
            assert_eq!(follow(&mut v, &room).await, expected);
            denied(
                &mut v,
                "spectatorChat",
                json!({"room":room,"text":"Still waiting?"}),
            )
            .await;
            denied(
                &mut v,
                "spectatorChat",
                json!({"match":id,"text":"No active watch"}),
            )
            .await;
            let board = v.send("spectate", json!({"match":id,"watchKey":key})).await;
            let line = &board["chat"][0];
            assert_eq!(line["n"], n);
            assert_eq!(line["mine"], true);
            assert_eq!(line["text"], "Good luck");
            v.send("unfollow", json!({"match":id})).await;
            denied(
                &mut v,
                "spectatorChat",
                json!({"match":id,"text":"Not watching"}),
            )
            .await;
            c.play(&id, "concede").await;
            assert!(
                !c.send("replay", json!({"match":id,"perspective":"corp"}))
                    .await
                    .to_string()
                    .contains("Good luck")
            );
            rematch(&mut c, &mut r, &id).await;
            denied(&mut c, "chat", json!({"match":id,"text":"Old deal"})).await;
            assert_eq!(follow(&mut v, &room).await["lines"], json!([]));
            bystander.send("roomDefaults", json!({})).await;
            assert!(
                bystander
                    .pending()
                    .iter()
                    .all(|v| v.get("spectatorRoom").is_none()
                        && !v.to_string().contains(key.as_str().unwrap()))
            );
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn watch_only_invites_rotate_separately_from_public_and_private_seat_keys() {
    for private in [false, true] {
        clustered(move |db, left, right| Box::pin(async move {
            let mut c = left.member("host").await.socket().await;
            let mut r = left.member("runner").await.socket().await;
            let mut v = right.member("viewer").await.socket().await;
            v.empty_lobby().await;
            let room = c.send("room", json!({
                "format": "starter",
                "side": "corp",
                "private": private,
                "spectators": "link",
                "fullInfo": true
            })).await;
            let inspect = json!({"room":room});
            let join = json!({"room":room,"side":"runner"});
            r.send("join", join.clone()).await;
            let old = r.send("inspect", inspect.clone()).await["watchInvite"].take();
            assert!(old.is_string());
            r.send("leave", inspect.clone()).await;
            denied(&mut r, "inspect", json!({"room":old})).await;
            let invite = c.send("inspect", inspect.clone()).await["watchInvite"].take();
            assert!(invite.is_string() && invite != room && invite != old);
            let listing = alias(&mut v).await;
            assert_eq!(listing["private"], private);
            assert_eq!(listing["viewing"], "invite");
            assert_eq!(listing["id"] == room, !private);
            let info = r.send("inspect", inspect.clone()).await;
            for item in [listing, info] {
                assert_ne!(item["spectators"], true);
                assert!(!item.to_string().contains(invite.as_str().unwrap()));
            }
            feed_closed(&mut r, &room).await;
            denied(
                &mut r,
                "spectatorChat",
                json!({"room":room,"text":"No invitation"}),
            )
            .await;
            denied(&mut v, "join", json!({"room":invite,"side":"runner"})).await;
            let preview = v.send("inspect", json!({"room":invite,"watch":true})).await;
            assert_eq!(preview["watchOnly"], true);
            assert!(!preview.to_string().contains(room.as_str().unwrap()));
            follow(&mut v, &invite).await;
            v.send("spectatorChat", json!({"room":invite,"text":"Good luck"}))
                .await;
            r.send("join", join).await;
            let update = v
                .next(|v| v["roomPreview"]["value"]["status"] == "preparing")
                .await;
            assert!(!update.to_string().contains(room.as_str().unwrap()));
            // The native schema has a distinct invitation. A legacy 'full'
            // consent cannot satisfy the separate link-only viewing offer.
            let key = room.as_str().unwrap();
            let saved: Value = db
                .query_one("SELECT data FROM native_rooms WHERE id=$1", &[&key])
                .await
                .unwrap()
                .get(0);
            assert_eq!(saved["watchInvite"], invite);
            assert_ne!(saved["publicSpectators"], true);
            db.execute("UPDATE native_rooms SET data=jsonb_set(data,'{seats,corp}',data#>'{seats,corp}' || '{\"ready\":true,\"viewingConsent\":\"full\"}'::jsonb) WHERE id=$1",&[&key]).await.unwrap();
            r.reject(
                "ready",
                json!({"room":room,"ready":true,"fullInfo":true}),
                "spectator",
            )
            .await;
            r.reject(
                "ready",
                json!({"room":room,"ready":true,"spectators":true,"fullInfo":true}),
                "opponent must review",
            )
            .await;
            ready(
                &mut c,
                &mut r,
                &room,
                json!({"spectators":true,"fullInfo":true}),
            )
            .await;
            let notice = handoff(&mut v).await;
            let id = &notice["match"];
            let watch = &notice["watchKey"];
            assert!(id.is_string() && watch.is_string() && *watch != invite);
            let live: Value = db
                .query_one(
                    "SELECT data FROM native_matches WHERE id=$1",
                    &[&id.as_str().unwrap()],
                )
                .await
                .unwrap()
                .get(0);
            assert_ne!(live["listed"], true);
            let seat = c.watch(id).await;
            assert_eq!(seat["private"], private);
            assert_eq!(seat["watchKey"], *watch);
            assert_eq!(seat["viewing"], "invite");
            let access = v.send("inspect", json!({"room":invite})).await;
            assert_eq!(access["watchKey"], *watch);
            assert!(
                !access
                    .to_string()
                    .contains(seat["fullKey"].as_str().unwrap())
            );
            let directory = v.next(|m| m["rooms"][0]["status"] == "playing").await;
            assert!(!directory.to_string().contains(watch.as_str().unwrap()));
            assert!(directory["rooms"][0].get("match").is_none());
            denied(&mut v, "inspect", inspect).await;
            feed_closed(&mut v, &room).await;
            denied(&mut v, "spectate", json!({"match":id})).await;
            denied(
                &mut v,
                "spectate",
                json!({"match":id,"watchKey":watch,"perspective":"omni"}),
            )
            .await;
            let request = json!({"match":id,"watchKey":watch});
            let board = v.send("spectate", request.clone()).await;
            assert_eq!(board["perspective"], "public");
            assert_eq!(board["chat"][0]["text"], "Good luck");
            r.send("closeViewing", json!({"match":id,"scope":"all"}))
                .await;
            v.next(|v| v["viewingClosed"] == *id).await;
            denied(&mut v, "inspect", json!({"room":invite})).await;
            denied(&mut v, "spectate", request).await;
        })).await;
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_public_vacancy_never_opens_a_closed_spectator_feed_even_on_rematch() {
    clustered(|_, left, right| {
        Box::pin(async move {
            let mut c = left.member("host").await.socket().await;
            let mut r = left.member("runner").await.socket().await;
            let mut v = right.member("viewer").await.socket().await;
            r.empty_lobby().await;
            let room = c
                .send(
                    "room",
                    json!({"format":"starter","side":"corp","private":false,"spectators":"off"}),
                )
                .await;
            let row = alias(&mut r).await;
            assert_eq!(row["viewing"], "off");
            r.send("join", json!({"room":row["id"],"side":"runner"}))
                .await;
            feed_closed(&mut v, &room).await;
            ready(&mut c, &mut r, &room, json!({})).await;
            let id = c.send("inspect", json!({"room":room})).await["match"].take();
            let listed = v
                .next(|v| {
                    v["rooms"]
                        .as_array()
                        .is_some_and(|r| r.is_empty() || r[0]["status"] == "playing")
                })
                .await;
            assert!(listed["rooms"][0].get("match").is_none());
            denied(&mut v, "inspect", json!({"room":room})).await;
            denied(&mut v, "spectate", json!({"match":id})).await;
            c.play(&id, "concede").await;
            rematch(&mut c, &mut r, &id).await;
            assert_eq!(
                c.send("inspect", json!({"room":room})).await["viewing"],
                "off"
            );
            feed_closed(&mut v, &room).await;
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_masked_listing_shares_live_chat_then_revokes_one_perspective_at_a_time() {
    clustered(|_, left, right| {
        Box::pin(async move {
            let mut c = left.member("host").await.socket().await;
            let mut r = left.member("opponent").await.socket().await;
            let mut v = right.member("viewer").await.socket().await;
            let mut coach = right.member("coach").await.socket().await;
            v.empty_lobby().await;
            let room = c
                .send(
                    "room",
                    json!({
                        "format": "starter",
                        "side": "corp",
                        "private": true,
                        "spectators": true,
                        "publicSpectators": true,
                        "fullInfo": true
                    }),
                )
                .await;
            let alias = alias(&mut v).await["id"].take();
            assert_ne!(room, alias);
            assert_eq!(follow(&mut v, &alias).await, json!({"id":alias,"lines":[]}));
            let before = c.send("inspect", json!({"room":room})).await;
            let chat = &before["chatId"];
            assert!(chat.is_string());
            assert_eq!(before["allowSpectatorChat"], true);
            v.send("spectatorChat", json!({"room":alias,"text":"Hello"}))
                .await;
            assert_eq!(waiting(&mut c, &room, "Hello").await["name"], "viewer");
            c.send(
                "roomChat",
                json!({"room":room,"chatId":chat,"text":"Welcome"}),
            )
            .await;
            let feed = v
                .next(|v| last(&v["spectatorRoom"]["lines"])["text"] == "Welcome")
                .await;
            assert_eq!(last(&feed["spectatorRoom"]["lines"])["side"], "corp");
            r.send("join", json!({"room":room,"side":"runner"})).await;
            let joined = r.send("inspect", json!({"room":room})).await;
            assert_eq!(joined["chatId"], *chat);
            assert_eq!(texts(&joined), ["Hello", "Welcome"]);
            v.send("spectatorChat", json!({"room":alias,"text":"Good luck"}))
                .await;
            for p in [&mut c, &mut r] {
                waiting(p, &room, "Good luck").await;
            }
            ready(
                &mut c,
                &mut r,
                &room,
                json!({"private":true,"spectators":true,"publicSpectators":true,"fullInfo":true}),
            )
            .await;
            let notice = handoff(&mut v).await;
            let id = &notice["match"];
            assert!(id.is_string());
            assert_eq!(notice["id"], alias);
            assert!(notice.get("publicFullInfo").is_none() && notice.get("watchKey").is_none());
            let seat = c.watch(id).await;
            let board = v.send("spectate", json!({"match":id})).await;
            let full = coach
                .send(
                    "spectate",
                    json!({"match":id,"perspective":"omni","fullKey":seat["fullKey"]}),
                )
                .await;
            let listing = v.next(|v| v["rooms"][0]["status"] == "playing").await;
            for item in [&notice, &board, &full, &listing] {
                for secret in [&room, &seat["fullKey"], chat, &joined["chatId"]] {
                    assert!(!item.to_string().contains(secret.as_str().unwrap()));
                }
            }
            assert_eq!(board["allowSpectatorChat"], true);
            for item in [&seat, &board, &full] {
                assert_eq!(texts(item), ["Hello", "Welcome", "Good luck"]);
            }
            c.send("chat", json!({"match":id,"text":"Dealt","side":"runner"}))
                .await;
            let update = received(&mut v, id, "Dealt").await;
            assert_eq!(update["brief"]["revision"], board["brief"]["revision"]);
            assert_eq!(last(&update["chat"])["side"], "corp");
            assert_eq!(last(&update["chat"])["name"], "host");
            let mut second = right.member("another").await.socket().await;
            second.send("spectate", json!({"match":id})).await;
            v.send("spectatorChat", json!({"match":id,"text":"Watching"}))
                .await;
            assert_eq!(
                last(&received(&mut v, id, "Watching").await["chat"])["mine"],
                true
            );
            assert!(
                last(&received(&mut second, id, "Watching").await["chat"])
                    .get("mine")
                    .is_none()
            );
            assert_eq!(last(&c.watch(id).await["chat"])["text"], "Watching");
            coach
                .send("spectatorChat", json!({"match":id,"text":"Thanks"}))
                .await;
            assert_eq!(
                received(&mut c, id, "Thanks").await["brief"]["revision"],
                board["brief"]["revision"]
            );
            r.send("closeViewing", json!({"match":id,"scope":"full"}))
                .await;
            coach.next(|v| v["viewingClosed"] == *id).await;
            denied(
                &mut coach,
                "spectatorChat",
                json!({"match":id,"text":"Revoked"}),
            )
            .await;
            v.send("spectatorChat", json!({"match":id,"text":"Still here"}))
                .await;
            c.send("closeViewing", json!({"match":id,"scope":"all"}))
                .await;
            v.next(|v| v["viewingClosed"] == *id).await;
            denied(&mut v, "spectatorChat", json!({"match":id,"text":"Closed"})).await;
            let after = c.watch(id).await;
            assert_eq!(after["allowSpectatorChat"], false);
            assert_eq!(last(&after["chat"])["text"], "Still here");
            c.send("chat", json!({"match":id,"text":"Now just us"}))
                .await;
            assert_eq!(last(&r.watch(id).await["chat"])["text"], "Now just us");
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn public_full_information_still_excludes_live_player_chat_on_each_deal() {
    clustered(|_, left, right| Box::pin(async move {
        let mut c = left.member("host").await.socket().await;
        let mut r = left.member("runner").await.socket().await;
        let mut v = right.member("viewer").await.socket().await;
        let policy = json!({"private":false,"spectators":true,"fullInfo":true,"publicFullInfo":true,"allowSpectatorChat":false});
        let mut request = policy.clone();
        request["format"] = "starter".into();
        request["side"] = "corp".into();
        let room = c.send("room", request).await;
        r.send("join", json!({"room":room,"side":"runner"})).await;
        let waiting_room = c.send("inspect", json!({"room":room})).await;
        assert_eq!(waiting_room["allowSpectatorChat"], false);
        assert_eq!(waiting_room["publicFullInfo"], true);
        c.reject(
            "ready",
            json!({"room":room,"ready":true,"spectators":true,"fullInfo":true,"publicFullInfo":false}),
            "public full-information",
        )
        .await;
        assert_eq!(follow(&mut v, &room).await, json!({"id":room,"lines":[]}));
        v.send(
            "spectatorChat",
            json!({"room":room,"text":"See you at the table"}),
        )
        .await;
        waiting(&mut r, &room, "See you at the table").await;
        for deal in 0..2 {
            ready(&mut c, &mut r, &room, policy.clone()).await;
            let id = c.send("inspect", json!({"room":room})).await["match"].take();
            let seat = c.watch(&id).await;
            assert_eq!(seat["allowSpectatorChat"], false);
            assert_eq!(seat["publicFullInfo"], true);
            if deal == 0 {
                assert_eq!(
                    handoff(&mut v).await,
                    json!({"id":room,"lines":[],"match":id,"publicFullInfo":true})
                );
                assert_eq!(seat["chat"][0]["text"], "See you at the table");
            } else {
                assert!(texts(&seat).is_empty());
            }
            r.send("chat", json!({"match":id,"text":"Players only"}))
                .await;
            assert_eq!(last(&c.watch(&id).await["chat"])["text"], "Players only");
            for perspective in ["public", "omni"] {
                let snap = v
                    .send("spectate", json!({"match":id,"perspective":perspective}))
                    .await;
                assert_eq!(snap["publicFullInfo"], true);
                assert_eq!(snap["perspective"], perspective);
                assert_eq!(snap["allowSpectatorChat"], false);
                assert!(snap.get("chat").is_none());
                denied(
                    &mut v,
                    "spectatorChat",
                    json!({"match":id,"text":"Not allowed"}),
                )
                .await;
            }
            c.play(&id, "concede").await;
            assert!(
                v.revision(id.as_str().unwrap(), 1)
                    .await
                    .get("chat")
                    .is_none()
            );
            if deal == 0 {
                rematch(&mut c, &mut r, &id).await;
                assert_eq!(
                    c.send("inspect", json!({"room":room})).await["allowSpectatorChat"],
                    false
                );
            }
        }
    })).await;
}
