//! Exercise recorded Quick picks through the same command, save, recovery,
//! private replay and branch authorization paths as independent decisions.
use super::*;

async fn open(db: &mut tokio_postgres::Client) -> Session {
    let seed = "archives-quick";
    let setup = json!({
        "corp":{"discard":["hedge_fund","hedge_fund","ice_wall"],"hand":["hedge_fund"]},
        "rig":["cupellation"]
    });
    let (mut game, seats) = seeded_deal(seed, setup, |seats| {
        seats["corp"]["owner"] = "AI".into();
        seats["corp"]["deck"]["cards"]["hedge_fund"] = 3.into();
        seats["corp"]["deck"]["cards"]["ice_wall"] = 1.into();
        seats["runner"]["deck"]["cards"]["cupellation"] = 1.into();
    });
    let mut timing = Timing::smart();
    timing.configure(&mut game);
    let fund = trace7_rules::id("hedge_fund").unwrap();
    // Deal and play the third copy before handing the table to a real
    // Runner connection. A second copy in the deck would miss the issue.
    for _ in 0..14 {
        timing.settle(&mut game).unwrap();
        let g = game.trusted_game();
        let side = g.side;
        let menu = game.menu(side);
        if menu.contains(&Action::Run("archives".into())) {
            return Session::insert(db, seed, game, json!({"seats":seats,"level":2}), timing).await;
        }
        let i = menu
            .iter()
            .position(|a| match a {
                Action::Keep => true,
                Action::Play { uid, .. } => g.piece(*uid).is_some_and(|p| p.id == fund),
                _ => false,
            })
            .or_else(|| menu.iter().position(|a| *a == Action::Credit))
            .or_else(|| {
                menu.iter()
                    .position(|a| matches!(a, Action::Continue | Action::EndTurn))
            })
            .unwrap_or_else(|| panic!("missing opening action: {menu:?}"));
        game.apply(side, game.revision(), i).unwrap();
    }
    panic!("did not reach Archives run")
}

fn choices(s: &Session, state: &Value) -> (Value, Value) {
    let view = &state["view"];
    let copies: Vec<_> = actions(state)
        .iter()
        .filter(|a| a["id"] == "hedge_fund" && a["archives"].is_object())
        .collect();
    assert_eq!(copies.len(), 3);
    assert!(view["archivesQuote"].is_string());
    let plan = json!({"quote":view["archivesQuote"],"picks":[
        {"key":copies[0]["key"]},
        {"key":copies[1]["key"],"source":view["rig"][0]["uid"]}
    ]});
    let key = format!("archives/{}", copies[0]["key"].as_str().unwrap());
    (
        s.stamp(state, json!({"key":key,"archives":plan})),
        copies[1]["card"].clone(),
    )
}

// archivesQuick:26
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_archives_plan_keeps_copy_identity_and_privacy_across_recovery_and_rewind() {
    testdb::replicas(|mut db, left, right| async move {
        let p = left.peer("second").await;
        let s = open(&mut db).await;
        pick(&s, &p, |a| a["kind"] == "run" && a["server"] == "archives").await;
        for _ in 0..12 {
            let v = s.watch(&p).await;
            if actions(&v).iter().any(|a| a["archives"].is_object()) {
                break;
            }
            if v["view"]["decision"] == "corp" {
                assert!(p.opponent(&s.0, revision(&v) as i32).await);
            } else {
                pick(&s, &p, |a| a["kind"] == "continue").await;
            }
        }
        let start = s.watch(&p).await;
        let (order, target) = choices(&s, &start);
        let mut bare = order.clone();
        bare["key"] = order["archives"]["picks"][0]["key"].clone();
        invalid(&p, bare).await;
        let mut twice = order.clone();
        twice["archives"]["picks"][1] = order["archives"]["picks"][0].clone();
        invalid(&p, twice).await;
        let mut wrong = order.clone();
        wrong["archives"]["picks"][1]["source"] = target.clone();
        invalid(&p, wrong).await;
        assert_eq!(s.watch(&p).await["step"], start["step"]);
        p.send("move", order.clone()).await;
        let p = right.resume(&p);
        let done = s.watch(&p).await;
        let lo = start["step"].as_u64().unwrap() as usize;
        let hi = done["step"].as_u64().unwrap() as usize;
        assert!(hi >= lo + 3, "only {lo}..{hi} recorded");
        assert_eq!(done["view"]["rig"][0]["hosted"][0]["uid"], target);
        assert_eq!(
            done["view"]["runner"]["credits"],
            start["view"]["runner"]["credits"].as_i64().unwrap() - 1
        );
        s.act(&p, "concede").await;
        for side in ["runner", "corp"] {
            let replay = p
                .send(
                    "replay",
                    json!({"match":s.0,"perspective":side,"formatVersion":3}),
                )
                .await;
            let moves = &replay["steps"].as_array().unwrap()[lo + 1..=hi];
            assert!(moves.iter().all(|s| s["move"]["actor"] == "runner"));
            if side == "runner" {
                let host = moves
                    .iter()
                    .map(|step| &step["move"])
                    .find(|m| m["source"]["id"] == "cupellation")
                    .expect("missing paid host");
                assert_eq!(host["kind"], "ability");
                assert_eq!(host["credits"], 1);
                assert_eq!(host["source"]["uid"], start["view"]["rig"][0]["uid"]);
                assert_eq!(host["target"]["uid"], target);
                assert_eq!(host["target"]["id"], "hedge_fund");
            } else {
                assert!(
                    moves
                        .iter()
                        .all(|s| s["move"] == json!({"kind":"private","actor":"runner"}))
                );
            }
        }
        let ended = s.watch(&p).await;
        p.send("rewind", s.stamp(&ended, json!({"to":lo}))).await;
        let fresh = s.watch(&p).await;
        let (next, fresh_target) = choices(&s, &fresh);
        assert_eq!(fresh_target, target);
        for field in ["picks", "quote"] {
            let mut stale = next.clone();
            if field == "quote" {
                stale["archives"][field] = order["archives"][field].clone();
            } else {
                stale["archives"][field][1] = order["archives"][field][1].clone();
            }
            invalid(&p, stale).await;
        }
        p.send("move", next).await;
        let again = s.watch(&p).await;
        assert_eq!(
            again["view"]["runner"]["credits"],
            done["view"]["runner"]["credits"]
        );
        assert_eq!(again["view"]["rig"][0]["hosted"][0]["uid"], target);
    })
    .await
}
