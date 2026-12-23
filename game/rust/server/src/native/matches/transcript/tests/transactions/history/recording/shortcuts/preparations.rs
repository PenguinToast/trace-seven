//! Waiting-seat commands must not advance the public branch. Run the
//! wire commands on separate nodes, including retries after rollback.
use super::*;
use crate::native::matches::{Match, random};
use tokio_postgres::Client;

const SHIP: &str = "stoneship_chart_room";
const SHAPER: &str = "arissana_rocha_nahu_street_artist";
const TOLL: &str = "manegarm_skunkworks";
const CAMPAIGN: &str = "superconducting_hub";

enum Case {
    Draw,
    Rez,
    Toll,
}

async fn waiting(db: &mut Client, c: &Peer, r: &Peer, case: Case) -> Session {
    let toll = matches!(case, Case::Toll);
    let attacking = matches!(case, Case::Rez);
    let setup = if toll {
        json!({"servers":[{"id":"rd","root":[TOLL]},{"id":"remote1","root":["spin_doctor"]}]})
    } else {
        json!({"servers":[{"id":"remote1","ice":["tithe","tithe"],"root":[CAMPAIGN]}],
            "rig":[if attacking{"carmen"}else{SHIP}],"runner":{"hand":["unity"]}})
    };
    let table = placed(
        db,
        if toll {
            "private-toll"
        } else {
            "wire-approach"
        },
        setup,
        |seats| {
            for side in ["corp", "runner"] {
                seats[side]["deck"]["format"] = "open".into();
            }
            seats["corp"]["deck"]["identity"] = "weyland_consortium_built_to_last".into();
            for name in [TOLL, "spin_doctor", CAMPAIGN, "tithe"] {
                seats["corp"]["deck"]["cards"][name] = 2.into();
            }
            if attacking {
                seats["runner"]["deck"]["identity"] = SHAPER.into();
            }
            for name in ["unity", "carmen", SHIP] {
                seats["runner"]["deck"]["cards"][name] = 1.into();
            }
        },
    )
    .await;
    table.act(c, "keep").await;
    table.act(r, "keep").await;
    if !attacking && !toll {
        return table;
    }
    if toll {
        pick(&table, c, |a| a["id"] == TOLL).await;
    }
    for kind in [
        "continue", "credit", "credit", "credit", "end-turn", "select",
    ] {
        table.act(c, kind).await;
    }
    if toll {
        command(&table, c, "stop/approach-server/always").await;
    }
    pick(&table, r, |a| {
        a["kind"] == "run" && a["server"] == if toll { "rd" } else { "remote1" }
    })
    .await;
    table.act(r, "continue").await;
    if attacking {
        table.act(c, "continue").await;
    }
    table
}

fn no_plan(v: &Value) {
    assert!(v.get("prepare").is_none() && v.get("prepared").is_none());
}

fn prep(state: &Value, filter: impl Fn(&Value) -> bool) -> &Value {
    state["view"]["prepare"]["actions"]
        .as_array()
        .and_then(|a| a.iter().find(|x| filter(x)))
        .unwrap_or_else(|| {
            panic!(
                "no offer at {} {}: {}",
                state["view"]["phase"], state["view"]["window"], state["view"]["prepare"]
            )
        })
}

fn stamp(s: &Session, state: &Value, action: &Value) -> Value {
    s.stamp(state, json!({"key":action["key"]}))
}

async fn projected(s: &Session, viewer: &Peer, snapshot: &Value, field: &str) {
    for seat in ["public", "corp", "runner", "omni"] {
        let a = viewer
            .send(
                "spectate",
                json!({"match":s.0,"perspective":seat,"fullKey":snapshot["fullKey"]}),
            )
            .await;
        no_plan(&a["view"]);
        assert!(a["view"].get(field).is_none(), "{seat} {field}");
    }
}

async fn replay(s: &Session, seat: &Peer, perspective: &str) -> Value {
    let tape = seat
        .send("replay", json!({"match":s.0,"perspective":perspective}))
        .await;
    for view in tape["views"].as_array().unwrap() {
        no_plan(view);
        assert_eq!(view["actions"], json!([]));
        for field in ["responses", "earlyChoice", "movementChoice"] {
            assert!(view.get(field).is_none(), "{perspective} {field}");
        }
    }
    assert!(!tape["decisions"].to_string().contains("prepare/"));
    tape
}

