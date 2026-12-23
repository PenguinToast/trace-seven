use super::*;

const OWNER: &str = "player";

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_disclosure_blocks_rewind_before_the_draw_but_not_free_credits_after_it() {
    testdb::isolated(rewind).await;
}
async fn rewind(mut db: Client) {
    let id = start(&mut db, OWNER, intro()).await.unwrap();
    Stage::step(&mut db, OWNER, &id, Action::Keep).await;
    let before = watch(&mut db, OWNER, &id).await;
    assert!(before.get("opponentDecklist").is_none());
    Stage::step(&mut db, OWNER, &id, Action::Draw).await;
    let drawn = watch(&mut db, OWNER, &id).await;
    assert_eq!(
        drawn["view"]["runner"]["hand"].as_array().unwrap().len(),
        before["view"]["runner"]["hand"].as_array().unwrap().len() + 1
    );
    assert_eq!(drawn["undo"], false);
    for _ in 0..2 {
        Stage::step(&mut db, OWNER, &id, Action::Credit).await;
    }
    let live = watch(&mut db, OWNER, &id).await;
    let p = stamp(&live);
    let history = command(&mut db, OWNER, "history", p.clone()).await.unwrap();
    let free = history["history"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["free"] == true)
        .map(|s| s["rev"].as_i64().unwrap())
        .collect::<Vec<_>>();
    let step = drawn["step"].as_i64().unwrap();
    assert_eq!(free, [step, step + 1]);
    denied(
        &mut db,
        OWNER,
        "rewind",
        with(p.clone(), json!({"to":before["step"]})),
        "reveal",
    )
    .await;
    command(&mut db, OWNER, "rewind", with(p, json!({"to":step})))
        .await
        .unwrap();
    let back = watch(&mut db, OWNER, &id).await;
    testdb::fresh_offer(&back["view"], &drawn["view"]);
    assert_eq!(back["undo"], false);
    assert!(back.get("rewind").is_none());
    assert_eq!(back["brief"]["heist"], live["brief"]["heist"]);
    denied(
        &mut db,
        OWNER,
        "move",
        with(stamp(&back), json!({"key":"undo"})),
        "locked",
    )
    .await;
    command(
        &mut db,
        OWNER,
        "move",
        with(stamp(&back), json!({"key":"concede"})),
    )
    .await
    .unwrap();
    let result = watch(&mut db, OWNER, &id).await;
    denied(
        &mut db,
        OWNER,
        "rewind",
        with(stamp(&result), json!({"to":step})),
        "final",
    )
    .await;
    assert_eq!(watch(&mut db, OWNER, &id).await, result);
}

