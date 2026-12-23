//! Deadlines are enforced at read/command time. The background worker only
//! retires the recording and keeps the historical result safe for each seat.
use super::*;
use crate::native::matches::DAY;
use crate::native::{
    rooms,
    testdb::{HOSTED, Peer, Socket},
};
use std::collections::HashSet;
use trace7_command::Side as Seat;
use trace7_heist::EDITION;

fn skirmish() -> Value {
    json!({"side":"corp","level":0,"deck":rooms::deck::opponent(&json!("starter-corp"),Seat::Corp).unwrap(),
        "enemy":"starter-runner"})
}

async fn saved(db: &Client, id: &Value) -> Value {
    db.query_one(
        "SELECT data FROM native_matches WHERE id=$1",
        &[&id.as_str().unwrap()],
    )
    .await
    .unwrap()
    .get(0)
}

async fn set(db: &Client, id: &Value, patch: Value) {
    assert_eq!(
        db.execute(
            "UPDATE native_matches SET data=data||$2 WHERE id=$1",
            &[&id.as_str().unwrap(), &patch]
        )
        .await
        .unwrap(),
        1
    );
}

async fn maintain_id(db: &mut Client, id: &Value, at: u64) {
    maintain_at(db, id.as_str().unwrap(), at).await.unwrap();
}

async fn page(p: &Peer, query: &str, status: i32) -> Value {
    p.send(
        "matchHistory",
        json!({"page":0,"query":query,"status":status}),
    )
    .await
}
fn list(rows: &Value) -> Vec<Value> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].clone())
        .collect()
}

async fn expired(p: &Peer) -> Vec<Value> {
    list(&page(p, "", 3).await["games"])
}

