//! The authenticated report cursor can survive an accepted rewind. A new
//! submission cannot restore access to a discarded private suffix.
use super::*;
use crate::native::matches::{fixed_game, retention, test_seats};

fn args(s: &Session, report: &Value, compact: bool) -> Value {
    let mut p = json!({"match":s.0,"admin":true});
    if !report.is_null() {
        p["report"] = report.clone();
    }
    if compact {
        p["formatVersion"] = 3.into();
    }
    p
}

fn issue(s: &Session, version: &Value, cursor: Option<(i32, bool)>) -> Value {
    let mut pos = json!({"match":s.0,"branch":version["brief"]["branch"],"step":version["step"],"perspective":"corp"});
    if let Some((n, v3)) = cursor {
        pos["move"] = n.into();
        if v3 {
            pos["formatVersion"] = 3.into();
        }
    }
    json!({"description":"Unexpected board","width":390,"height":844,"page":if cursor.is_some() {"replay"} else {"table"}, "position":pos})
}

async fn rewind(s: &Session, c: &Peer, r: Option<&Peer>) {
    let current = s.watch(c).await;
    c.send("rewind", s.stamp(&current, json!({"to":0}))).await;
    if let Some(r) = r
        && s.watch(r).await["rewind"].is_object()
    {
        agree(r, s).await;
    }
    assert_eq!(s.watch(c).await["step"], 0);
}
async fn hold(s: &Session, c: &Peer) {
    let now = s.watch(c).await;
    c.send("move", s.stamp(&now, json!({"key":"hold"}))).await;
}

// adminPlayback:19
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_a_previously_authorized_report_keeps_its_exact_head_across_private_forks() {
    testdb::replicas(private_fork).await;
}

