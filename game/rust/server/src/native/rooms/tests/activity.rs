use super::super::{WAITING_MS as DAY, activity, now};
use crate::native::testdb::{self, Node, Socket};
use serde_json::{Value, json};
use tokio_postgres::Client;

async fn saved(db: &Client, id: &Value) -> Value {
    db.query_one(
        "SELECT data FROM native_rooms WHERE id=$1",
        &[&id.as_str().unwrap()],
    )
    .await
    .unwrap()
    .get(0)
}

async fn age(db: &Client, id: &Value, t: Option<i64>) {
    assert_eq!(db.execute("UPDATE native_rooms SET data=CASE WHEN $2::bigint IS NULL THEN data-'lastActiveAt' ELSE jsonb_set(data,'{lastActiveAt}',to_jsonb($2::bigint)) END WHERE id=$1",&[&id.as_str().unwrap(),&t]).await.unwrap(),1);
}

async fn sweep(db: &mut Client, node: &Node, at: i64) -> Value {
    json!(activity::sweep(db, &node.0, at).await.unwrap())
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn site_activity_only_renews_a_public_vacancy_for_a_current_owner() {
    testdb::replicas(|db, left, right| {
        Box::pin(async move {
            let mut host = left.peer("host").await.socket().await;
            let mut other = right.peer("other").await.socket().await;
            let id = host
                .send(
                    "room",
                    json!({"format":"starter","side":"corp","private":false,"spectators":"off"}),
                )
                .await;
            async fn renew(db: &Client, id: &Value, p: &mut Socket) -> bool {
                let old = now() - DAY / 2;
                age(db, id, Some(old)).await;
                p.send("roomActive", json!({"room":id,"openOnly":true}))
                    .await;
                saved(db, id).await["lastActiveAt"].as_i64().unwrap() > old
            }
            assert!(renew(&db, &id, &mut host).await);
            other.send("join", json!({"room":id,"side":"runner"})).await;
            assert!(!renew(&db, &id, &mut host).await);
            host.send("leave", json!({"room":id})).await;
            host.reject(
                "roomActive",
                json!({"room":id,"openOnly":true}),
                "unavailable",
            )
            .await;
            assert!(renew(&db, &id, &mut other).await);
            let private = host
                .send(
                    "room",
                    json!({"format":"starter","side":"corp","private":true,"spectators":"public"}),
                )
                .await;
            assert!(!renew(&db, &private, &mut host).await);
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn undated_rooms_only_renew_on_a_seated_visit_or_action() {
    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let mut host = left.peer("host").await.socket().await;
            let mut viewer = right.peer("viewer").await.socket().await;
            let id = host
                .send(
                    "room",
                    json!({"format":"starter","side":"corp","private":false}),
                )
                .await;
            assert!(saved(&db, &id).await["lastActiveAt"].is_number());
            age(&db, &id, None).await;
            let start = now() - DAY;
            assert_eq!(sweep(&mut db, &left, start).await, json!([]));
            assert_eq!(saved(&db, &id).await["graceStartedAt"], start);
            assert_eq!(sweep(&mut db, &left, start + DAY - 1).await, json!([]));
            let room = json!({"room":id});
            assert!(
                viewer
                    .send("inspect", room.clone())
                    .await
                    .get("lastActiveAt")
                    .is_none()
            );
            viewer
                .send("followSpectators", json!({"room":id,"watch":true}))
                .await;
            viewer
                .send("spectatorChat", json!({"room":id,"text":"Anyone here?"}))
                .await;
            viewer
                .reject("roomActive", room.clone(), "unavailable")
                .await;
            assert!(saved(&db, &id).await.get("lastActiveAt").is_none());
            host.send("roomActive", json!({"room":id,"lastActiveAt":start+2*DAY}))
                .await;
            let active = saved(&db, &id).await;
            assert!(active.get("graceStartedAt").is_none());
            assert!(active["lastActiveAt"].as_i64().unwrap() <= now());
            let v = host
                .request_id("roomActive", room.clone(), "repeat-visit")
                .await;
            assert!(v["error"].is_null(), "{v}");
            assert!(
                db.query("SELECT 1 FROM receipts WHERE id='repeat-visit'", &[])
                    .await
                    .unwrap()
                    .is_empty()
            );
            assert_eq!(sweep(&mut db, &left, start + DAY).await, json!([]));
            age(&db, &id, Some(start)).await;
            host.send(
                "roomChat",
                json!({"room":id,"chatId":active["chatId"],"text":"Yes"}),
            )
            .await;
            let renewed = saved(&db, &id).await["lastActiveAt"].as_i64().unwrap();
            assert!(renewed > start);
            assert_eq!(sweep(&mut db, &left, renewed + DAY - 1).await, json!([]));
            assert_eq!(sweep(&mut db, &left, renewed + DAY).await, json!([id]));
            host.reject("roomActive", room, "unavailable").await;
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_ready_lock_protects_the_deal_and_a_rematch_starts_a_new_lease() {
    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let mut a = left.peer("a").await.socket().await;
            let mut b = right.peer("b").await.socket().await;
            let id = a
                .send(
                    "room",
                    json!({"format":"starter","side":"corp","private":false}),
                )
                .await;
            b.send("join", json!({"room":id,"side":"runner"})).await;
            let ready = json!({"room":id,"ready":true,"spectators":true});
            a.send("ready", ready.clone()).await;
            age(&db, &id, Some(now() - DAY)).await;
            let mut other = right.0.games.acquire().await.unwrap();
            let tx = other.transaction().await.unwrap();
            tx.query_one(
                "SELECT 1 FROM native_rooms WHERE id=$1 FOR UPDATE",
                &[&id.as_str().unwrap()],
            )
            .await
            .unwrap();
            assert_eq!(sweep(&mut db, &left, now()).await, json!([]));
            tx.commit().await.unwrap();
            b.send("ready", ready).await;
            let dealt = a.send("inspect", json!({"room":id})).await;
            let game = &dealt["match"];
            assert!(game.is_string() && dealt["lastActiveAt"].as_i64().unwrap() > now() - DAY);
            assert!(saved(&db, &id).await.get("lastActiveAt").is_none());
            assert_eq!(sweep(&mut db, &left, now() + DAY).await, json!([]));
            a.play(game, "concede").await;
            assert_eq!(sweep(&mut db, &left, now() + DAY).await, json!([]));
            for p in [&mut a, &mut b] {
                let board = p.watch(game).await;
                p.send("rematch", Socket::stamp(&board)).await;
            }
            assert_eq!(sweep(&mut db, &left, now()).await, json!([]));
            assert_eq!(sweep(&mut db, &left, now() + DAY).await, json!([id]));
            assert!(a.watch(game).await["brief"]["winner"].is_string());
        })
    })
    .await;
}

async fn age_match(db: &Client, id: &Value, old: i64, legacy: bool) {
    let at = old + 1234;
    let data = if legacy {
        json!({"at":at})
    } else {
        json!({"at":at,"lastActiveAt":old})
    };
    db.execute(
        "UPDATE native_matches SET data=(data-'lastActiveAt')||$2::jsonb,updated=$3 WHERE id=$1",
        &[
            &id.as_str().unwrap(),
            &data,
            &(if legacy { at } else { old }),
        ],
    )
    .await
    .unwrap();
}
fn renewed<'a>(frame: &'a Value, alias: &Value, old: i64) -> Option<&'a Value> {
    frame["rooms"]
        .as_array()?
        .iter()
        .find(|v| v["id"] == *alias && v["lastActiveAt"].as_i64().is_some_and(|t| t > old))
}

async fn assert_renewal(
    viewer: &mut Socket,
    corp: &mut Socket,
    alias: &Value,
    room: &Value,
    game: &Value,
    old: i64,
) {
    let pushed = viewer.next(|v| renewed(v, alias, old).is_some()).await;
    let got = renewed(&pushed, alias, old).unwrap();
    assert_eq!(got["lastActiveAt"].as_i64().unwrap() % 60_000, 0);
    assert_eq!(got["seats"], json!({}));
    assert!(got.get("match").is_none());
    assert_eq!(
        got["lastActiveAt"],
        corp.send("inspect", json!({"room":room})).await["lastActiveAt"]
    );
    assert!(
        corp.watch(game).await["brief"]
            .get("lastActiveAt")
            .is_none()
    );
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn private_activity_is_minute_rounded_and_follows_the_board_on_both_replicas() {
    testdb::clustered(|db, left, right| {
        Box::pin(async move {
            let mut c = left.member("corp").await.socket().await;
            let mut r = left.member("runner").await.socket().await;
            let (room, id) = c.deal(&mut r, true).await;
            let old = (now() - DAY) / 60_000 * 60_000;
            age_match(&db, &id, old, true).await;
            let mut v = right.member("viewer").await.socket().await;
            let inspect = json!({"room":room});
            let invite = v.send("inspect", inspect.clone()).await;
            let listing = &v.next(|f| f["lobby"].is_object()).await["lobby"]["rooms"][0];
            let alias = listing["id"].clone();
            assert!(alias.is_string() && alias != room);
            assert_eq!(listing["lastActiveAt"], old);
            assert_eq!(invite["lastActiveAt"], old);
            v.send(
                "spectate",
                json!({"match":id,"watchKey":invite["watchKey"]}),
            )
            .await;
            v.send("spectatorChat", json!({"match":id,"text":"Any news?"}))
                .await;
            for p in [&mut r, &mut c] {
                let mut s = Socket::stamp(&p.watch(&id).await);
                s["key"] = "funding".into();
                p.send("move", s).await;
            }
            assert_eq!(
                c.send("inspect", inspect.clone()).await["lastActiveAt"],
                old
            );
            let board = c.watch(&id).await;
            let revision = board["brief"]["revision"].as_i64().unwrap();
            for p in [&mut c, &mut v] {
                p.send("roomDefaults", json!({})).await;
                p.clear_pending();
            }
            c.answer(&board, "keep").await;
            for p in [&mut c, &mut v] {
                let first = p
                    .next(|f| {
                        let brief = &f["snapshot"]["brief"];
                        brief["id"] == id
                            && brief["revision"].as_i64().is_some_and(|rev| rev > revision)
                            || f["rooms"].as_array().is_some_and(|rooms| {
                                rooms
                                    .iter()
                                    .any(|r| r["lastActiveAt"].as_i64().is_some_and(|t| t > old))
                            })
                    })
                    .await;
                assert_eq!(
                    first["snapshot"]["brief"]["id"], id,
                    "expected the new board before the activity update"
                );
            }
            assert_renewal(&mut v, &mut c, &alias, &room, &id, old).await;
            age_match(&db, &id, old, false).await;
            // Replicas suppress unchanged directories. Publish the aged
            // fixture first so renewing within this same minute is observable.
            crate::native::registry::refresh(&right.0);
            v.next(|f| f["rooms"][0]["lastActiveAt"] == old).await;
            r.send("chat", json!({"match":id,"text":"Here!"})).await;
            assert_renewal(&mut v, &mut c, &alias, &room, &id, old).await;
            age_match(&db, &id, old, false).await;
            // Replicas suppress unchanged directories. Publish the aged
            // fixture first so renewing within this same minute is observable.
            crate::native::registry::refresh(&right.0);
            v.next(|f| f["rooms"][0]["lastActiveAt"] == old).await;
            let mut stamp = Socket::stamp(&r.watch(&id).await);
            stamp["to"] = 0.into();
            r.send("rewind", stamp).await;
            assert_eq!(c.send("inspect", inspect).await["lastActiveAt"], old);
            let offer = c.watch(&id).await;
            let mut answer = Socket::stamp(&offer);
            answer["proposal"] = offer["rewind"]["proposal"].clone();
            answer["agree"] = true.into();
            c.send("answer", answer).await;
            assert_renewal(&mut v, &mut c, &alias, &room, &id, old).await;
        })
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn expiry_closes_directory_previews_and_alias_chat_on_another_replica() {
    testdb::clustered(|mut db, left, right| {
        Box::pin(async move {
            let mut host = right.member("host").await.socket().await;
            let mut viewer = right.member("viewer").await.socket().await;
            viewer.empty_lobby().await;
            let room = host
                .send(
                    "room",
                    json!({
                        "format": "starter",
                        "side": "corp",
                        "private": true,
                        "spectators": true,
                        "publicSpectators": true
                    }),
                )
                .await;
            host.next(|f| f["rooms"][0]["id"] == room).await;
            viewer
                .send("inspect", json!({"room":room,"watch":true}))
                .await;
            let alias =
                viewer.next(|f| f["rooms"][0]["id"].is_string()).await["rooms"][0]["id"].clone();
            assert_ne!(alias, room);
            viewer
                .send("followSpectators", json!({"room":alias,"watch":true}))
                .await;
            let open = viewer.next(|f| f["spectatorRoom"]["id"] == alias).await;
            assert_eq!(open["spectatorRoom"], json!({"id":alias,"lines":[]}));
            host.clear_pending();
            viewer.clear_pending();
            age(&db, &room, None).await;
            let at = now();
            assert_eq!(sweep(&mut db, &left, at - DAY).await, json!([]));
            assert_eq!(sweep(&mut db, &left, at).await, json!([room]));
            host.next(|v| v["rooms"] == json!([])).await;
            viewer
                .next(|v| v["roomPreview"]["id"] == room && v["roomPreview"]["value"].is_null())
                .await;
            viewer
                .next(|v| v["spectatorRoom"]["id"] == alias && v["spectatorRoom"]["closed"] == true)
                .await;
            viewer
                .reject("join", json!({"room":room,"side":"runner"}), "unavailable")
                .await;
        })
    })
    .await;
}