async fn games(db: &Client, p: &Peer) -> Value {
    rooms::lobby(db, &p.identity, &[], None).await.unwrap().0["games"].clone()
}
fn deadline(g: &Value, days: u64) -> u64 {
    let expected = g["lastActiveAt"].as_u64().unwrap() + days * DAY;
    assert_eq!(g["openExpiresAt"], expected);
    expected
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_moves_and_accepted_rewinds_renew_a_room_and_the_final_result_gets_replay_retention() {
    testdb::replicas(|db, left, right| {
        Box::pin(async move {
            let mut corp = left.member("North").await.socket().await;
            let mut runner = right.member("South").await.socket().await;
            let (_, id) = corp.deal(&mut runner, false).await;
            let first = deadline(&saved(&db, &id).await, 30);
            set(&db, &id, json!({"openExpiresAt":first-DAY})).await;
            corp.play(&id, "keep").await;
            let next = deadline(&saved(&db, &id).await, 30);
            assert!(next >= first);
            let mut command = Socket::stamp(&runner.watch(&id).await);
            command["key"] = "windows".into();
            runner.send("move", command.clone()).await;
            assert_eq!(saved(&db, &id).await["openExpiresAt"], next);
            command = Socket::stamp(&runner.watch(&id).await);
            command["to"] = 0.into();
            runner.send("rewind", command).await;
            assert_eq!(saved(&db, &id).await["openExpiresAt"], next);
            let board = corp.watch(&id).await;
            let mut answer = Socket::stamp(&board);
            answer["proposal"] = board["rewind"]["proposal"].clone();
            answer["agree"] = true.into();
            set(&db, &id, json!({"openExpiresAt":next-DAY})).await;
            corp.send("answer", answer).await;
            assert!(deadline(&saved(&db, &id).await, 30) >= next);
            corp.play(&id, "concede").await;
            let result = saved(&db, &id).await;
            assert!(result.get("openExpiresAt").is_none());
            assert_eq!(
                result["replayExpiresAt"],
                result["lastActiveAt"].as_u64().unwrap() + 90 * DAY
            );
            assert_eq!(result["winner"], "runner");
        })
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn missing_deadlines_get_exactly_one_window_and_lobby_history_and_retries_observe_expiry_before_sweeps()
 {
    testdb::replicas(|mut db, left, _| Box::pin(async move {
        let p = left.member("Alice").await;
        let guest = left.guest("guest");
        let lesson = p
            .send(
                "solo",
                json!({"side":"corp","level":0,"runId":"lessons","lesson":"corpIntro"}),
            )
            .await;
        let practice = p
            .send(
                "solo",
                json!({"side":"corp","level":0,"runId":"practice","chapter":4}),
            )
            .await;
        let puzzle = json!({"puzzle":"pocket-change"});
        let attempt = guest.send("solo", puzzle.clone()).await;
        let game = p.send("solo", skirmish()).await;
        let heist=p.send("solo",json!({"heist":{"edition":EDITION,"runner":"criminal","signature":"docklands_pass","security":1,"job":"warehouse","attempt":1}})).await;
        for id in [&lesson, &practice, &attempt] {
            deadline(&saved(&db, id).await, 7);
        }
        let anonymous = saved(&db, &attempt).await;
        assert_eq!(
            anonymous["guestExpiresAt"],
            anonymous["lastActiveAt"].as_u64().unwrap() + 30 * DAY
        );
        for id in [&game, &heist] {
            deadline(&saved(&db, id).await, 30);
        }
        let initial = now();
        for (id, days) in [(&lesson, 7), (&game, 30), (&heist, 30)] {
            db.execute("UPDATE native_matches SET data=jsonb_set(data-'openExpiresAt','{at}',to_jsonb($2::bigint)) WHERE id=$1",&[&id.as_str().unwrap(),&((initial-100*DAY) as i64)]).await.unwrap();
            maintain_id(&mut db, id, initial).await;
            maintain_id(&mut db, id, initial + DAY).await;
            assert_eq!(saved(&db, id).await["openExpiresAt"], initial + days * DAY);
        }
        let chapter = json!({"runId":"practice","chapter":4});
        assert_eq!(list(&page(&p, "", 1).await["games"]).len(), 4);
        assert_eq!(
            page(&p, "in progress", 0).await["counts"],
            json!([4, 4, 0, 0])
        );
        assert_eq!(list(&games(&db, &p).await).len(), 4);
        assert_eq!(
            p.send("chapterAttempt", chapter.clone()).await["id"],
            practice
        );
        assert_eq!(guest.send("solo", puzzle.clone()).await, attempt);
        let due = now();
        for id in [&lesson, &practice, &attempt] {
            set(&db, id, json!({"openExpiresAt":due})).await;
        }
        let expected = HashSet::from([game.clone(), heist.clone()]);
        for all in [page(&p, "", 1).await["games"].clone(), games(&db, &p).await] {
            assert_eq!(list(&all).into_iter().collect::<HashSet<_>>(), expected);
        }
        assert!(p.send("chapterAttempt", chapter).await.is_null());
        for (owner, id) in [(&p, &lesson), (&p, &practice), (&guest, &attempt)] {
            owner.reject("watch", json!({"match":id}), "expired").await;
        }
        let retained = [practice.clone(), lesson.clone()];
        assert_eq!(expired(&p).await, retained);
        assert_eq!(
            page(&p, "in progress", 0).await["counts"],
            json!([2, 2, 0, 0])
        );
        let history = page(&p, "expired", 0).await;
        assert_eq!(history["counts"], json!([2, 0, 0, 2]));
        assert!(
            history["games"]
                .as_array()
                .unwrap()
                .iter()
                .all(|g| g["openExpired"] == true && g.get("winner").is_none())
        );
        for id in [&lesson, &practice, &attempt] {
            maintain_id(&mut db, id, due).await;
        }
        assert_eq!(expired(&p).await, retained);
        assert_eq!(expired(&guest).await, std::slice::from_ref(&attempt));
        assert_ne!(guest.send("solo", puzzle).await, attempt);
        let end = now();
        for id in [&game, &heist] {
            set(&db, id, json!({"openExpiresAt":end})).await;
        }
        set(&db, &attempt, json!({"guestExpiresAt":end})).await;
        assert!(!expired(&guest).await.contains(&attempt));
        assert!(list(&page(&p, "", 1).await["games"]).is_empty());
        let home = games(&db, &p).await;
        assert!(
            home.as_array()
                .unwrap()
                .iter()
                .any(|g| g["id"] == heist && g["heistAbandoned"] == true)
        );
        for id in [&attempt, &game, &heist] {
            maintain_id(&mut db, id, end).await;
        }
        assert!(
            db.query(
                "SELECT 1 FROM native_matches WHERE id=$1",
                &[&attempt.as_str().unwrap()]
            )
            .await
            .unwrap()
            .is_empty()
        );
        assert_eq!(
            expired(&p).await.into_iter().collect::<HashSet<_>>(),
            HashSet::from([lesson, practice, game, heist])
        );
    })).await
}

async fn stats(p: &Peer) -> Value {
    let mut result = p
        .send("puzzleStats", json!({"puzzles":["pocket-change"]}))
        .await["pocket-change"]
        .clone();
    result.as_object_mut().unwrap().remove("comments");
    result
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn expired_unsolved_puzzle_records_history_without_reusing_the_attempt_or_changing_public_totals()
 {
    testdb::replicas(|mut db, left, _| {
        Box::pin(async move {
            let p = left.member("Solver").await;
            let request = json!({"puzzle":"pocket-change"});
            let id = p.send("solo", request.clone()).await;
            let mut socket = p.socket().await;
            socket.play(&id, "credit").await;
            socket.play(&id, "undo").await;
            let before = stats(&p).await;
            assert_eq!(
                before,
                json!({"players":1,"solvers":0,"rewinds":1,"restarts":0})
            );
            let end = now();
            set(&db, &id, json!({"openExpiresAt":end})).await;
            maintain_id(&mut db, &id, end).await;
            let history = page(&p, "", 3).await;
            assert_eq!(history["counts"], json!([1, 0, 0, 1]));
            assert_eq!(history["games"][0]["id"], id);
            assert_ne!(history["games"][0]["solved"], true);
            assert_eq!(p.send("openMatches", json!({})).await, json!([]));
            assert_ne!(p.send("solo", request).await, id);
            assert_eq!(stats(&p).await, before);
        })
    })
    .await
}

async fn table(c: &Peer, r: &Peer) -> Value {
    let room = c
        .send(
            "room",
            json!({"side":"corp","format":"starter","private":true}),
        )
        .await;
    r.send("join", json!({"room":room,"side":"runner"})).await;
    c.send("ready", ready(&room)).await;
    room
}
fn ready(room: &Value) -> Value {
    json!({"room":room,"ready":true})
}

async fn fill(db: &Client, p: &Peer) {
    let id = p.send("solo", skirmish()).await;
    db.execute(
        "INSERT INTO native_matches(id,data,owners,updated)
       SELECT id||'-'||n,jsonb_set(data,'{id}',to_jsonb(id||'-'||n)),owners,updated
       FROM native_matches CROSS JOIN generate_series(1,14) n WHERE id=$1",
        &[&id.as_str().unwrap()],
    )
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_sixteen_game_limit_releases_each_seat_before_archival_and_strips_both_deck_lists() {
    testdb::replicas(|mut db, left, right| {
        HOSTED.scope(
            true,
            Box::pin(async move {
                let c = left.member("Alice").await;
                let r = right.member("Rook").await;
                let first = table(&c, &r).await;
                r.send("ready", ready(&first)).await;
                let id = c.send("inspect", json!({"room":first})).await["match"].clone();
                let watch = json!({"match":id});
                let snap = c.send("watch", watch.clone()).await;
                fill(&db, &c).await;
                assert_eq!(list(&c.send("openMatches", json!({})).await).len(), 16);
                assert_eq!(
                    list(&r.send("openMatches", json!({})).await),
                    std::slice::from_ref(&id)
                );
                let room = table(&c, &r).await;
                r.reject("ready", ready(&room), "opponent has 16").await;
                fill(&db, &r).await;
                r.reject("ready", ready(&room), "You have 16").await;
                let end = now();
                set(&db, &id, json!({"openExpiresAt":end})).await;
                let directory = rooms::lobby(&db, &c.identity, &[], None).await.unwrap().0;
                assert!(!list(&directory["rooms"]).contains(&first));
                let mut concede = Socket::stamp(&snap);
                concede["key"] = "concede".into();
                c.reject("move", concede, "expired").await;
                r.reject("watch", watch.clone(), "expired").await;
                left.member("Other")
                    .await
                    .reject("watch", watch.clone(), "Table unavailable")
                    .await;
                assert_eq!(list(&c.send("openMatches", json!({})).await).len(), 15);
                c.reject("history", Socket::stamp(&snap), "expired").await;
                r.send("ready", ready(&room)).await;
                let current = c.send("inspect", json!({"room":room})).await["match"].clone();
                assert!(current.is_string());
                assert_eq!(saved(&db, &id).await["id"], id);
                maintain_id(&mut db, &id, end).await;
                assert!(
                    db.query(
                        "SELECT 1 FROM native_rooms WHERE id=$1",
                        &[&first.as_str().unwrap()]
                    )
                    .await
                    .unwrap()
                    .is_empty()
                );
                assert!(
                    db.query(
                        "SELECT 1 FROM native_steps WHERE id=$1",
                        &[&id.as_str().unwrap()]
                    )
                    .await
                    .unwrap()
                    .is_empty()
                );
                let retained = saved(&db, &id).await;
                assert_eq!(retained["openExpiresAt"], end);
                assert!(retained.get("winner").is_none());
                assert_eq!(retained["replayExpired"], true);
                assert_eq!(retained["head"], -1);
                assert_eq!(retained["seed"], "");
                for (p, side) in [(&c, "corp"), (&r, "runner")] {
                    // Native retained seats carry only format and identity metadata.
                    assert!(retained["seats"][side]["deck"].get("cards").is_none());
                    let history = page(p, "", 3).await;
                    assert_eq!(history["counts"], json!([17, 16, 0, 1]));
                    assert_eq!(history["games"][0]["id"], id);
                    assert_eq!(history["games"][0]["side"], side);
                    assert_eq!(
                        history["games"][0]["identities"],
                        snap["brief"]["identities"]
                    );
                    p.reject("watch", watch.clone(), "expired").await;
                }
                assert_eq!(
                    r.send("inspect", json!({"room":room})).await["match"],
                    current
                );
            }),
        )
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn waiting_seats_can_concede_after_other_moves_and_votes_but_not_across_a_fork() {
    testdb::replicas(|_, left, right| {
        Box::pin(async move {
            let mut corp = left.member("Dealer").await.socket().await;
            let mut runner = right.member("Rook").await.socket().await;
            for waiting_corp in [false, true] {
                let (_, id) = corp.deal(&mut runner, false).await;
                let mut reviewed = Socket::stamp(&if waiting_corp {
                    corp.watch(&id).await
                } else {
                    runner.watch(&id).await
                });
                corp.play(&id, "keep").await;
                if waiting_corp {
                    let mut ask = Socket::stamp(&runner.watch(&id).await);
                    ask["to"] = 0.into();
                    runner.send("rewind", ask).await;
                } else {
                    runner.play(&id, "keep").await;
                    corp.play(&id, "credit").await;
                    corp.play(&id, "undo").await;
                    reviewed["key"] = "concede".into();
                    runner.reject("move", reviewed, "board changed").await;
                    reviewed = Socket::stamp(&runner.watch(&id).await);
                    corp.play(&id, "credit").await;
                }
                let waiting = if waiting_corp { &mut corp } else { &mut runner };
                let current = waiting.watch(&id).await;
                let winner = if waiting_corp { "runner" } else { "corp" };
                let revision = current["brief"]["revision"].as_i64().unwrap();
                assert_eq!(current["view"]["decision"], winner);
                assert_eq!(current["rewind"].is_object(), waiting_corp);
                assert!(revision > reviewed["revision"].as_i64().unwrap());
                reviewed["key"] = "undo".into();
                waiting
                    .reject("move", reviewed.clone(), "board changed")
                    .await;
                reviewed["key"] = "concede".into();
                let mut future = reviewed.clone();
                future["revision"] = (revision + 1).into();
                waiting.reject("move", future, "board changed").await;
                waiting.send("move", reviewed.clone()).await;
                waiting.reject("move", reviewed, "match is over").await;
                for p in [&mut corp, &mut runner] {
                    let done = p.watch(&id).await;
                    assert_eq!(done["brief"]["revision"], revision + 1);
                    assert_eq!(done["brief"]["winner"], winner);
                    assert_eq!(done["brief"]["winCondition"], "concession");
                    assert!(done.get("rewind").is_none());
                    assert_eq!(p.send("openMatches", json!({})).await, json!([]));
                }
            }
        })
    })
    .await
}
