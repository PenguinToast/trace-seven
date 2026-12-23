//! Shared game, privately queued passes, and explicit command retries.
use super::*;

const ARTIST: &str = "arissana_rocha_nahu_street_artist";

async fn approaching(db: &mut tokio_postgres::Client, runner: &Peer, depth: usize) -> Session {
    let mut pos = position();
    pos["corp"]["identity"] = "weyland_consortium_built_to_last".into();
    pos["runner"]["identity"] = ARTIST.into();
    pos["runner"]["hand"] = json!(["unity"]);
    pos["rig"] = json!(["carmen"]);
    pos["servers"] = json!([{"id":"remote1","ice":vec![json!({"id":"tithe","rezzed":false});depth],"root":["superconducting_hub"]}]);
    let s = table(db, pos).await;
    pick(&s, runner, |a| {
        a["kind"] == "run" && a["server"] == "remote1"
    })
    .await;
    s.act(runner, "continue").await;
    s
}

fn shortcut(s: &Session, v: &Value, kind: &str) -> Value {
    let a = offer(v, |a| a["passOnApproach"] == true);
    assert_eq!(a["kind"], kind);
    s.stamp(
        v,
        json!({"key":format!("approach/{}",a["key"].as_str().unwrap()),"passOnApproach":true}),
    )
}

async fn pass(s: &Session, actor: &Peer, opponent: &Peer, kind: &str) -> Value {
    let before = s.watch(actor).await;
    let n = s.history(actor).await.len();
    let plan = shortcut(s, &before, kind);
    let other = offer(&before, |a| a.get("passOnApproach").is_none());
    invalid(opponent, plan.clone()).await;
    let mut stale = plan.clone();
    stale["branch"] = (plan["branch"].as_i64().unwrap() + 1).into();
    actor.reject("move", stale, "board changed").await;
    let mut missing = plan.clone();
    missing.as_object_mut().unwrap().remove("passOnApproach");
    invalid(actor, missing).await;
    let mut wrong = plan.clone();
    wrong["passOnApproach"] = "true".into();
    invalid(actor, wrong).await;
    let mut bare = plan.clone();
    bare["key"] = plan["key"]
        .as_str()
        .unwrap()
        .strip_prefix("approach/")
        .unwrap()
        .into();
    invalid(actor, bare).await;
    let mut alternate = plan.clone();
    alternate["key"] = format!("approach/{}", other["key"].as_str().unwrap()).into();
    invalid(actor, alternate).await;
    assert_eq!(s.watch(actor).await["view"], before["view"]);
    once(actor, plan, revision(&before) + 1).await;
    let points = s.history(actor).await;
    assert_eq!(points.len(), n + 1);
    assert_eq!(points[n]["rev"], before["step"]);
    assert!(history_caption(&points[n]).contains("Pass if unchanged"));
    assert_eq!(
        s.history(opponent).await[n]["labelMessage"]["key"],
        if kind == "rez" {
            "Corp decision"
        } else {
            "Runner decision"
        }
    );
    s.watch(opponent).await
}

fn window(v: &Value, name: &str, side: &str) {
    assert_eq!(v["view"]["window"], name);
    assert_eq!(v["view"]["decision"], side);
}

// approachPass:41
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn each_seat_records_one_private_shortcut_and_the_opposing_window_survives_restart() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = approaching(&mut db, &r, 1).await;
        let rezzed = pass(&s, &c, &r, "rez").await;
        window(&rezzed, "approach-ice", "runner");
        offer(&rezzed, |a| a["kind"] == "ability" && a["id"] == ARTIST);
        let remote = rezzed["view"]["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["id"] == "remote1")
            .unwrap();
        assert_eq!(remote["ice"][0]["id"], "tithe");
        s.act(&r, "continue").await;
        s.act(&r, "dynamic-ability").await;
        let before = pass(&s, &r, &c, "continue").await;
        window(&before, "approach-server", "corp");
        assert_eq!(before["view"]["run"]["position"], 0);
        let c = right.resume(&c);
        let r = right.resume(&r);
        assert_eq!(s.watch(&c).await["view"], before["view"]);
        assert!(history_caption(s.history(&r).await.last().unwrap()).contains("Pass if unchanged"));
        s.act(&c, "continue").await;
        assert_eq!(
            s.watch(&r).await["view"]["accessing"]["id"],
            "superconducting_hub"
        );
        s.act(&r, "concede").await;
        for (p, seat) in [(&c, "corp"), (&r, "runner")] {
            let tape = p
                .send("replay", json!({"match":s.0,"perspective":seat}))
                .await;
            let labels = tape["decisions"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .filter(|l| l.contains("Pass if unchanged"))
                .collect::<Vec<_>>();
            assert_eq!(labels.len(), 1);
            assert!(labels[0].starts_with(&format!("{seat} · ")));
        }
    })
    .await
}

// approachPass:101
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_private_hold_after_consent_overrides_a_saved_pass_and_the_other_seat_does_not_learn_it()
{
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = approaching(&mut db, &r, 2).await;
        s.act(&c, "continue").await;
        let movement = s.watch(&r).await;
        assert_eq!(movement["lastDecisionBy"], "corp");
        assert_eq!(movement["undo"], false);
        let plan = shortcut(&s, &movement, "continue");
        command(&s, &c, "stop/inward/always").await;
        assert_eq!(s.watch(&r).await["view"], movement["view"]);
        r.send("move", plan).await;
        let inward = s.watch(&c).await;
        window(&inward, "inward", "corp");
        assert_eq!(inward["lastDecisionBy"], "runner");
        assert_eq!(
            s.history(&c).await.last().unwrap()["labelMessage"]["key"],
            "Runner decision"
        );
        let c = right.resume(&c);
        let r = right.resume(&r);
        assert_eq!(s.watch(&c).await["view"], inward["view"]);
        s.act(&c, "continue").await;
        let ice = s.watch(&c).await;
        assert_eq!(revision(&ice), revision(&inward) + 1);
        window(&ice, "approach-ice", "corp");
        offer(&ice, |a| a["kind"] == "rez" && a["id"] == "tithe");
        assert_eq!(
            s.history(&r).await.last().unwrap()["labelMessage"]["key"],
            "Corp decision"
        );
        assert_eq!(ice["undo"], false);
        assert!(free(&s.history(&c).await).is_empty());
        c.reject("move", s.stamp(&ice, json!({"key":"undo"})), "locked")
            .await;
        c.send("rewind", s.stamp(&ice, json!({"to":inward["step"]})))
            .await;
        let vote = s.watch(&r).await;
        assert_eq!(vote["rewind"]["by"], "corp");
        r.send(
            "answer",
            s.stamp(
                &vote,
                json!({"proposal":vote["rewind"]["proposal"],"agree":true}),
            ),
        )
        .await;
        let restored = s.watch(&c).await;
        assert_eq!(restored["step"], inward["step"]);
        assert_eq!(restored["lastDecisionBy"], "runner");
        fresh(&restored, &inward);
        command(&s, &r, "hold").await;
        assert_eq!(s.watch(&c).await["view"], restored["view"]);
        s.act(&c, "continue").await;
        let held = s.watch(&r).await;
        window(&held, "approach-ice", "runner");
        assert_eq!(held["view"]["pause"]["reason"], "held");
        offer(&held, |a| a["id"] == ARTIST);
    })
    .await
}