async fn restore_vote(s: &Session, c: &Peer, r: &Peer, from: &Value, to: Value) {
    r.send("rewind", s.stamp(from, json!({"to":to}))).await;
    let vote = s.watch(c).await;
    no_plan(&vote["view"]);
    no_plan(&s.watch(r).await["view"]);
    assert_eq!(vote["rewind"]["by"], "runner");
    if let Some(plan) = from["view"]["prepare"]["actions"]
        .as_array()
        .and_then(|all| all.iter().find(|a| a["kind"] == "ability"))
    {
        r.reject("move", stamp(s, &vote, plan), "rewind").await;
    }
    c.send(
        "answer",
        s.stamp(
            &vote,
            json!({"proposal":vote["rewind"]["proposal"],"agree":true}),
        ),
    )
    .await;
}

fn rezzed(state: &Value) -> Vec<Value> {
    state["view"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|server| server["ice"].as_array().unwrap())
        .filter(|card| card["rezzed"] == true)
        .map(|card| card["uid"].clone())
        .collect()
}

// preparedResponses:52
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn private_rez_survives_until_the_correct_ice_and_cannot_cross_a_fork() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let viewer = left.peer("viewer").await;
        let s = waiting(&mut db, &c, &r, Case::Rez).await;
        let before = s.watch(&c).await;
        let moving = s.watch(&r).await;
        let previous = s.history(&c).await;
        assert_eq!(before["view"]["prepare"]["when"], "continue");
        let rez = prep(&before, |a| a["kind"] == "rez");
        let plan = stamp(&s, &before, rez);
        invalid(&viewer, plan.clone()).await;
        invalid(&r, plan.clone()).await;
        for (field, value) in [
            ("branch", json!(plan["branch"].as_u64().unwrap() + 1)),
            ("key", json!(format!("{}x", plan["key"].as_str().unwrap()))),
            ("trashInstalled", json!([])),
        ] {
            let mut invalid_plan = plan.clone();
            invalid_plan[field] = value;
            invalid(&c, invalid_plan).await;
        }
        let response = c
            .dispatch("move", plan.clone(), &random::<18>().unwrap())
            .await
            .unwrap();
        assert_eq!(response.value, revision(&before));
        assert!(response.private);
        let [Notice::Seat(snapshot)] = &response.notifications[..] else {
            panic!("unexpected public update")
        };
        assert_eq!(snapshot.owner(), "first");
        let mut expected = before["view"].clone();
        expected["prepared"] = rez["key"].clone();
        let open = crate::native::peer::Destination::for_test;
        assert!(snapshot.for_peer(open(&r.identity)).is_none());
        let queued = &snapshot.for_peer(open(&c.identity)).unwrap()["snapshot"];
        assert_eq!(queued["view"], expected);
        assert_eq!(queued["undo"], before["undo"]);
        assert_eq!(s.history(&c).await, previous);
        assert_eq!(s.watch(&r).await["view"], moving["view"]);
        projected(&s, &viewer, &before, "prepared").await;
        let c = right.resume(&c);
        let r = right.resume(&r);
        assert_eq!(s.watch(&c).await["view"], expected);
        command(&s, &r, "funding").await;
        let changed = s.watch(&c).await;
        let same = prep(&changed, |a| a["card"] == rez["card"] && a["kind"] == "rez");
        assert_eq!(same["creditCost"], rez["creditCost"]);
        assert_eq!(changed["view"]["prepared"], same["key"]);
        {
            let tx = db.transaction().await.unwrap();
            let m = Match::load(&tx, &s.0, "first", false).await.unwrap();
            let (_, point) = m.position(&tx, m.head).await.unwrap();
            let durable = serde_json::to_value(point.timing).unwrap();
            assert!(durable[0]["prepared"]["play"]["Activate"].is_array());
            assert!(durable[1]["prepared"].is_null());
            assert!(!durable.to_string().contains("prepare/"));
            tx.commit().await.unwrap();
        }
        no_plan(&s.watch(&r).await["view"]);
        c.reject("move", plan, "board changed").await;
        s.act(&r, "continue").await;
        let approach = s.watch(&r).await;
        assert_eq!(approach["view"]["window"], "approach-ice");
        assert!(actions(&approach).iter().any(|a| a["id"] == SHAPER));
        let starting = before["view"]["corp"]["credits"].as_i64().unwrap();
        assert_eq!(approach["view"]["corp"]["credits"], starting);
        assert!(s.watch(&c).await["view"]["prepared"].is_string());
        let c = left.resume(&c);
        let r = left.resume(&r);
        s.act(&r, "continue").await;
        let paid = s.watch(&r).await;
        assert_eq!(revision(&paid), revision(&approach) + 1);
        assert_eq!(paid["view"]["corp"]["credits"], starting - 1);
        assert_eq!(rezzed(&paid), [rez["card"].clone()]);
        assert!(s.watch(&c).await["view"]["prepared"].is_null());
        assert_eq!(paid["undo"], false);
        r.reject("move", s.stamp(&paid, json!({"key":"undo"})), "locked")
            .await;
        restore_vote(&s, &c, &r, &paid, approach["step"].clone()).await;
        let restored = s.watch(&c).await;
        assert!(restored["view"]["prepare"].is_object());
        assert!(restored["view"]["prepared"].is_null());
        s.act(&r, "continue").await;
        let manual = s.watch(&c).await;
        assert_eq!(manual["view"]["corp"]["credits"], starting);
        assert!(
            actions(&manual)
                .iter()
                .any(|a| a["kind"] == "rez" && a["card"] == rez["card"])
        );
        s.act(&c, "concede").await;
        for perspective in ["corp", "runner", "omni"] {
            let tape = replay(&s, &c, perspective).await;
            assert_eq!(
                tape["views"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .rev()
                    .nth(1)
                    .unwrap()["corp"]["credits"],
                starting
            );
        }
    })
    .await;
}