async fn frames(db: &Client, id: &str) -> Vec<(i32, i32, Vec<u8>)> {
    db.query(
        "SELECT rev,parent,frame FROM native_steps WHERE id=$1 ORDER BY rev",
        &[&id],
    )
    .await
    .unwrap()
    .into_iter()
    .map(|r| (r.get(0), r.get(1), r.get(2)))
    .collect()
}
async fn replace_head(db: &Client, m: &Match, bytes: &[u8]) {
    let n = db
        .execute(
            "UPDATE native_steps SET frame=$3 WHERE id=$1 AND rev=$2",
            &[&m.id, &m.head, &bytes],
        )
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_the_raid_owner_can_concede_a_verified_but_unresumable_head() {
    testdb::isolated(paused).await;
}
async fn paused(mut db: Client) {
    let (_, mut next) = prep(&mut db, OWNER).await;
    next["lead"] = next["reward"].clone();
    let id = start(&mut db, OWNER, next.clone()).await.unwrap();
    let opening = Stage::read(&mut db, OWNER, &id).await;
    assert_eq!(opening.brief()["heist"]["lead"], next["reward"]);
    Stage::step(&mut db, OWNER, &id, Action::Keep).await;
    let old = Stage::step(&mut db, OWNER, &id, Action::Credit).await;
    let v = watch(&mut db, OWNER, &id).await;
    let credit = v["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == "credit")
        .unwrap()["key"]
        .clone();
    let p = stamp(&v);
    let concede = with(p.clone(), json!({"key":"concede"}));
    let tx = db.transaction().await.unwrap();
    let retired = old.m.retired_payment_frame(&tx).await;
    tx.commit().await.unwrap();
    // A bad signature must never count as an obsolete payment or confer
    // an alternate route to the head, even with a warm cache.
    let mut damaged = retired.clone();
    *damaged.last_mut().unwrap() ^= 1;
    replace_head(&db, &old.m, &damaged).await;
    denied(&mut db, OWNER, "watch", p.clone(), ARCHIVE).await;
    denied(&mut db, OWNER, "move", concede.clone(), ARCHIVE).await;
    replace_head(&db, &old.m, &retired).await;
    let before = frames(&db, &id).await;
    let retired = watch(&mut db, OWNER, &id).await;
    assert_eq!(retired["botError"], RETIRED);
    assert_eq!(retired["undo"], false);
    assert_eq!(retired["view"]["runner"], v["view"]["runner"]);
    assert!(
        retired["view"]["actions"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    denied(&mut db, "other", "move", concede.clone(), "unavailable").await;
    denied(
        &mut db,
        OWNER,
        "move",
        with(p, json!({"key":credit})),
        RETIRED,
    )
    .await;
    assert_eq!(frames(&db, &id).await, before);
    command(&mut db, OWNER, "move", concede.clone())
        .await
        .unwrap();
    assert!(command(&mut db, OWNER, "move", concede).await.is_err());
    let finished = watch(&mut db, OWNER, &id).await;
    assert_eq!(finished["view"]["winner"], "corp");
    assert_eq!(finished["view"]["reason"], "Concession");
    assert_eq!(finished["undo"], false);
    assert!(finished.get("botError").is_none());
    assert_eq!(finished["brief"]["heist"]["loot"], json!([next["reward"]]));
    let after = frames(&db, &id).await;
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(after[..before.len()], before);
    for (rev, parent, frame) in &after[1..] {
        assert!(frame.starts_with(trace7_live::manual::Frame::DELTA_PREFIX));
        assert_eq!(*rev, parent + 1);
    }
    let tape = command(
        &mut db,
        OWNER,
        "replay",
        json!({"match":id,"perspective":"runner"}),
    )
    .await
    .unwrap();
    assert_eq!(tape["version"], "native");
    assert_eq!(
        tape["decisions"].as_array().unwrap().last().unwrap(),
        "runner · Concede"
    );
    assert_eq!(
        tape["views"].as_array().unwrap().last().unwrap()["winCondition"],
        "concession"
    );
    let totals = command(
        &mut db,
        OWNER,
        "matchTotals",
        json!({"match":id,"branch":finished["brief"]["branch"]}),
    )
    .await
    .unwrap();
    assert_eq!(totals["runner"]["basicCredit"], 1);
    assert_eq!(totals["runs"], 0);
    denied(
        &mut db,
        OWNER,
        "replay",
        json!({"match":id,"perspective":"omni"}),
        "share",
    )
    .await;
    let fresh = start(
        &mut db,
        OWNER,
        with(intro(), json!({"attempt":2,"job":"lab"})),
    )
    .await
    .unwrap();
    let mut compatible = Stage::read(&mut db, OWNER, &fresh).await;
    compatible
        .m
        .settings
        .insert("version".into(), json!("earlier-engine"));
    let tx = db.transaction().await.unwrap();
    compatible.m.persist(&tx).await.unwrap();
    tx.commit().await.unwrap();
    let opening = watch(&mut db, OWNER, &fresh).await;
    assert!(opening.get("botError").is_none());
    command(
        &mut db,
        OWNER,
        "move",
        with(stamp(&opening), json!({"key":"concede"})),
    )
    .await
    .unwrap();
    let tape = command(
        &mut db,
        OWNER,
        "replay",
        json!({"match":fresh,"perspective":"runner"}),
    )
    .await
    .unwrap();
    assert_eq!(tape["version"], "native");
}
