//! tests/server/puzzles.test.ts. Exercise real browser command paths on
//! independent nodes. Nothing in this fixture replays a solution for the bot.
use super::session::*;
use crate::native::matches;
use sha2::{Digest, Sha256};

async fn stats(peer: &Peer, puzzle: &str) -> Value {
    let mut row = peer.send("puzzleStats", json!({"puzzles":[puzzle]})).await[puzzle].take();
    row.as_object_mut().unwrap().remove("comments");
    row
}
fn counts(players: u64, solvers: u64, rewinds: u64, restarts: u64) -> Value {
    json!({"players":players,"solvers":solvers,"rewinds":rewinds,"restarts":restarts})
}
fn recap_stats(tape: &Value, winner: &str, agendas: usize, credits: usize) {
    let steps = tape["steps"].as_array().unwrap();
    assert_eq!(steps.last().unwrap()["board"]["winner"], winner);
    let scored = steps
        .iter()
        .filter_map(|s| s["board"]["events"].as_array())
        .flatten()
        .filter(|e| e["side"] == "corp" && e["kind"] == "score")
        .count();
    assert_eq!(scored, agendas);
    assert_eq!(
        steps
            .iter()
            .filter(|s| s["move"]["actor"] == "corp" && s["move"]["kind"] == "credit")
            .count(),
        credits
    );
    assert_eq!(tape["opponentClicks"]["basicCredit"], 0);
}

