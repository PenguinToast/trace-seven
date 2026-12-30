use super::*;
use crate::native::{
    matches::{
        Identity, Input,
        opponent::{Choice as Step, Mode, Offer},
    },
    testdb::Socket,
};

const PACE: &str = "opponentSteps";
async fn changed(socket: &mut Socket, id: &str) -> Value {
    socket
        .next(|frame| {
            let s = &frame["snapshot"];
            s["brief"]["id"] == id && s["opponentSteps"] == "step"
        })
        .await["snapshot"]
        .take()
}
async fn receipt(db: &Client, id: &str) -> Value {
    let row = db
        .query_one("SELECT result FROM receipts WHERE id=$1", &[&id])
        .await
        .unwrap();
    serde_json::from_str(row.get(0)).unwrap()
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_same_revision_pace_notification_crosses_replicas_and_retries_check_the_session() {
    testdb::clustered(|db, left, right| async move {
        let player = left.member("learner").await;
        let other = right.resume(&player);
        let mut local = player.socket().await;
        let mut remote = other.socket().await;
        let s = start(&player, starter_corp()).await;
        let before = remote.send("watch", json!({"match":s.0})).await;
        let enabled = json!({"match":s.0,"enabled":true});
        let disabled = json!({"match":s.0,"enabled":false});
        let reply = local.request_id(PACE, enabled.clone(), "pace").await;
        assert!(reply["error"].is_null(), "{reply}");
        assert_eq!(reply.get("value"), Some(&Value::Null));
        for snap in [
            changed(&mut local, &s.0).await,
            changed(&mut remote, &s.0).await,
        ] {
            assert_eq!(snap["brief"], before["brief"]);
            assert_eq!(snap["view"], before["view"]);
        }
        let stranger = right.member("stranger").await;
        stranger
            .reject(PACE, enabled.clone(), "Table unavailable")
            .await;
        player
            .reject(
                PACE,
                json!({"match":s.0,"enabled":"true"}),
                "Invalid request",
            )
            .await;
        other.send(PACE, disabled.clone()).await;
        let reconnect = right.resume(&player);
        assert_eq!(
            reconnect
                .request(PACE, enabled.clone(), "pace")
                .await
                .unwrap(),
            Value::Null
        );
        reconnect
            .reject_id(PACE, disabled, "pace", "Request ID already used")
            .await;
        reconnect
            .reject(
                PACE,
                json!({"match":s.0,"enabled":true,"connectionId":"old"}),
                "confirm the previous request",
            )
            .await;
        assert_eq!(s.watch(&reconnect).await[PACE], "auto");
        assert_eq!(
            receipt(&db, "pace").await,
            json!({"id":"pace","value":null,"native":true})
        );
        let guest = left.guest("guest");
        let resumed = right.resume(&guest);
        let solo = start(&guest, starter_corp()).await;
        let enable = json!({"match":solo.0,"enabled":true});
        guest
            .request(PACE, enable.clone(), "guest-pace")
            .await
            .unwrap();
        assert_eq!(
            resumed
                .request(PACE, enable.clone(), "guest-pace")
                .await
                .unwrap(),
            Value::Null
        );
        assert_eq!(receipt(&db, "guest-pace").await["guestMatch"], solo.0);
        db.execute(
            "UPDATE native_matches SET data=jsonb_set(data,'{guestExpiresAt}','1') WHERE id=$1",
            &[&solo.0],
        )
        .await
        .unwrap();
        resumed
            .reject_id(PACE, enable, "guest-pace", "Table unavailable")
            .await;
    })
    .await;
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_lesson_pauses_once_per_visible_play_and_next_cannot_cross_a_rewind() {
    testdb::replicas(|_, left, right| async move {
        let p = left.peer("learner").await;
        let s = start(
            &p,
            json!({"side":"runner","runId":"lessons","lesson":"runnerIntro","level":0,"opponentSteps":true}),
        )
        .await;
        let opening = settle(&s, &p).await;
        assert_eq!(opening[PACE], "step");
        assert!(opening.get("opponentPaceOpening").is_none());
        assert_eq!(opening["instruction"]["number"], 1);
        s.act(&p, "keep").await;
        let install = settle(&s, &p).await;
        assert_eq!(install[PACE], "paused");
        assert_eq!(install["view"]["corp"]["clicks"], 2);
        let at = install["step"].as_i64().unwrap();
        assert!(at > 0);
        assert_eq!(install["opponentMoveFrom"], at - 1);
        assert!(install.get("instruction").is_none());
        assert!(!install["lessonWatch"].is_null());
        let hq = install["view"]["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == "hq")
            .unwrap();
        assert!(hq["ice"][0].is_object() && hq["ice"][0].get("id").is_none());
        let args = s.stamp(&install, json!({}));
        let other = left.peer("outsider").await;
        assert!(
            other
                .request("opponentNext", args.clone(), "notowner")
                .await
                .is_err()
        );
        let p = right.resume(&p);
        assert_eq!(
            settle(&s, &p).await["opponentMoveFrom"],
            install["opponentMoveFrom"]
        );
        let (first, second) = tokio::join!(
            p.request("opponentNext", args.clone(), "next1"),
            p.request("opponentNext", args.clone(), "next2")
        );
        assert_ne!(first.is_ok(), second.is_ok(), "{first:?} {second:?}");
        let draw = settle(&s, &p).await;
        assert_eq!(draw[PACE], "paused");
        assert!(draw.get("lessonWatch").is_none());
        assert_eq!(draw["view"]["corp"]["clicks"], 1);
        let cards = |v: &Value| v["view"]["corp"]["hand"].as_array().unwrap().len();
        assert_eq!(cards(&draw), cards(&install) + 1);
        p.send("opponentNext", s.stamp(&draw, json!({}))).await;
        let credit = settle(&s, &p).await;
        assert_eq!(credit[PACE], "paused");
        assert!(credit.get("lessonWatch").is_none());
        assert_eq!(
            credit["view"]["corp"]["credits"],
            draw["view"]["corp"]["credits"].as_i64().unwrap() + 1
        );
        p.send("opponentNext", s.stamp(&credit, json!({}))).await;
        let handoff = settle(&s, &p).await;
        assert_eq!(handoff[PACE], "step");
        assert_eq!(handoff["instruction"]["number"], 2);
        assert_eq!(cards(&handoff), 5);
        rewind(&s, &p, &opening["step"]).await;
        s.act(&p, "keep").await;
        assert_eq!(settle(&s, &p).await[PACE], "paused");
        p.reject("opponentNext", args, "board changed").await;
        p.send(PACE, json!({"match":s.0,"enabled":false})).await;
        assert_eq!(settle(&s, &p).await[PACE], "auto");
    })
    .await;
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn explicit_pace_survives_practice_and_campaign_rematches_and_the_heist_opening() {
    testdb::replicas(|_, node, _| async move {
        let p = node.peer("player").await;
        let s = start(&p, starter_corp()).await;
        assert_eq!(s.watch(&p).await[PACE], "auto");
        p.send(PACE, json!({"match":s.0,"enabled":true})).await;
        assert_eq!(s.watch(&p).await[PACE], "step");
        s.act(&p, "concede").await;
        let retry = |s: &Session| {
            let id = s.0.clone();
            let p = &p;
            async move {
                let replay = p.send("rematch", json!({"match":id,"opponentSteps":true})).await;
                let s = Session(replay.as_str().unwrap().into());
                assert_eq!(s.watch(p).await[PACE], "step");
            }
        };
        retry(&s).await;
        let story = start(&p, json!({"chapter":4,"side":"corp","level":0,"opponentSteps":true})).await;
        let first = settle(&story, &p).await;
        assert_eq!(first[PACE], "step");
        assert_eq!(first["opponentPaceOpening"], true);
        assert_eq!(first["brief"]["chapter"], 4);
        assert!(first.get("opponentDecklist").is_none());
        p.send(PACE, json!({"match":story.0,"enabled":false})).await;
        assert_eq!(story.watch(&p).await[PACE], "auto");
        story.act(&p, "concede").await;
        retry(&story).await;
        let raid = start(
            &p,
            json!({"heist":{"edition":trace7_heist::EDITION,"signature":"docklands_pass","security":1,"job":"warehouse","attempt":1},"opponentSteps":true}),
        )
        .await;
        let h = raid.watch(&p).await;
        assert_eq!(h[PACE], "step");
        assert_eq!(h["opponentPaceOpening"], true);
        assert_eq!(h["view"]["runner"]["hand"][0]["id"], "docklands_pass");
        assert_eq!(h["view"]["phase"], "mulligan");
        assert!(h.get("opponentDecklist").is_none());
    })
    .await;
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn reopening_a_stepped_puzzle_preserves_the_pending_script_and_its_pace() {
    testdb::replicas(|_, node, _| async move {
        let p = node.peer("solver").await;
        let s = start(&p, json!({"puzzle":"branch-office","opponentSteps":true})).await;
        assert_eq!(s.watch(&p).await["opponentPaceOpening"], true);
        s.act(&p, "credit").await;
        assert!(s.watch(&p).await.get("opponentPaceOpening").is_none());
        s.act(&p, "end-turn").await;
        let first = settle(&s, &p).await;
        assert_eq!(first[PACE], "paused");
        assert!(first.get("opponentPaceOpening").is_none());
        let corp = &first["view"]["corp"];
        assert_eq!(corp["other"][0]["id"], "napd_cordon");
        assert_eq!(corp["clicks"], 2);
        assert!(
            corp["hand"]
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c.get("id").is_none())
        );
        let again = start(&p, json!({"puzzle":"branch-office","opponentSteps":false})).await;
        assert_eq!(s.0, again.0);
        assert_eq!(settle(&again, &p).await[PACE], "paused");
        p.send("opponentNext", s.stamp(&first, json!({}))).await;
        let next = settle(&s, &p).await;
        assert_eq!(next[PACE], "paused");
        let credits = corp["credits"].as_i64().unwrap();
        assert_eq!(next["view"]["corp"]["clicks"], 1);
        assert_eq!(next["view"]["corp"]["credits"], credits - 1);
        p.send(PACE, json!({"match":s.0,"enabled":false})).await;
        let turn = settle(&s, &p).await;
        assert_eq!(turn["view"]["decision"], "runner");
        assert_eq!(turn["view"]["corp"]["credits"], credits - 2);
        assert_eq!(
            turn["view"]["corp"]["other"][0]["id"],
            corp["other"][0]["id"]
        );
    })
    .await;
}

async fn practice(db: &mut Client, timing: Timing) -> Session {
    let game = crate::native::matches::fixed_game("bot-rewind", "starter");
    let mut seats = crate::native::matches::test_seats();
    seats["corp"]["owner"] = "AI".into();
    seats["corp"]["account"] = false.into();
    for side in [Side::Corp, Side::Runner] {
        seats[side.name()]["deck"] =
            opponent(&json!(format!("starter-{}", side.name())), side).unwrap();
    }
    let s = Session::insert(
        db,
        "bot-rewind",
        game,
        json!({"seats":seats,"level":1}),
        timing,
    )
    .await;
    let tx = db.transaction().await.unwrap();
    let mut m = Match::load(&tx, &s.0, "second", true).await.unwrap();
    let (mut game, mut point) = m.position(&tx, m.head).await.unwrap();
    for role in [Corp, Runner] {
        let i = game
            .menu(role)
            .iter()
            .position(|a| a == &Action::Keep)
            .unwrap();
        let input = Input::pick(&game, role, i);
        point = m
            .advance(&tx, &mut game, &point, role, input)
            .await
            .unwrap();
    }
    m.persist(&tx).await.unwrap();
    tx.commit().await.unwrap();
    s
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn pause_next_can_follow_one_bot_play_but_cannot_repeat_or_retarget_a_move() {
    testdb::replicas(|mut db, left, right| async move {
        let p = left.peer("second").await;
        // A combined menu still offered the Runner a specific response.
        // A click that closed it cannot redirect that hold to the next one.
        let combined = practice(&mut db, Timing::smart()).await;
        let missed = combined.stamp(&combined.watch(&p).await, json!({"key":"hold"}));
        bot_play(&mut db, &combined, Action::Credit).await;
        p.reject("move", missed, "board changed").await;

        let mut timing = Timing::smart();
        timing.update(Corp, "stop/response/always").unwrap();
        let s = practice(&mut db, timing).await;
        let hold = s.stamp(&s.watch(&p).await, json!({"key":"hold"}));
        bot_play(&mut db, &s, Action::Continue).await;
        let current = s.watch(&p).await;
        let rev = current["brief"]["revision"].as_i64().unwrap();
        for (field, value) in [
            ("key", json!("windows")),
            ("key", json!("undo")),
            ("branch", json!(1)),
            ("revision", json!(rev - 2)),
        ] {
            let mut wrong = hold.clone();
            wrong[field] = value;
            p.reject("move", wrong, "board changed").await;
        }
        assert_eq!(
            p.request("move", hold.clone(), "pause").await.unwrap(),
            rev + 1
        );
        let resumed = right.resume(&p);
        assert_eq!(
            resumed
                .request("move", hold.clone(), "pause")
                .await
                .unwrap(),
            rev + 1
        );
        resumed.reject("move", hold, "board changed").await;
        resumed
            .reject(
                "move",
                s.stamp(&current, json!({"key":"hold"})),
                "board changed",
            )
            .await;
        let restored = s.watch(&resumed).await;
        assert_eq!(restored["brief"]["revision"], rev + 1);
        assert_eq!(restored["view"]["holding"], true);
        bot_play(&mut db, &s, Action::Credit).await;
        let cancel = s.stamp(&s.watch(&resumed).await, json!({"key":"hold"}));
        bot_play(&mut db, &s, Action::Continue).await;
        resumed.reject("move", cancel, "board changed").await;
        let stopped = s.watch(&resumed).await;
        assert_eq!(stopped["view"]["decision"], "runner");
        assert_eq!(stopped["view"]["holding"], false);
    })
    .await;
}

async fn bot_play(db: &mut Client, s: &Session, action: Action) {
    let tx = db.transaction().await.unwrap();
    let mut m = Match::load(&tx, &s.0, "second", true).await.unwrap();
    let (mut game, point) = m.position(&tx, m.head).await.unwrap();
    let i = game.menu(Corp).iter().position(|a| a == &action).unwrap();
    let input = Input::pick(&game, Corp, i);
    m.advance(&tx, &mut game, &point, Corp, input)
        .await
        .unwrap();
    m.persist(&tx).await.unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_a_finished_visible_play_pauses_and_nested_looks_keep_the_original_boundary() {
    testdb::replicas(|mut db, node, _| async move {
        let _p = node.peer("second").await;
        let s = practice(&mut db, Timing::smart()).await;
        let tx = db.transaction().await.unwrap();
        let mut m = Match::load(&tx, &s.0, "second", true).await.unwrap();
        let (_, mut prior) = m.position(&tx, m.head).await.unwrap();
        let (_, mut next) = m.position(&tx, m.head).await.unwrap();
        m.settings.insert(PACE.into(), true.into());
        let look = json!({"kind":"look","side":"corp","deck":"corp","ids":["hedge_fund"],"at":1});
        let paid = json!({"kind":"effect","type":"payment","at":2});
        let from = m.head + 1;
        for (phase, decision, event, pause) in [
            ("action", "corp", Some(&look), None),
            ("choice", "corp", Some(&paid), None),
            ("choice", "corp", Some(&look), None),
            ("action", "corp", None, Some(from)),
            ("choice", "corp", Some(&paid), None),
            ("choice", "runner", None, None),
        ] {
            next.parent = m.head;
            for side in [Corp, Runner] {
                let view = &mut next.views[side as usize];
                view["decision"] = decision.into();
                view["phase"] = phase.into();
                let visible = event.filter(|e| e["kind"] != "look" || e["side"] == side.name());
                view["events"] = json!(visible.into_iter().collect::<Vec<_>>());
            }
            m.revision += 1;
            m.pace(Corp, false, &prior, &next);
            m.head = m.revision;
            assert_eq!(m.paused_from(), pause);
            if let Some(start) = pause {
                assert_eq!(m.option("opponentMove")["from"], start);
                assert_eq!(m.option("opponentMove")["at"], m.revision);
            }
            std::mem::swap(&mut prior, &mut next);
        }
        assert!(m.settings.get("opponentMove").is_none());
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn changing_pace_during_unlocked_planning_invalidates_the_timer_and_the_next_action() {
    testdb::replicas(|mut db, node, _| async move {
        let p = node.peer("second").await;
        let s = practice(&mut db, Timing::smart()).await;
        bot_play(&mut db, &s, Action::Credit).await;
        let who = Identity::fixture("second".into(), Some("second".into()), None);
        let tx = db.transaction().await.unwrap();
        let saved = Match::load(&tx, &s.0, "second", false).await.unwrap();
        let rev = saved.revision;
        let timer = Offer::read(&tx, &who, &s.0, Some(rev), Mode::Timer)
            .await
            .unwrap()
            .unwrap();
        tx.commit().await.unwrap();
        p.send(PACE, json!({"match":s.0,"enabled":true})).await;
        let timer = timer.plan();
        let tx = db.transaction().await.unwrap();
        assert!(timer.apply(&tx, &who).await.unwrap().is_none());
        let paused = Match::load(&tx, &s.0, "second", false).await.unwrap();
        assert_eq!(paused.revision, rev);
        let (game, point) = paused.position(&tx, paused.head).await.unwrap();
        assert_eq!(paused.snapshot(&game, &point, Runner)[PACE], "paused");
        assert!(paused.snapshot(&game, &point, Corp).get(PACE).is_none());
        let pending = Offer::read(&tx, &who, &s.0, Some(rev), Mode::Next)
            .await
            .unwrap()
            .unwrap();
        tx.commit().await.unwrap();
        let planned = pending.plan();
        p.send(PACE, json!({"match":s.0,"enabled":false})).await;
        let tx = db.transaction().await.unwrap();
        assert_eq!(
            Step::step(Some(planned), &tx, &who).await.err().as_deref(),
            Some(crate::native::matches::STALE)
        );
        let after = Match::load(&tx, &s.0, "second", false).await.unwrap();
        assert_eq!(after.revision, rev);
        let (_, restored) = after.position(&tx, after.head).await.unwrap();
        assert_eq!(point.memory, restored.memory);
    })
    .await;
}
