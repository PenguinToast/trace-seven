//! Private click planning, including cancellation on an unanticipated
//! response, interrupted discard and resuming the same offer on a new node.
use super::*;
use tokio_postgres::Client;

async fn open(db: &mut Client, corp: &Peer, runner: &Peer, side: &str, tool: &str) -> Session {
    let s = placed(
        db,
        "plan-action",
        json!({"corp":{"credits":10},"servers":[{"id":"remote1","root":["nico_campaign"]}],"rig":[tool]}),
        |seats| {
            seats["runner"]["deck"]["cards"][tool] = 1.into();
        },
    )
    .await;
    s.act(corp, "keep").await;
    s.act(runner, "keep").await;
    if tool == "no_free_lunch" {
        s.act(corp, "continue").await;
        if side == "runner" {
            for kind in ["credit", "credit", "credit", "end-turn", "select"] {
                s.act(corp, kind).await;
            }
        }
        let (active, waiting) = if side == "corp" {
            (corp, runner)
        } else {
            (runner, corp)
        };
        for p in [waiting, active] {
            command(&s, p, "stop/response/always").await;
        }
    }
    s
}

fn next<'a>(snap: &'a Value, kind: &str) -> &'a Value {
    snap["view"]["nextActions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["kind"] == kind && (kind != "run" || a["server"] == "hq"))
        .unwrap_or_else(|| {
            panic!(
                "no {kind} queued on {} for {}: {} / {}",
                snap["view"]["phase"],
                snap["view"]["side"],
                snap["view"]["nextActions"],
                snap["view"]["actions"]
            )
        })
}
fn private(value: &Value) {
    let text = value.to_string();
    assert!(!text.contains("nextAction") && !text.contains("next/"));
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn either_side_can_queue_a_private_click_across_a_restart_but_never_a_rewind() {
    testdb::replicas(|mut db, left, right| async move {
        let corp = left.peer("first").await;
        let runner = left.peer("second").await;
        let viewer = left.peer("observer").await;
        for (side, active, waiting) in [("corp", &corp, &runner), ("runner", &runner, &corp)] {
            let s = open(&mut db, &corp, &runner, side, "no_free_lunch").await;
            let start = s.watch(active).await;
            let credit = next(&start, "credit");
            assert!(
                start["view"]["nextActions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|a| a["kind"] != "rez" && a["id"] != "no_free_lunch")
            );
            let key = credit["key"].as_str().unwrap();
            let plan = s.stamp(&start, json!({"key":key}));
            invalid(waiting, plan.clone()).await;
            invalid(active, s.stamp(&start, json!({"key":format!("{key}x")}))).await;
            invalid(
                active,
                s.stamp(
                    &start,
                    json!({"key":format!("discard/{key}"),"discards":["fake"]}),
                ),
            )
            .await;
            assert_eq!(revision(&s.watch(active).await), revision(&start));
            once(active, plan, revision(&start) + 1).await;
            let queued = s.watch(active).await;
            assert_eq!(&queued["view"]["nextAction"], credit);
            assert!(queued["view"].get("prepare").is_none());
            assert_eq!(
                queued["view"][side]["clicks"],
                start["view"][side]["clicks"]
            );
            for setting in ["funding", "stop/approach-server/always"] {
                command(&s, active, setting).await;
            }
            assert_eq!(&s.watch(active).await["view"]["nextAction"], credit);
            let other = s.watch(waiting).await;
            invalid(waiting, s.stamp(&other, json!({"key":"next/cancel"}))).await;
            private(&json!([
                other,
                s.history(active).await,
                s.history(waiting).await
            ]));
            for view in ["public", "corp", "runner", "omni"] {
                let board = viewer
                    .send(
                        "spectate",
                        json!({"match":s.0,"perspective":view,"fullKey":start["fullKey"]}),
                    )
                    .await;
                private(&board["view"]);
            }
            // The durable intent binds action and price. Neither a display
            // caption nor the current signed live button is stored.
            let record = solo::saved(&db, &s).await;
            let intent = &record["nextAction"];
            assert!(
                intent.is_object(),
                "{}",
                record
                    .as_object()
                    .unwrap()
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(",")
            );
            for field in ["label", "labelMessage", "action"] {
                assert!(intent.get(field).is_none());
            }
            assert_eq!(intent["key"], key);
            let a = right.resume(active);
            let b = right.resume(waiting);
            let restored = s.watch(&a).await;
            assert_eq!(&restored["view"]["nextAction"], credit);
            s.act(&b, "continue").await;
            let played = s.watch(&a).await;
            assert_eq!(revision(&played), revision(&start) + 3);
            assert_eq!(
                played["view"][side]["clicks"].as_i64().unwrap(),
                start["view"][side]["clicks"].as_i64().unwrap() - 1
            );
            assert_eq!(
                played["view"][side]["credits"].as_i64().unwrap(),
                start["view"][side]["credits"].as_i64().unwrap() + 1
            );
            assert!(played["view"].get("nextAction").is_none());
            invalid(&a, s.stamp(&played, json!({"key":key}))).await;
            for step in db
                .query("SELECT frame FROM native_steps WHERE id=$1", &[&s.0])
                .await
                .unwrap()
            {
                let frame: Vec<u8> = step.get(0);
                assert!(!frame.windows(key.len()).any(|w| w == key.as_bytes()));
            }
            b.send("rewind", s.stamp(&played, json!({"to":queued["step"]})))
                .await;
            let vote = s.watch(&a).await;
            a.send(
                "answer",
                s.stamp(
                    &vote,
                    json!({"proposal":vote["rewind"]["proposal"],"agree":true}),
                ),
            )
            .await;
            assert!(s.watch(&a).await["view"].get("nextAction").is_none());
            s.act(&b, "continue").await;
            assert_eq!(
                s.watch(&a).await["view"][side]["clicks"],
                start["view"][side]["clicks"]
            );
            s.act(&a, "concede").await;
            let tape = a
                .send("replay", json!({"match":s.0,"perspective":"omni"}))
                .await;
            private(&tape);
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_stale_discard_drops_the_plan_but_the_pass_still_closes_priority() {
    testdb::replicas(|mut db, left, _| async move {
        let a = left.peer("first").await;
        let b = left.peer("second").await;
        let s = open(&mut db, &a, &b, "corp", "no_free_lunch").await;
        for _ in 0..3 {
            s.act(&a, "continue").await;
            s.act(&b, "continue").await;
            s.act(&a, "credit").await;
        }
        let start = s.watch(&a).await;
        let end = next(&start, "end-turn");
        assert_eq!(end["discardCount"], 1);
        let hand = &start["view"]["corp"]["hand"];
        a.send(
            "move",
            s.stamp(
                &start,
                json!({"key":format!("discard/{}",end["key"].as_str().unwrap()),"discards":[hand[0]["uid"]]}),
            ),
        )
        .await;
        let mut record = solo::saved(&db, &s).await;
        assert_eq!(record["nextAction"]["plan"]["Discards"], json!([hand[0]["uid"]]));
        record["nextAction"]["plan"]["Discards"] = json!(["stale"]);
        solo::replace(&db, &s, &record).await;
        s.act(&b, "continue").await;
        let after = s.watch(&a).await;
        assert!(after["view"].get("nextAction").is_none());
        assert_eq!(after["view"]["phase"], "action");
        assert_eq!(&after["view"]["corp"]["hand"], hand);
        offer(&after, |a| a["kind"] == "end-turn");
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn cancelling_or_an_opposing_play_prevents_the_queued_run() {
    testdb::replicas(|mut db, left, _| async move {
        let a = left.peer("second").await;
        let b = left.peer("first").await;
        let s = open(&mut db, &b, &a, "runner", "no_free_lunch").await;
        for cancel in [true, false] {
            let start = s.watch(&a).await;
            command(&s, &a, next(&start, "run")["key"].as_str().unwrap()).await;
            let before = s.watch(&b).await;
            if cancel {
                command(&s, &a, "next/cancel").await;
                assert_eq!(s.watch(&b).await, before);
                s.act(&b, "continue").await;
            } else {
                s.act(&b, "rez").await;
            }
            let after = s.watch(&a).await;
            for key in ["nextAction", "run"] {
                assert!(after["view"].get(key).is_none());
            }
            assert_eq!(
                after["view"]["runner"]["clicks"],
                start["view"]["runner"]["clicks"]
            );
            if cancel {
                s.act(&a, "credit").await;
            }
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_prepared_draw_cancels_the_click_even_without_an_intervening_prompt() {
    testdb::replicas(|mut db, left, _| async move {
        let a = left.peer("first").await;
        let b = left.peer("second").await;
        let s = open(&mut db, &a, &b, "corp", "stoneship_chart_room").await;
        s.act(&a, "continue").await;
        let before = s.watch(&a).await;
        let waiting = s.watch(&b).await;
        let choice = waiting["view"]["prepare"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["id"] == "stoneship_chart_room")
            .unwrap();
        command(&s, &b, choice["key"].as_str().unwrap()).await;
        command(&s, &a, next(&before, "credit")["key"].as_str().unwrap()).await;
        let after = s.watch(&a).await;
        let hand = |state: &Value| state["view"]["runner"]["hand"].as_array().unwrap().len();
        assert_eq!(hand(&after), hand(&before) + 2);
        for field in ["clicks", "credits"] {
            assert_eq!(after["view"]["corp"][field], before["view"]["corp"][field]);
        }
        assert!(after["view"].get("nextAction").is_none());
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn kept_passes_are_private_and_independently_revocable_between_actions() {
    testdb::replicas(|mut db, left, _| async move {
        let a = left.peer("first").await;
        let b = left.peer("second").await;
        let s = open(&mut db, &a, &b, "corp", "self_modifying_code").await;
        for p in [&a, &b] {
            let start = s.watch(p).await;
            let pass = offer(&start, |a| a["keepTurnPass"] == true);
            let key = format!("keep-turn/{}", pass["key"].as_str().unwrap());
            invalid(
                p,
                s.stamp(&start, json!({"key":pass["key"],"keepTurnPass":true})),
            )
            .await;
            invalid(p, s.stamp(&start, json!({"key":key}))).await;
            p.send(
                "move",
                s.stamp(&start, json!({"key":key,"keepTurnPass":true})),
            )
            .await;
            assert_eq!(s.watch(p).await["view"]["turnPasses"], json!(["corp"]));
        }
        let live = s.watch(&a).await;
        let viewer = left.peer("observer").await;
        let board = viewer
            .send(
                "spectate",
                json!({"match":s.0,"perspective":"runner","fullKey":live["fullKey"]}),
            )
            .await;
        for term in ["turnPasses", "keepTurnPass"] {
            assert!(!board["view"].to_string().contains(term));
        }
        command(&s, &b, "forget-turn/corp").await;
        invalid(
            &b,
            s.stamp(&s.watch(&b).await, json!({"key":"forget-turn/corp"})),
        )
        .await;
        let after = s.watch(&a).await;
        assert_eq!(after["view"], live["view"]);
        assert!(s.watch(&b).await["view"].get("turnPasses").is_none());
        assert_eq!(after["view"]["turnPasses"], json!(["corp"]));
        command(&s, &a, "forget-turn/corp").await;
        assert_eq!(revision(&s.watch(&a).await), revision(&live));
        command(&s, &b, "funding").await;
        s.act(&a, "credit").await;
        for p in [&a, &b] {
            assert!(s.watch(p).await["view"].get("turnPasses").is_none());
        }
        assert_eq!(s.watch(&b).await["view"]["manualFunding"], true);
        s.act(&a, "concede").await;
        let tape = a
            .send("replay", json!({"match":s.0,"perspective":"corp"}))
            .await;
        for term in ["keepTurnPass", "turnPasses", "forget-turn/"] {
            assert!(!tape.to_string().contains(term));
        }
    })
    .await;
}