async fn open(peer: &Peer) -> Value {
    peer.send("solo", json!({"puzzle":OFFICIAL})).await
}
fn request(state: &Value, to: i32, restart: bool) -> Value {
    let mut params = stamp(state);
    params["to"] = to.into();
    if restart {
        params["restart"] = true.into();
    }
    params
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn solving_on_one_branch_keeps_the_achievement_but_not_the_totals_on_retry() {
    replicas(async |mut db, left, right| {
        let player = left.peer("a").await;
        let other = right.peer("b").await;
        player
            .reject("solo", json!({"puzzle":"unknown"}), "Unknown puzzle")
            .await;
        let id = player
            .send(
                "solo",
                json!({"puzzle":OFFICIAL,"level":0,"side":"runner","deck":{},"solved":true}),
            )
            .await;
        let opening = watch(&player, &id).await;
        assert_eq!(stats(&player, OFFICIAL).await, counts(0, 0, 0, 0));
        assert_eq!(opening["brief"]["side"], "corp");
        assert!(opening.get("opponentDecklist").is_none());
        assert_eq!(opening["brief"]["level"], 2);
        assert_ne!(opening["brief"]["solved"], true);
        assert_eq!(opening["undo"], false);
        for op in ["watch", "puzzleSolution"] {
            other
                .reject(op, json!({"match":id}), "Table unavailable")
                .await;
        }
        for design in ["petty_cash", "nanomanagement", "project_ingatan"] {
            let state = watch(&player, &id).await;
            let action = state["view"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| {
                    a["kind"] == "play"
                        && a["id"] == design
                        && (design != "petty_cash" || a["dynamic"] == "discard-action")
                })
                .unwrap_or_else(|| panic!("missing {design} in {}", state["view"]["actions"]));
            let mut fields = stamp(&state);
            fields["key"] = action["key"].clone();
            player.send("move", fields).await;
        }
        let midway = watch(&player, &id).await;
        let tape = player
            .send(
                "puzzleSolution",
                json!({"match":id,"puzzle":"seed-money","perspective":"omni","formatVersion":1}),
            )
            .await;
        assert_eq!(tape["perspective"], "corp");
        demo_opening(&tape["views"][0], &opening["view"]);
        assert_eq!(
            tape["views"].as_array().unwrap().last().unwrap()["winner"],
            "corp"
        );
        let after = watch(&player, &id).await;
        assert_eq!(after["view"], midway["view"]);
        assert_eq!(after["brief"]["revision"], midway["brief"]["revision"]);
        assert!(after["brief"].get("puzzleSolvedAt").is_none());
        assert_ne!(after["brief"]["solved"], true);
        assert_eq!(stats(&player, OFFICIAL).await, counts(1, 0, 0, 0));
        for _ in 0..3 {
            play(&player, &id, "advance").await;
        }
        play(&player, &id, "score").await;
        let solved = watch(&player, &id).await;
        assert_eq!(solved["brief"]["winner"], "corp");
        assert_eq!(solved["brief"]["solved"], true);
        assert!(solved["brief"]["puzzleSolvedAt"].is_number());
        assert_eq!(solved["undo"], true);
        let recap = json!({"match":id,"perspective":"corp","formatVersion":3,"stats":true});
        let solved_request = json!({"match":id,"branch":solved["brief"]["branch"]});
        other
            .reject("replay", recap.clone(), "Table unavailable")
            .await;
        other
            .reject("matchTotals", solved_request.clone(), "Table unavailable")
            .await;
        let playback = player.send("replay", recap.clone()).await;
        recap_stats(&playback, "corp", 1, 0);
        let totals = player.send("matchTotals", solved_request.clone()).await;
        assert_eq!(totals["corp"]["agendas"], 1);
        assert_eq!(solved["brief"]["totals"]["corp"]["agendas"], 1);
        assert_eq!(totals["runner"]["basicCredit"], 0);
        player.send("rewind", request(&solved, 0, false)).await;
        assert_eq!(stats(&player, OFFICIAL).await, counts(1, 1, 1, 0));
        player
            .reject("replay", recap.clone(), "Complete the match")
            .await;
        let mut stale = stamp(&solved);
        stale["key"] = "undo".into();
        player.reject("move", stale, "board changed").await;
        let reset = watch(&player, &id).await;
        fresh_offer(&reset["view"], &opening["view"]);
        assert!(reset["brief"].get("winner").is_none());
        assert!(reset["brief"].get("totals").is_none());
        play(&player, &id, "credit").await;

        matches::Match::forget_cached_heads(id.as_str().unwrap());
        let player = right.resume(&player);
        assert_eq!(open(&player).await, id);
        let resumed = watch(&player, &id).await;
        assert_eq!(
            resumed["view"]["corp"]["credits"],
            opening["view"]["corp"]["credits"].as_u64().unwrap() + 1
        );
        assert_eq!(resumed["brief"]["solved"], true);
        assert_eq!(
            resumed["brief"]["puzzleSolvedAt"],
            solved["brief"]["puzzleSolvedAt"]
        );
        assert!(
            matches::lobby(&db, "a")
                .await
                .unwrap()
                .iter()
                .any(|game| game["puzzle"] == OFFICIAL && game["solved"] == true)
        );
        play(&player, &id, "concede").await;
        let lost = player.send("replay", recap).await;
        recap_stats(&lost, "runner", 0, 1);
        let result = &watch(&player, &id).await["brief"];
        assert_eq!(result["totalsPending"], true);
        player
            .reject("matchTotals", solved_request, "replay changed")
            .await;
        // Simulate a slow reader which captured the winning branch before
        // the rewind, but finishes after the new branch has ended.
        matches::retention::backfill_totals(
            &db,
            id.as_str().unwrap(),
            solved["brief"]["branch"].as_i64().unwrap() as i32,
            &totals,
        )
        .await
        .unwrap();
        assert!(saved(&db, &id).await.get("scorecard").is_none());
        let totals = player
            .send("matchTotals", json!({"match":id,"branch":result["branch"]}))
            .await;
        assert_eq!(totals["corp"]["agendas"], 0);
        assert_eq!(totals["corp"]["basicCredit"], 1);
        assert_eq!(watch(&player, &id).await["brief"]["totals"], totals);
        deadline(&mut db, &id, "replayExpiresAt").await;
        let kept = saved(&db, &id).await;
        assert_eq!(kept["solved"], true);
        assert_eq!(kept["scorecard"]["totals"]["corp"]["agendas"], 0);
        assert_eq!(kept["scorecard"]["totals"]["corp"]["basicCredit"], 1);
        let retry = open(&player).await;
        assert_ne!(retry, id);
        fresh_offer(&watch(&player, &retry).await["view"], &opening["view"]);
        assert_eq!(open(&player).await, retry);
        play(&player, &retry, "credit").await;
        let restart = request(&watch(&player, &retry).await, 0, true);
        for _ in 0..2 {
            player
                .request("rewind", restart.clone(), "restart-puzzle")
                .await
                .unwrap();
        }
        play(&player, &retry, "credit").await;
        play(&player, &retry, "undo").await;
        assert_eq!(stats(&player, OFFICIAL).await, counts(1, 1, 2, 1));
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn expiry_after_undo_frees_the_attempt_but_preserves_the_solve() {
    replicas(async |mut db, left, _| {
        let p = left.peer("Solver").await;
        let id = open(&p).await;
        solve(&p, &id, &definition(&db, OFFICIAL).await).await;
        play(&p, &id, "undo").await;
        let m = saved(&db, &id).await;
        assert_eq!(m["solved"], true);
        assert!(m["winner"].is_null());
        assert!(m["puzzleSolvedAt"].is_number());
        deadline(&mut db, &id, "openExpiresAt").await;
        assert!(
            db.query(
                "SELECT id FROM native_steps WHERE id=$1",
                &[&id.as_str().unwrap()]
            )
            .await
            .unwrap()
            .is_empty()
        );
        assert_eq!(p.send("openMatches", json!({})).await, json!([]));
        let history = p
            .send("matchHistory", json!({"query":"","status":0,"page":0}))
            .await;
        let kept = history["games"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id)
            .unwrap();
        assert_eq!(kept["solved"], true);
        assert_eq!(kept["puzzleSolvedAt"], m["puzzleSolvedAt"]);
        assert_ne!(open(&p).await, id);
        assert_eq!(stats(&p, OFFICIAL).await["solvers"], 1);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn restart_after_the_rewind_deadline_retains_the_original_recording() {
    replicas(async |db, left, _| {
        let p = left.peer("Solver").await;
        let id = open(&p).await;
        let solved = solve(&p, &id, &definition(&db, OFFICIAL).await).await;
        let restart = json!({"puzzle":OFFICIAL,"restartPuzzle":id});
        assert_eq!(p.send("solo", restart.clone()).await, id);
        db.execute(
            "UPDATE native_matches SET data=jsonb_set(data,'{reopenExpiresAt}','1') WHERE id=$1",
            &[&id.as_str().unwrap()],
        )
        .await
        .unwrap();
        assert_eq!(watch(&p, &id).await["undo"], false);
        let mut undo = stamp(&solved);
        undo["key"] = "undo".into();
        p.reject("move", undo, "30 minutes").await;
        p.reject("rewind", request(&solved, 0, true), "30 minutes")
            .await;
        assert_eq!(open(&p).await, id);
        let retry = p.send("solo", restart.clone()).await;
        assert_ne!(retry, id);
        assert_eq!(p.send("solo", restart).await, retry);
        assert_eq!(open(&p).await, retry);
        assert!(watch(&p, &retry).await["brief"]["winner"].is_null());
        assert_eq!(watch(&p, &id).await["brief"]["solved"], true);
        let tape = p
            .send(
                "replay",
                json!({"match":id,"perspective":"corp","formatVersion":1}),
            )
            .await;
        assert_eq!(
            tape["views"].as_array().unwrap().last().unwrap()["winner"],
            "corp"
        );
        assert_eq!(stats(&p, OFFICIAL).await["solvers"], 1);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn solver_undo_crosses_the_bots_rez_and_can_undo_a_defeat() {
    replicas(async |_db, left, _| {
        let p = left.peer("a").await;
        let id = p.send("solo", json!({"puzzle":"seed-money"})).await;
        let opening = watch(&p, &id).await;
        submit(
            &p,
            &opening,
            &json!({"kind":"run","server":"remote1","actor":"runner"}),
        )
        .await;
        until_solver(&p, &id, "runner").await;
        let previous = p.send("history", json!({"match":id})).await;
        assert_eq!(
            previous["history"].as_array().unwrap().last().unwrap()["side"],
            "corp"
        );
        play(&p, &id, "undo").await;
        fresh_offer(&watch(&p, &id).await["view"], &opening["view"]);
        play(&p, &id, "concede").await;
        let lost = watch(&p, &id).await;
        assert_ne!(lost["brief"]["solved"], true);
        assert_eq!(lost["brief"]["winner"], "corp");
        play(&p, &id, "undo").await;
        fresh_offer(&watch(&p, &id).await["view"], &opening["view"]);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn guest_stats_survive_deletion_replay_and_signup() {
    crate::native::testdb::kdf::replicas(async |mut db, left, right| {
        let browser = "2".repeat(64);
        let guest = left.guest(&format!("{:x}", Sha256::digest(&browser)));
        let viewer = right.guest("observer");
        let puzzle = "fresh-coat";
        let id = guest.send("solo", json!({"puzzle":puzzle})).await;
        play(&guest, &id, "credit").await;
        play(&guest, &id, "undo").await;
        assert_eq!(stats(&viewer, puzzle).await, counts(1, 0, 1, 0));
        let solution = definition(&db, puzzle).await;
        solve(&guest, &id, &solution).await;
        let solved = counts(1, 1, 1, 0);
        deadline(&mut db, &id, "guestExpiresAt").await;
        assert!(
            db.query(
                "SELECT id FROM native_matches WHERE id=$1",
                &[&id.as_str().unwrap()]
            )
            .await
            .unwrap()
            .is_empty()
        );
        assert_eq!(stats(&viewer, puzzle).await, solved);
        let retry = guest.send("solo", json!({"puzzle":puzzle})).await;
        solve(&guest, &retry, &solution).await;
        assert_eq!(stats(&viewer, puzzle).await, solved);
        let proof = "V".repeat(43);
        db.execute("INSERT INTO email_verifications(token,email,purpose,expires) VALUES($1,'user@example.org','verify',clock_timestamp()+interval '1 hour')",&[&format!("{:x}",Sha256::digest(&proof))]).await.unwrap();
        let origin = "http://localhost:4310";
        let req = serde_json::from_value(json!({"method":"POST","url":"/api/register",
                "headers":{"origin":origin,"content-type":"application/json"},
                "client":{"origin":origin,"network":"127.0.0.1","access":{"operation":"register"}}}))
        .unwrap();
        let body = json!({"username":"NewSolver","password":"Nights in New Angeles","token":browser,"emailToken":proof});
        let result = crate::native::account::http(&mut db, &req, body.to_string().as_bytes()).await;
        assert_eq!(result.status, 200, "{}", result.body);
        assert_eq!(stats(&viewer, puzzle).await, solved);
    })
    .await;
}
