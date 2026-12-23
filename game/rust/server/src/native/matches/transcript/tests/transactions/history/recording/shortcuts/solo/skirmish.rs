use super::*;

async fn memory(db: &mut Client, s: &Session) -> Option<Box<trace7_ai::Memory>> {
    let tx = db.transaction().await.unwrap();
    let m = Match::load(&tx, &s.0, "first", false).await.unwrap();
    let (_, point) = m.position(&tx, m.head).await.unwrap();
    tx.commit().await.unwrap();
    point.memory
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_solo_rewind_remembers_the_opponent_observations_only_after_the_original_decision() {
    testdb::replicas(|mut db, node, _| async move {
        let p = node.peer("first").await;
        let mut request = starter_corp();
        request["level"] = 2.into();
        let s = start(&p, request).await;
        let opening = s.watch(&p).await;
        s.act(&p, "keep").await;
        let state = settle(&s, &p).await;
        let before = memory(&mut db, &s).await;
        assert_ne!(before.as_deref().unwrap(), &trace7_ai::Memory::default());
        let history = s.history(&p).await;
        assert_eq!(
            history.last().unwrap()["labelMessage"],
            json!({"key":"Runner decision"})
        );
        s.act(&p, "credit").await;
        s.act(&p, "concede").await;
        let loss = s.watch(&p).await;
        assert_eq!(loss["brief"]["winner"], "runner");
        rewind(&s, &p, &state["brief"]["revision"]).await;
        assert_eq!(memory(&mut db, &s).await, before);
        fresh(&s.watch(&p).await, &state);
        rewind(&s, &p, &json!(0)).await;
        let returned = s.watch(&p).await;
        assert_eq!(memory(&mut db, &s).await, None);
        fresh(&returned, &opening);
        assert_eq!(returned["brief"]["score"], opening["brief"]["score"]);
        assert!(returned.get("rewind").is_none());
        s.act(&p, "keep").await;
        let again = settle(&s, &p).await;
        fresh(&again, &replayed(&again, &state));
        assert_eq!(memory(&mut db, &s).await, before);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn custom_bots_keep_the_saved_deck_and_illegal_pairs_never_create_a_match() {
    testdb::replicas(|db, node, _| async move {
        let p = node.peer("first").await;
        let mut runner = opponent(&json!("docklands"), Side::Runner).unwrap();
        runner["name"] = "Long route".into();
        runner["cards"]["docklands_pass"] = 3.into();
        runner["cards"]["overclock"] = 2.into();
        let built = opponent(&json!("built"), Side::Corp).unwrap();
        let setup =
            |enemy: &Value, level| json!({"side":"corp","deck":built,"enemy":enemy,"level":level});
        let s = start(&p, setup(&runner, 1)).await;
        let state = s.watch(&p).await;
        assert_eq!(state["opponentDecklist"], runner["cards"]);
        assert_eq!(
            state["view"]["runner"]["identity"]["id"],
            runner["identity"]
        );
        assert_eq!(state["view"]["runner"]["goal"], 7);
        let mut over_limit = runner.clone();
        over_limit["cards"]["docklands_pass"] = 4.into();
        let mut forged = runner.clone();
        forged["format"] = "starter".into();
        for (i, bad) in [
            over_limit,
            forged,
            built.clone(),
            json!("starter-runner"),
            json!("unknown"),
        ]
        .into_iter()
        .enumerate()
        {
            assert!(
                p.request("solo", setup(&bad, 1), &format!("bad-{i}"))
                    .await
                    .is_err()
            );
        }
        let rows = db
            .query("SELECT data FROM native_matches", &[])
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        let registered: Value = rows[0].get(0);
        let selected = &registered["seats"]["runner"]["deck"];
        assert_eq!(selected["cards"], runner["cards"]);
        assert_eq!(selected["name"], runner["name"]);
        for level in [0, 2, 3] {
            let s = start(&p, setup(&runner, level)).await;
            let v = s.watch(&p).await;
            assert_eq!(v["opponentDecklist"], runner["cards"]);
            assert_eq!(v["brief"]["level"], if level == 3 { 1 } else { level });
        }
        let worlds = start(
            &p,
            json!({"side":"runner","deck":runner,"level":1,"enemy":"nrdb92415"}),
        )
        .await;
        let enemy = opponent(&json!("nrdb92415"), Side::Corp).unwrap();
        let snapshot = worlds.watch(&p).await;
        assert_eq!(snapshot["opponentDecklist"], enemy["cards"]);
        assert_eq!(
            snapshot["view"]["corp"]["identity"]["id"],
            "epiphany_analytica_nations_undivided"
        );
        let lesson = start(
            &p,
            json!({"side":"runner","chapter":1,"level":0,"enemy":"nrdb92415"}),
        )
        .await;
        let snapshot = lesson.watch(&p).await;
        let prescribed = opponent(&json!("starter-corp"), Side::Corp).unwrap();
        assert_eq!(
            snapshot["view"]["corp"]["identity"]["id"],
            prescribed["identity"]
        );
        assert!(snapshot.get("opponentDecklist").is_none());
    })
    .await;
}

async fn practice(p: &Peer, side: Side) -> Session {
    let deck = opponent(&json!(format!("starter-{}", side.name())), side).unwrap();
    start(p,json!({"side":side.name(),"deck":deck,"enemy":format!("starter-{}",side.other().name()),"level":0})).await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn account_timing_follows_its_side_without_altering_current_games_lessons_or_puzzles() {
    testdb::replicas(|_, left, right| async move {
        let p = left.peer("Ada").await;
        let runner = practice(&p, Side::Runner).await;
        settle(&runner, &p).await;
        for key in [
            "stop/program-install/always",
            "stop/inward/able",
            "review-programs",
            "hold",
            "stop/payment/always",
        ] {
            command(&runner, &p, key).await;
        }
        let p = right.resume(&p);
        let corp = practice(&p, Side::Corp).await;
        assert_eq!(corp.watch(&p).await["view"]["stops"], json!({}));
        command(&corp, &p, "stop/inward/pass").await;
        command(&corp, &p, "windows").await;
        let lesson = start(
            &p,
            json!({"side":"runner","runId":"lessons","lesson":"firstRun","level":0}),
        )
        .await;
        command(&lesson, &p, "free-play").await;
        assert_eq!(lesson.watch(&p).await["view"]["stops"], json!({}));
        command(&lesson, &p, "stop/inward/always").await;
        let puzzle = start(&p, json!({"puzzle":"third-from-the-top"})).await;
        let initial = puzzle.watch(&p).await;
        for key in ["program-install", "payment"] {
            assert!(initial["view"]["stops"].get(key).is_none());
        }
        command(&puzzle, &p, "stop/program-install/smart").await;
        let next = practice(&p, Side::Runner).await;
        let state = settle(&next, &p).await;
        let view = &state["view"];
        assert_eq!(
            view["stops"],
            json!({"program-install":"always","inward":"able","payment":"always"})
        );
        for key in [
            "holding",
            "reviewPrograms",
            "manualFunding",
            "manualWindows",
        ] {
            assert_ne!(view[key], true, "{key}");
        }
        command(&next, &p, "stop/program-install/smart").await;
        next.act(&p, "concede").await;
        let p = left.resume(&p);
        let original = runner.watch(&p).await;
        assert_eq!(original["view"]["stops"]["program-install"], "always");
        assert_eq!(original["view"]["reviewPrograms"], true);
        let again = rematch(&next, &p, json!({})).await.watch(&p).await;
        assert_eq!(
            again["view"]["stops"]["program-install"]
                .as_str()
                .unwrap_or("smart"),
            "smart"
        );
        assert_eq!(again["view"]["stops"]["inward"], "able");
        let settings = practice(&p, Side::Corp).await.watch(&p).await;
        assert_eq!(settings["view"]["manualWindows"], true);
        assert_eq!(settings["view"]["stops"], json!({"inward":"pass"}));
    })
    .await;
}