fn grip(state: &Value) -> usize {
    state["view"]["runner"]["hand"].as_array().unwrap().len()
}

// preparedResponses:152
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_prepared_draw_is_an_atomic_hidden_information_boundary() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let s = waiting(&mut db, &c, &r, Case::Draw).await;
        let start = s.watch(&r).await;
        assert_eq!(start["view"]["prepare"]["window"], "start-window");
        let draw = prep(&start, |a| a["id"] == SHIP);
        let count = s.history(&r).await.len();
        r.send("move", stamp(&s, &start, draw)).await;
        let mut queued = start["view"].clone();
        queued["prepared"] = draw["key"].clone();
        assert_eq!(s.watch(&r).await["view"], queued);
        s.act(&c, "continue").await;
        let result = s.watch(&r).await;
        assert_eq!(revision(&result), revision(&start) + 1);
        assert_eq!(grip(&result), grip(&start) + 2);
        assert!(
            result["view"]["runner"]["discard"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["uid"] == draw["card"])
        );
        assert!(result["view"]["prepared"].is_null());
        assert_eq!(s.history(&r).await.len(), count + 1);
        assert_eq!(s.watch(&c).await["undo"], false);
        let c = right.resume(&c);
        let r = left.resume(&r);
        assert_eq!(s.watch(&r).await["view"], result["view"]);
        assert_eq!(s.watch(&c).await["view"]["window"], "start-window");
        s.act(&c, "continue").await;
        s.act(&c, "credit").await;
        assert_eq!(grip(&s.watch(&r).await), grip(&result));
    })
    .await;
}

// preparedResponses:183
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn neither_delayed_retries_nor_restored_manual_stops_renew_private_consent() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let s = waiting(&mut db, &c, &r, Case::Draw).await;
        let start = s.watch(&r).await;
        let draw = prep(&start, |a| a["id"] == SHIP);
        let mut plan = stamp(&s, &start, draw);
        let nonce = random::<18>().unwrap();
        r.request("move", plan.clone(), &nonce).await.unwrap();
        command(&s, &r, "prepare/cancel").await;
        r.request("move", plan.clone(), &nonce).await.unwrap();
        assert_eq!(s.watch(&r).await["view"], start["view"]);
        for (on, off) in [
            ("hold", "hold"),
            ("windows", "windows"),
            ("stop/start-window/always", "stop/start-window/smart"),
        ] {
            r.send("move", plan.clone()).await;
            command(&s, &r, on).await;
            no_plan(&s.watch(&r).await["view"]);
            invalid(&r, plan.clone()).await;
            command(&s, &r, off).await;
            let reopened = s.watch(&r).await;
            assert!(reopened["view"]["prepare"].is_object());
            assert!(reopened["view"]["prepared"].is_null());
        }
        r.send("move", plan.clone()).await;
        command(&s, &r, "stop/payment/always").await;
        assert_eq!(s.watch(&r).await["view"]["prepared"], draw["key"]);
        restore_vote(&s, &c, &r, &start, 0.into()).await;
        s.act(&c, "keep").await;
        s.act(&r, "keep").await;
        let restored = s.watch(&r).await;
        assert!(restored["view"]["prepare"].is_object());
        assert!(restored["view"]["prepared"].is_null());
        plan["revision"] = revision(&restored).into();
        r.reject("move", plan, "board changed").await;
        s.act(&c, "continue").await;
        assert_eq!(grip(&s.watch(&r).await), grip(&start));
    })
    .await;
}

