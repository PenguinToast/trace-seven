use super::*;
use crate::native::matches::{Match, plan::Request, spectator::watch_for_test, test_seats};
use tokio_postgres::Client;

async fn setup(db: &mut Client) -> Session {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"queued","target":{"kind":"points"},"side":"corp","active":"runner","clicks":0,
        "corp":{"identity":SYNDICATE,"credits":5,"deck":vec!["hedge_fund"; 8]},
        "runner":{"identity":CATALYST,"credits":5},
        "servers":[
            {"id":"remote1","root":[{"id":"csr_campaign","rezzed":true,"counters":{"credit":8}}]},
            {"id":"remote2","root":[{"id":"public_health_portal","rezzed":true}]}
        ]
    }))
    .unwrap();
    let mut timing = Timing::smart();
    timing.configure(&mut game);
    for _ in 0..12 {
        timing.settle(&mut game).unwrap();
        let side = game.trusted_game().side;
        let Some(i) = game
            .menu(side)
            .iter()
            .position(|a| matches!(a, Action::Continue | Action::EndTurn))
        else {
            break;
        };
        game.apply(side, game.revision(), i).unwrap();
    }
    let mut seats = test_seats();
    for side in ["corp", "runner"] {
        seats[side]["deck"]["format"] = "puzzle".into();
    }
    seats["runner"]["owner"] = "AI".into();
    Session::insert(
        db,
        "puzzle/queued",
        game,
        json!({"seats":seats,"level":2}),
        timing,
    )
    .await
}
async fn coach(db: &mut Client, s: &Session) -> Value {
    let tx = db.transaction().await.unwrap();
    let mut m = Match::load(&tx, &s.0, "first", false).await.unwrap();
    let (game, point) = m.position(&tx, m.head).await.unwrap();
    // The solo player owns the actual recording. Give a test spectator
    // permission to follow this seat without changing the saved room.
    m.settings.insert("room".into(), "test-room".into());
    m.settings.insert("spectators".into(), true.into());
    m.settings.insert("fullKey".into(), "board_grant".into());
    let mut out = watch_for_test(
        &m,
        &game,
        &point,
        &json!({"match":s.0,"fullKey":"board_grant","perspective":"corp"}),
    )
    .unwrap();
    tx.commit().await.unwrap();
    out["view"].take()
}
fn keys(v: &Value) -> [Value; 2] {
    ["csr_campaign", "public_health_portal"].map(|id| offer(v, |a| a["id"] == id)["key"].clone())
}
fn plan(keys: &[Value]) -> Value {
    json!({"key":format!("order/{}",keys[0].as_str().unwrap()), "orderKeys":keys})
}
async fn compare_order(db: &mut Client, s: &Session, start: &Value) {
    let tx = db.transaction().await.unwrap();
    let m = Match::load(&tx, &s.0, "first", false).await.unwrap();
    let (game, _) = m.position(&tx, m.head).await.unwrap();
    let resolve = |keys: [Value; 2]| {
        let frame = plan(&keys);
        let choice = Request::parse(Corp, &frame)
            .unwrap()
            .resolve(&m, &game, Corp)
            .unwrap();
        choice
            .group()
            .unwrap()
            .0
            .iter()
            .map(|&i| game.menu(Corp)[i].clone())
            .collect::<Vec<_>>()
    };
    let ordered = resolve(keys(start));
    let mut displayed = start.clone();
    displayed["view"]["actions"]
        .as_array_mut()
        .unwrap()
        .reverse();
    let [first, second] = keys(&displayed);
    assert_eq!(resolve([first.clone(), second.clone()]), ordered);
    assert_ne!(resolve([second, first]), ordered);
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_private_turn_order_can_be_cancelled_after_a_restart_and_rechosen_on_a_fork() {
    testdb::replicas(|mut db, left, right| async move {
        let p = left.peer("first").await;
        let s = setup(&mut db).await;
        let start = s.watch(&p).await;
        assert!(
            start["view"]["reaction"].get("order").is_some(),
            "{}",
            start["view"]["actions"]
        );
        let ordering = coach(&mut db, &s).await;
        assert_eq!(ordering["reaction"]["ordering"], true);
        assert!(ordering["reaction"].get("order").is_none());
        compare_order(&mut db, &s, &start).await;
        let original = keys(&start);
        invalid(
            &p,
            s.stamp(&start, json!({"key":original[0],"orderKeys":original})),
        )
        .await;
        invalid(&p, s.stamp(&start, plan(&original[..1]))).await;
        p.send("move", s.stamp(&start, plan(&original))).await;
        let current = s.watch(&p).await;
        let question = &current["view"];
        assert_eq!(
            question["reaction"]["queued"][0]["id"],
            "public_health_portal"
        );
        let resolving = coach(&mut db, &s).await;
        assert!(question["reaction"].get("source").is_some());
        assert_eq!(
            resolving["reaction"]["source"],
            question["reaction"]["source"]
        );
        assert!(question["promptMessage"].is_object());
        assert_eq!(resolving["promptMessage"], question["promptMessage"]);
        assert!(resolving["reaction"].get("queued").is_none());
        let p = right.resume(&p);
        assert_eq!(s.watch(&p).await, current);
        command(&s, &p, "cancel-order").await;
        let cancelled = s.watch(&p).await;
        assert!(cancelled["view"]["reaction"].get("queued").is_none());
        assert_eq!(
            cancelled["view"]["promptMessage"],
            question["promptMessage"]
        );
        p.send("rewind", s.stamp(&cancelled, json!({"to":start["step"]})))
            .await;
        let fork = s.watch(&p).await;
        let fresh = keys(&fork);
        assert_eq!(
            fork["view"]["reaction"]["order"],
            start["view"]["reaction"]["order"]
        );
        invalid(
            &p,
            s.stamp(&fork, plan(&[fresh[0].clone(), original[1].clone()])),
        )
        .await;
        p.send("move", s.stamp(&fork, plan(&fresh))).await;
        pick(&s, &p, |a| a["answer"] == true).await;
        let size = |v: &Value| v["view"]["corp"]["hand"].as_array().unwrap().len();
        assert_eq!(size(&s.watch(&p).await), size(&start) + 2);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn queued_start_answer_survives_delivery_and_cold_watch_for_both_seats() {
    use crate::native::matches::wire;

    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let corp = left.peer("first").await;
            let runner = left.peer("second").await;
            let mut pos = position();
            pos["clicks"] = 1.into();
            pos["turns"] = 2.into();
            pos["corp"]["deck"] = json!(["hedge_fund", "ice_wall", "palisade"]);
            pos["servers"] = json!([{"id":"remote1","root":[{"id":"wall_to_wall","rezzed":true}]}]);
            let s = table(&mut db, pos).await;
            command(&s, &runner, "stop/start-window/always").await;
            s.act(&runner, "credit").await;
            s.act(&runner, "end-turn").await;

            let mut c = corp.socket().await;
            let mut r = runner.socket().await;
            let id = json!(s.0);
            let open = c.watch(&id).await;
            let waiting = r.watch(&id).await;
            assert_eq!(open["view"]["earlyChoice"]["state"], "open");
            assert!(waiting["view"].get("earlyChoice").is_none());
            let gain = offer(&open, |a| a["kind"] == "choice" && a["mode"] == "gain");
            assert_eq!(gain["earlyAnswer"], true);
            assert!(gain["labelMessage"]["key"].is_string());
            assert_ne!(gain["labelMessage"]["key"], "Private decision");
            let rev = revision(&open) as i32 + 1;
            let args = s.stamp(&open, json!({"key":gain["key"]}));
            assert_eq!(c.send("move", args).await, rev);
            let owner = c.revision(&s.0, rev).await;
            let opponent = r.revision(&s.0, rev).await;
            drop((c, r));

            let notice = &owner["view"]["earlyChoice"];
            assert_eq!(notice["state"], "queued");
            assert_eq!(notice["id"], "wall_to_wall");
            assert_eq!(notice["answer"], gain["labelMessage"]);
            assert!(actions(&owner).is_empty());
            assert!(opponent["view"].get("earlyChoice").is_none());
            offer(&opponent, |a| a["kind"] == "continue");
            for (role, seat, delivered) in [("corp", &corp, owner), ("runner", &runner, opponent)] {
                assert_eq!(delivered["view"]["side"], role);
                assert_eq!(delivered["view"]["decision"], "runner");
                wire::capture("delivered", role, &delivered["view"]);

                // Both replicas share the process cache. Force a fresh load for each seat.
                Match::forget_cached_heads(&s.0);
                let mut socket = right.resume(seat).socket().await;
                let rewatched = socket.watch(&id).await;
                assert_eq!(rewatched["brief"]["revision"], rev);
                assert_eq!(rewatched["view"], delivered["view"]);
                wire::capture("rewatched", role, &rewatched["view"]);
            }
        })
    })
    .await;
}