async fn private_fork(mut db: Client, left: testdb::Node, right: testdb::Node) {
    let c = left.peer("first").await;
    let r = left.peer("second").await;
    let staff = admin(&db, left.peer("staff").await).await;
    db.execute("UPDATE accounts SET auto_share_replay=false", &[])
        .await
        .unwrap();
    let s = Session(starter(&c, &r).await);
    db.execute(
        "UPDATE native_matches SET data=jsonb_set(data,'{spectators}','false') WHERE id=$1",
        &[&s.0],
    )
    .await
    .unwrap();
    let table = args(&s, &Value::Null, false);
    left.peer("bystander")
        .await
        .reject("spectate", json!({"match":s.0}), "unavailable")
        .await;
    let snap = staff.send("adminSpectate", table.clone()).await;
    assert_eq!(snap["admin"], true);
    assert_eq!(snap["perspective"], "omni");
    assert_eq!(snap["view"]["actions"], json!([]));
    assert_eq!(snap["undo"], false);
    for seat in ["corp", "runner"] {
        let side = &snap["view"][seat];
        assert!(
            side["hand"]
                .as_array()
                .unwrap()
                .iter()
                .all(|card| card["id"].is_string())
        );
        assert!(!side["deckOrder"].as_array().unwrap().is_empty());
    }
    let private = get_match(&db, &s).await;
    for key in ["owner", "room", "watchKey", "fullKey"] {
        assert!(
            !snap.to_string().contains(&format!("\"{key}\":")),
            "private field {key}"
        );
    }
    let room = private.option("room").as_str().unwrap();
    assert!(!snap.to_string().contains(room));

    s.act(&c, "concede").await;
    let old = s.watch(&c).await;
    rewind(&s, &c, Some(&r)).await;
    let opening = c.send("reportBug", issue(&s, &old, Some((0, false)))).await;
    let earlier = staff.send("adminReplay", args(&s, &opening, false)).await;
    assert_eq!(earlier["reportedMove"], 0);
    assert_eq!(earlier["views"].as_array().unwrap().len(), 1);
    c.reject("reportBug", issue(&s, &old, Some((1, true))), "unavailable")
        .await;
    hold(&s, &c).await;
    assert!(head(&db, &s).await > 1);
    s.act(&r, "concede").await;
    let win = s.watch(&c).await;
    let report = c.send("reportBug", issue(&s, &win, Some((1, false)))).await;
    let tape = staff.send("adminReplay", args(&s, &report, false)).await;
    assert_eq!(tape["reportedMove"], 1);
    assert_eq!(tape["perspective"], "omni");
    assert_eq!(tape["views"].as_array().unwrap().len(), 3);
    assert_eq!(tape["views"][2]["winner"], "corp");
    assert_eq!(
        staff.send("adminReplay", args(&s, &report, true)).await["reportedMove"],
        0
    );
    c.reject("reportBug", issue(&s, &win, Some((2, true))), "unavailable")
        .await;
    let current = c.send("reportBug", issue(&s, &win, Some((1, true)))).await;
    let resolved = staff.send("adminReplay", args(&s, &current, true)).await;
    assert_eq!(resolved["reportedMove"], 1);
    assert_eq!(resolved["steps"][1]["move"]["kind"], "concede");
    assert_eq!(
        staff.send("adminReplay", args(&s, &current, false)).await["reportedMove"],
        2
    );
    c.reject("replay", json!({"match":s.0,"perspective":"omni"}), "share")
        .await;
    assert!(!get_match(&db, &s).await.replay_revealed);
    rewind(&s, &c, Some(&r)).await;
    s.act(&c, "concede").await;
    let staff = right.resume(&staff);
    assert_eq!(
        staff.send("adminReplay", args(&s, &report, false)).await,
        tape
    );
    assert_eq!(
        staff.send("adminReplay", args(&s, &current, true)).await,
        resolved
    );
    let active = staff.send("adminReplay", table.clone()).await;
    assert_eq!(
        active["views"].as_array().unwrap().last().unwrap()["winner"],
        "runner"
    );
    assert_eq!(
        c.send("replay", json!({"match":s.0,"perspective":"corp"}))
            .await["views"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    staff
        .reject(
            "adminReplay",
            args(&s, &json!("wrong"), false),
            "no position",
        )
        .await;
    db.execute("UPDATE native_matches SET data=jsonb_set(data,'{winner}',to_jsonb('corp'::text)) WHERE id=$1",&[&s.0]).await.unwrap();
    staff.reject("adminReplay", table.clone(), ARCHIVE).await;
    db.execute("UPDATE native_matches SET data=jsonb_set(data,'{winner}',to_jsonb('runner'::text)) WHERE id=$1",&[&s.0]).await.unwrap();
    let expiry = get_match(&db, &s).await.replay_expires_at.unwrap();
    retention::maintain_at(&mut db, &s.0, expiry).await.unwrap();
    staff
        .reject("adminReplay", args(&s, &report, false), "expired")
        .await;
    assert_eq!(
        db.query("SELECT 1 FROM native_steps WHERE id=$1", &[&s.0])
            .await
            .unwrap()
            .len(),
        0
    );
}

async fn solo(db: &mut Client, guest: bool) -> Session {
    let seed = if guest { "guest-admin" } else { "solo-admin" };
    let mut seats = test_seats();
    seats["runner"]["owner"] = "AI".into();
    seats["runner"]["name"] = "Bot".into();
    if guest {
        seats["corp"]["owner"] = "guest".into();
        seats["corp"]["account"] = false.into();
    }
    Session::insert(
        db,
        seed,
        fixed_game(seed, "boosted"),
        json!({"seats":seats,"level":1}),
        Timing::manual(),
    )
    .await
}

// adminPlayback:93
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_live_cursor_follows_play_until_rewind_without_retaining_later_private_actions() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let staff = admin(&db, right.peer("staff").await).await;
        let s = solo(&mut db, false).await;
        hold(&s, &c).await;
        let pos = s.watch(&c).await;
        let report = c.send("reportBug", issue(&s, &pos, None)).await;
        hold(&s, &c).await;
        let later = s.watch(&c).await;
        let request = args(&s, &report, false);
        let tape = staff.send("adminReplay", request.clone()).await;
        assert_eq!(tape["reportedMove"], 1);
        assert_eq!(tape["views"].as_array().unwrap().len(), 3);
        c.reject(
            "replay",
            json!({"match":s.0,"perspective":"omni"}),
            "Complete",
        )
        .await;
        rewind(&s, &c, None).await;
        assert_eq!(
            staff.send("adminReplay", request).await["views"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        c.reject("reportBug", issue(&s, &later, None), "unavailable")
            .await;
        let guest = solo(&mut db, true).await;
        let target = args(&guest, &Value::Null, false);
        assert_eq!(
            staff.send("adminSpectate", target.clone()).await["spectator"]["runner"],
            "Bot"
        );
        staff
            .reject("adminReplay", args(&guest, &report, false), "no position")
            .await;
        db.execute(
            "UPDATE native_matches SET data=jsonb_set(data,'{guestExpiresAt}','1') WHERE id=$1",
            &[&guest.0],
        )
        .await
        .unwrap();
        for op in ["adminSpectate", "adminReplay"] {
            staff.reject(op, target.clone(), "expired").await;
        }
    })
    .await;
}