// preparedResponses:222
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_racing_jack_out_never_spends_credits_or_carries_a_prepared_rez_forward() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let s = waiting(&mut db, &c, &r, Case::Rez).await;
        let before = s.watch(&r).await;
        let waiting = s.watch(&c).await;
        let plan = stamp(&s, &waiting, prep(&waiting, |a| a["kind"] == "rez"));
        let leave = stamp(&s, &before, offer(&before, |a| a["kind"] == "jack-out"));
        let nonce = random::<18>().unwrap();
        let (plan, head) = tokio::join!(c.request("move", plan, &nonce), r.send("move", leave));
        match plan {
            Ok(n) => assert_eq!(n, revision(&waiting)),
            Err(error) => assert!(format!("{error:?}").contains("board changed"), "{error:?}"),
        }
        let after = s.watch(&c).await;
        assert_eq!(head, revision(&before) + 1);
        assert!(after["view"]["run"].is_null() && after["view"]["prepared"].is_null());
        assert_eq!(
            after["view"]["corp"]["credits"],
            before["view"]["corp"]["credits"]
        );
        assert!(rezzed(&after).is_empty());
    })
    .await;
}

async fn private_pass(s: &Session, c: &Peer, r: &Peer, viewer: &Peer, field: &str) -> Value {
    let pending = s.watch(r).await;
    assert_eq!(pending["view"][field]["state"], "queued");
    assert!(s.watch(c).await["view"].get(field).is_none());
    let row = s.history(r).await.pop().unwrap();
    assert_eq!(row["labelMessage"], json!({"key":"Pass priority"}));
    projected(s, viewer, &pending, field).await;
    pending
}

// preparedResponses:240
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_private_jack_out_survives_a_node_change_but_replays_as_an_ordinary_pass() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let viewer = left.peer("viewer").await;
        let s = waiting(&mut db, &c, &r, Case::Rez).await;
        command(&s, &c, "stop/movement/always").await;
        s.act(&r, "jack-out").await;
        let pending = private_pass(&s, &c, &r, &viewer, "movementChoice").await;
        let intent = &pending["view"]["movementChoice"];
        assert_eq!(intent, &json!({"state":"queued","choice":"jack-out"}));
        let c = right.resume(&c);
        let r = right.resume(&r);
        assert_eq!(&s.watch(&r).await["view"]["movementChoice"], intent);
        s.act(&c, "concede").await;
        for perspective in ["runner", "omni"] {
            let legacy = replay(&s, &r, perspective).await;
            assert_eq!(
                legacy["decisions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .rev()
                    .nth(1)
                    .unwrap(),
                "runner · Pass priority"
            );
            let tape = r
                .send(
                    "replay",
                    json!({"match":s.0,"perspective":perspective,"formatVersion":3}),
                )
                .await;
            assert_eq!(
                tape["steps"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .rev()
                    .nth(1)
                    .unwrap()["move"],
                json!({"kind":"pass","actor":"runner"})
            );
        }
    })
    .await;
}

// preparedResponses:267
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn spectators_and_replays_never_receive_a_cancelled_approach_payment() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let viewer = left.peer("viewer").await;
        let s = waiting(&mut db, &c, &r, Case::Toll).await;
        let before = s.watch(&r).await;
        pick(&s, &r, |a| a["creditCost"] == 5).await;
        let pending = private_pass(&s, &c, &r, &viewer, "earlyChoice").await;
        let c = right.resume(&c);
        let r = right.resume(&r);
        assert_eq!(
            s.watch(&r).await["view"]["earlyChoice"],
            pending["view"]["earlyChoice"]
        );
        s.act(&c, "rez").await;
        s.act(&c, "continue").await;
        let interrupted = s.watch(&r).await;
        assert_eq!(interrupted["view"]["earlyChoice"]["state"], "interrupted");
        assert_eq!(
            interrupted["view"]["runner"]["credits"],
            before["view"]["runner"]["credits"]
        );
        pick(&s, &r, |a| a["clickCost"] == 2).await;
        assert_eq!(
            s.watch(&r).await["view"]["runner"]["clicks"],
            before["view"]["runner"]["clicks"].as_i64().unwrap() - 2
        );
        s.act(&c, "concede").await;
        for perspective in ["runner", "omni"] {
            let tape = replay(&s, &r, perspective).await;
            assert!(!tape["decisions"].to_string().contains("Pay 5 credits"));
            let compact = r
                .send(
                    "replay",
                    json!({"match":s.0,"perspective":perspective,"formatVersion":3}),
                )
                .await;
            // Queued payment, interrupting rez, pass, new payment, concede.
            // Only the committed payment may have a corresponding choice.
            let steps = compact["steps"].as_array().unwrap();
            assert_eq!(
                steps[steps.len() - 5]["move"],
                json!({"kind":"pass","actor":"runner"})
            );
        }
    })
    .await;
}
