use super::*;
use crate::native::matches::{retention, store};
use crate::native::recordings::test_archive;

const OWNER: &str = "member";
async fn registered(db: &Client) {
    db.batch_execute("INSERT INTO accounts(owner,username,recovery,profile) VALUES('member','Member','abc','{}')").await.unwrap();
}
async fn save(db: &mut Client, m: &Match) {
    let tx = db.transaction().await.unwrap();
    m.persist(&tx).await.unwrap();
    tx.commit().await.unwrap();
}
async fn history(db: &mut Client, query: &str) -> Value {
    command(
        db,
        OWNER,
        "matchHistory",
        json!({"query":query,"page":0,"status":0}),
    )
    .await
    .unwrap()
}
fn latest<'a>(games: &'a [Value], id: &str) -> &'a Value {
    let h = games.iter().find(|b| b.get("heist").is_some()).unwrap();
    assert_eq!(h["id"], id);
    h
}
fn check_restart(fresh: &Stage, warehouse: &Stage) {
    assert_ne!(fresh.m.private_deal(), warehouse.m.private_deal());
    assert_eq!(fresh.attempt().route.attempt, 1);
    assert_eq!(fresh.attempt().route.stage, 1);
    assert!(fresh.attempt().intel.is_empty());
    assert!(fresh.attempt().loadout.loot.is_empty());
    assert!(fresh.brief().get("heistAbandoned").is_none());
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_listed_jobs_and_searchable_labels_require_the_signed_raid() {
    testdb::isolated(|mut db| async move {
        registered(&db).await;
        let (first, request) = prep(&mut db, OWNER).await;
        let id = start(&mut db, OWNER, request).await.unwrap();
        let lab = Stage::concede(&mut db, OWNER, &id).await;

        // Put both completed jobs beyond page one. The lobby still needs the
        // latest job, and a text search can still match the earlier one.
        let recent = json!({
            "title":"Result","at":now(),"winner":"runner","replayExpired":true,
            "revision":1,"branch":0,"head":-1,"seed":"","score":{},
            "seats":{"corp":{"owner":OWNER,"name":"Member","account":true},
                     "runner":{"owner":"AI","name":"AI","account":false}}
        });
        db.execute(
            "INSERT INTO native_matches(id,data,owners,updated)
             SELECT id,$1::jsonb || jsonb_build_object('id',id),ARRAY[$2::text],0
             FROM (SELECT 'recent-' || n AS id FROM generate_series(1,$3::int) n) recent",
            &[&recent, &OWNER, &(store::PAGE as i32)],
        )
        .await
        .unwrap();
        let older = json!({"query":"","page":1,"status":0});
        let page = command(&mut db, OWNER, "matchHistory", older.clone())
            .await
            .unwrap();
        assert_eq!(page["games"][0]["heist"], lab.brief()["heist"]);
        assert_eq!(page["games"][1]["heist"], first.brief()["heist"]);
        let found = history(&mut db, "warehouse").await;
        assert_eq!(found["counts"][0], 1);
        assert_eq!(found["games"][0]["id"], first.m.id);

        // An unreadable old job must not block an unrelated board update.
        // Directly listing it or searching its labels still fails closed.
        db.execute("DELETE FROM native_steps WHERE id=$1", &[&first.m.id])
            .await
            .unwrap();
        let lobby = store::lobby(&db, OWNER).await.unwrap();
        assert_eq!(lobby.len(), store::PAGE + 1);
        assert_eq!(latest(&lobby, &id)["heist"], lab.brief()["heist"]);
        assert_eq!(history(&mut db, "").await["counts"][0], store::PAGE + 2);
        assert_eq!(
            command(&mut db, OWNER, "openMatches", json!({}))
                .await
                .unwrap(),
            json!([])
        );
        denied(&mut db, OWNER, "matchHistory", older, ARCHIVE).await;
        denied(
            &mut db,
            OWNER,
            "matchHistory",
            json!({"query":"warehouse","page":0,"status":0}),
            ARCHIVE,
        )
        .await;
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_late_revision_may_retire_the_same_branch_but_never_the_next_attempt() {
    testdb::isolated(retire_latest).await;
}

async fn retire_latest(mut db: Client) {
    registered(&db).await;
    let (first, request) = prep(&mut db, OWNER).await;
    let id = start(&mut db, OWNER, request).await.unwrap();
    let reviewed = stamp(&watch(&mut db, OWNER, &id).await);
    Stage::step(&mut db, OWNER, &id, Action::Keep).await;
    Stage::step(&mut db, OWNER, &id, Action::Credit).await;
    let live = stamp(&watch(&mut db, OWNER, &id).await);
    let rev = live["revision"].as_i64().unwrap();
    assert!(rev > reviewed["revision"].as_i64().unwrap());
    let mut missing = reviewed.clone();
    missing.as_object_mut().unwrap().remove("revision");
    denied(&mut db, OWNER, "abandonHeist", missing, "board changed").await;
    for revision in [json!("0"), json!(-1), json!(0.5), json!(rev + 1)] {
        denied(
            &mut db,
            OWNER,
            "abandonHeist",
            with(reviewed.clone(), json!({"revision":revision})),
            "board changed",
        )
        .await;
    }
    denied(
        &mut db,
        OWNER,
        "abandonHeist",
        with(
            reviewed.clone(),
            json!({"branch":live["branch"].as_i64().unwrap()+1}),
        ),
        "board changed",
    )
    .await;
    denied(
        &mut db,
        "other",
        "abandonHeist",
        reviewed.clone(),
        "current heist",
    )
    .await;
    command(&mut db, OWNER, "abandonHeist", reviewed.clone())
        .await
        .unwrap();
    let after = watch(&mut db, OWNER, &id).await;
    assert_eq!(after["brief"]["revision"], rev + 1);
    assert_eq!(after["brief"]["heistAbandoned"], true);
    assert_eq!(after["brief"]["winner"], "corp");
    denied(&mut db, OWNER, "abandonHeist", reviewed, "already ended").await;
    let list = history(&mut db, "abandoned").await;
    assert_eq!(list["games"].as_array().unwrap().len(), 1);
    assert_eq!(list["games"][0]["id"], id);
    reject(
        &mut db,
        OWNER,
        &json!({"previous":id}),
        json!({}),
        "cannot advance",
    )
    .await;
    let retry = start(&mut db, OWNER, intro()).await.unwrap();
    let fresh = Stage::read(&mut db, OWNER, &retry).await;
    check_restart(&fresh, &first);
    assert_ne!(fresh.attempt().opponent.corp, first.attempt().opponent.corp);
    denied(&mut db, OWNER, "abandonHeist", live, "current heist").await;
    assert!(Stage::read(&mut db, OWNER, &retry).await.m.winner.is_none());
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_expired_latest_raid_displaces_its_completed_prep_before_and_after_recording_cleanup() {
    testdb::isolated(expire_latest).await;
}

async fn expire_latest(mut db: Client) {
    registered(&db).await;
    let (first, request) = prep(&mut db, OWNER).await;
    let start_time = now();
    let id = start(&mut db, OWNER, request.clone()).await.unwrap();
    let mut raid = Stage::read(&mut db, OWNER, &id).await;
    let lifetime = 30 * 86_400_000;
    assert!((start_time + lifetime..=now() + lifetime).contains(&raid.m.open_expires_at.unwrap()));
    let saved = stamp(&watch(&mut db, OWNER, &id).await);
    let games = store::lobby(&db, OWNER).await.unwrap();
    assert_eq!(games[0]["id"], id);
    raid.m.open_expires_at = Some(now());
    save(&mut db, &raid.m).await;
    for sweep in [false, true] {
        if sweep {
            retention::maintain_at(&mut db, &id, now()).await.unwrap();
        }
        let games = store::lobby(&db, OWNER).await.unwrap();
        let b = latest(&games, &id);
        assert_eq!(b["heistAbandoned"], true);
        assert!(b.get("winner").is_none());
        assert_eq!(
            command(&mut db, OWNER, "openMatches", json!({}))
                .await
                .unwrap(),
            json!([])
        );
        let page = history(&mut db, "").await;
        assert_eq!(page["counts"], json!([2, 0, 1, 1]));
        let expired = &page["games"][0];
        let prep = &page["games"][1];
        assert_eq!(expired["id"], id);
        assert!(expired.get("winner").is_none());
        assert_eq!(prep["id"], first.m.id);
        assert_eq!(prep["winner"], "runner");
        assert!(prep.get("heistAbandoned").is_none());
        assert_eq!(
            watch(&mut db, OWNER, &first.m.id).await["view"]["winner"],
            "runner"
        );
        denied(&mut db, OWNER, "watch", json!({"match":id}), "expired").await;
        denied(
            &mut db,
            OWNER,
            "move",
            with(saved.clone(), json!({"key":"concede"})),
            "expired",
        )
        .await;
        denied(&mut db, OWNER, "abandonHeist", saved.clone(), "expired").await;
        reject(&mut db, OWNER, &request, json!({}), "latest job").await;
    }
    let m = latest_match(&mut db).await;
    assert!(m.option("heistSeed").is_null());
    assert!(m.winner.is_none());
    assert!(
        !db.query_one(
            "SELECT EXISTS(SELECT FROM native_steps WHERE id=$1)",
            &[&id]
        )
        .await
        .unwrap()
        .get::<_, bool>(0)
    );
    let retry = start(&mut db, OWNER, intro()).await.unwrap();
    check_restart(&Stage::read(&mut db, OWNER, &retry).await, &first);
}

async fn latest_match(db: &mut Client) -> Match {
    let tx = db.transaction().await.unwrap();
    let m = super::super::latest::lock(&tx, OWNER, None)
        .await
        .unwrap()
        .unwrap()
        .into_native()
        .unwrap();
    tx.commit().await.unwrap();
    *m
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_completed_prep_can_redeem_once_with_the_same_package_after_replay_expiry() {
    testdb::isolated(|mut db| async move {
        registered(&db).await;
        let (first, request) = prep(&mut db, OWNER).await;
        assert!(first.m.open_expires_at.is_none());
        retention::maintain_at(&mut db, &first.m.id, first.m.replay_expires_at.unwrap())
            .await
            .unwrap();
        assert!(latest_match(&mut db).await.replay_expired);
        let next = start(&mut db, OWNER, request.clone()).await.unwrap();
        let lab = Stage::read(&mut db, OWNER, &next).await;
        assert_eq!(lab.m.private_deal(), first.m.private_deal());
        assert_eq!(
            json!(lab.attempt().loadout.loot),
            json!([request["reward"]])
        );
        assert_eq!(lab.attempt().route.stage, 2);
        reject(&mut db, OWNER, &request, json!({}), "latest job").await;
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn abandoning_a_won_job_preserves_the_view_and_attempt_order_across_clock_skew() {
    testdb::isolated(|mut db| async move {
        registered(&db).await;
        let (mut first, request) = prep(&mut db, OWNER).await;
        first.m.at = now() + 5000;
        save(&mut db, &first.m).await;
        let finished = watch(&mut db, OWNER, &first.m.id).await;
        let p = stamp(&finished);
        command(&mut db, OWNER, "abandonHeist", p.clone())
            .await
            .unwrap();
        let abandoned = watch(&mut db, OWNER, &first.m.id).await;
        assert_eq!(abandoned["brief"]["heistAbandoned"], true);
        assert_eq!(abandoned["brief"]["winner"], "runner");
        assert_eq!(
            abandoned["brief"]["revision"],
            finished["brief"]["revision"]
        );
        assert_eq!(abandoned["view"], finished["view"]);
        denied(&mut db, OWNER, "abandonHeist", p, "already ended").await;
        reject(&mut db, OWNER, &request, json!({}), "cannot advance").await;
        let retry = start(&mut db, OWNER, intro()).await.unwrap();
        let fresh = Stage::read(&mut db, OWNER, &retry).await;
        assert!(fresh.m.at > first.m.at);
        Stage::concede(&mut db, OWNER, &retry).await;
        let done = watch(&mut db, OWNER, &retry).await;
        denied(
            &mut db,
            OWNER,
            "abandonHeist",
            stamp(&done),
            "already ended",
        )
        .await;
        reject(
            &mut db,
            OWNER,
            &intro(),
            json!({}),
            "Finish your current heist",
        )
        .await;
    })
    .await;
}

async fn recorded_prep(db: &Client) -> (Value, Value) {
    registered(db).await;
    let key = "recorded-deal";
    let raid = account::heist::entry(&intro(), None, key).unwrap();
    let reward = raid.route.current().unwrap().loot.name();
    let saved = json!({
        "id":"original","at":1,"revision":5,"branch":1,"winner":"runner",
        "winCondition":"jobComplete","heistSeed":key,"heist":brief::project(&raid,true),
        "replayExpired":true,
        "seats":{"corp":{"owner":"AI"},"runner":{"owner":OWNER,"account":true}}
    });
    test_archive(db, &saved, vec![]).await;
    (
        saved,
        json!({"previous":"original","reward":reward,"job":"lab"}),
    )
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn legacy_heist_prep_can_continue_only_once_without_copying_a_finished_game() {
    testdb::isolated(|mut db| async move {
        let (saved, request) = recorded_prep(&db).await;
        reject(&mut db, OWNER, &intro(), json!({}), "Finish your current").await;
        reject(&mut db, "other", &request, json!({}), "latest job").await;
        let next = start(&mut db, OWNER, request.clone()).await.unwrap();
        let stage = Stage::read(&mut db, OWNER, &next).await;
        assert_eq!(stage.m.private_deal().unwrap(), saved["heistSeed"]);
        assert_eq!(stage.attempt().route.stage, 2);
        reject(&mut db, OWNER, &request, json!({}), "latest job").await;
        let unchanged = db.query_one(
            "SELECT data::jsonb=$1 AND NOT EXISTS(SELECT FROM native_matches WHERE id='original')
             FROM archived_matches WHERE id='original'",
            &[&saved],
        ).await.unwrap();
        assert!(unchanged.get::<_, bool>(0));
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn legacy_heist_abandonment_only_changes_progress_for_the_latest_owned_prep() {
    testdb::isolated(|mut db| async move {
        let (saved, request) = recorded_prep(&db).await;
        let p = json!({"match":"original","revision":5,"branch":1});
        denied(&mut db, "other", "abandonHeist", p.clone(), "current heist").await;
        denied(
            &mut db,
            OWNER,
            "abandonHeist",
            with(p.clone(), json!({"branch":0})),
            "board changed",
        )
        .await;
        command(&mut db, OWNER, "abandonHeist", p.clone())
            .await
            .unwrap();
        denied(&mut db, OWNER, "abandonHeist", p, "already ended").await;
        reject(&mut db, OWNER, &request, json!({}), "cannot advance").await;
        let intact = db
            .query_one(
                "SELECT data::jsonb - 'heistAbandoned'=$1 AND data::json->>'heistAbandoned'='true'
                AND summary IS NOT DISTINCT FROM match_summary_for(id,c,r,$2)
                AND EXISTS (SELECT FROM native_archives a WHERE a.kind='match'
                    AND a.id='original' AND a.abandoned AND a.metadata->>'data'=$2)
                AND NOT EXISTS(SELECT FROM native_matches WHERE id='original')
             FROM archived_matches WHERE id='original'",
                &[&saved, &saved.to_string()],
            )
            .await
            .unwrap();
        assert!(intact.get::<_, bool>(0));
        start(&mut db, OWNER, intro()).await.unwrap();
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn legacy_heist_retired_edition_allows_explicit_abandonment_without_redealing() {
    testdb::isolated(|mut db| async move {
        let (mut saved, _) = recorded_prep(&db).await;
        for key in ["winner", "winCondition", "replayExpired"] {
            saved.as_object_mut().unwrap().remove(key);
        }
        saved["heist"]["edition"] = json!(11);
        test_archive(&db, &saved, vec![]).await;
        let p = json!({"match":"original","revision":5,"branch":1});
        denied(&mut db, "other", "abandonHeist", p.clone(), "current heist").await;
        reject(&mut db, OWNER, &intro(), json!({}), "Finish your current").await;
        command(&mut db, OWNER, "abandonHeist", p).await.unwrap();
        let row = db
            .query_one(
                "SELECT data::jsonb, NOT EXISTS(SELECT FROM native_matches WHERE id='original')
            FROM archived_matches WHERE id='original'",
                &[],
            )
            .await
            .unwrap();
        saved["heistAbandoned"] = true.into();
        assert_eq!(row.get::<_, Value>(0), saved);
        assert!(row.get::<_, bool>(1));
        start(&mut db, OWNER, intro()).await.unwrap();
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn recorded_heist_requires_the_signed_private_deal_before_advancing_or_abandoning() {
    testdb::isolated(|mut db| async move {
        let (saved, request) = recorded_prep(&db).await;
        let stamp = json!({"match":"original","revision":5,"branch":1});
        let mut forged = saved.clone();
        forged["heistSeed"] = "substituted".into();
        db.execute(
            "UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',to_jsonb($1::text))
                    WHERE kind='match' AND id='original'",
            &[&forged.to_string()],
        )
        .await
        .unwrap();
        reject(&mut db, OWNER, &request, json!({}), ARCHIVE).await;
        denied(&mut db, OWNER, "abandonHeist", stamp.clone(), ARCHIVE).await;
        test_archive(&db, &saved, vec![]).await;
        db.batch_execute(
            "UPDATE native_archives SET payload=set_byte(payload,4,get_byte(payload,4) # 1)
                           WHERE kind='match' AND id='original'",
        )
        .await
        .unwrap();
        reject(&mut db, OWNER, &request, json!({}), ARCHIVE).await;
        denied(&mut db, OWNER, "abandonHeist", stamp, ARCHIVE).await;
        let unchanged: bool = db
            .query_one(
                "SELECT NOT abandoned
               AND NOT EXISTS(SELECT FROM native_matches) AND NOT EXISTS(SELECT FROM player_rewards)
               FROM native_archives WHERE kind='match' AND id='original'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert!(unchanged);
    })
    .await;
}
