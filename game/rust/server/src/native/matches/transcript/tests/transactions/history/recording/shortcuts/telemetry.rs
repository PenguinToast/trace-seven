//! Replay the points ending and the discarded concession in one real
//! transaction stream, with read-only operations and replica cache eviction.
use super::*;
use crate::native::{
    commands::Error,
    matches::{self, Match, timeline::Input},
    metrics::{Metrics, game, observe},
};
use tokio_postgres::Transaction;

async fn commit(tx: Transaction<'_>) {
    let t = observe::start();
    tx.commit().await.unwrap();
    observe::commit(t, false);
}

async fn start(tx: &Transaction<'_>) -> Match {
    let (mut game, seats) = seeded_deal("trace7", json!({}), |seats| {
        seats["corp"]["owner"] = "AI".into();
        seats["corp"]["account"] = false.into();
        seats["corp"]["deck"]["cards"] = json!({"offworld_office":15});
    });
    let spec = json!({
        "id":matches::random::<18>().unwrap(),"seed":"trace7","title":"Practice","at":crate::native::now(),
        "seats":seats,"revision":0,"head":0,"branch":0,"score":{},"level":1
    });
    let mut m: Match = serde_json::from_value(spec).unwrap();
    let timing = Timing::smart();
    timing.configure(&mut game);
    m.track(&game);
    m.insert(tx).await.unwrap();
    m.record(tx, &game, -1, None, None, timing).await.unwrap();
    game::started(&m, &game, m.at);
    m
}

async fn attack(m: &mut Match, tx: &Transaction<'_>) {
    let (mut game, mut point) = Box::pin(m.position(tx, m.head)).await.unwrap();
    point = Box::pin(m.advance(tx, &mut game, &point, Runner, Input::hold(&point, Runner)))
        .await
        .unwrap();
    let setup = [
        "keep", "keep", "credit", "credit", "credit", "end-turn", "select",
    ];
    for kind in setup
        .into_iter()
        .chain(["run", "continue", "choice"].into_iter().cycle().take(9))
    {
        let side = if game.menu(Corp).is_empty() {
            Runner
        } else {
            Corp
        };
        let menu = game.menu(side);
        let index = menu
            .iter()
            .position(|a| {
                let row = view::action(game.trusted_game(), a);
                row["kind"] == kind && (kind != "run" || row["server"] == "rd")
            })
            .unwrap_or_else(|| panic!("expected {kind} at step {} in {side:?} {menu:?}", m.head));
        let input = Input::pick(&game, side, index);
        point = Box::pin(m.advance(tx, &mut game, &point, side, input))
            .await
            .unwrap();
    }
    assert_eq!(m.winner, Some(Runner.into()));
    m.persist(tx).await.unwrap();
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_rollback_and_reopened_head_do_not_double_count_the_first_points_win() {
    testdb::replicas(|mut db, left, right| {
        Box::pin(async move {
            let runner = left.peer("second").await;
            let metrics = Metrics::for_game_test();
            let rejected = observe::operation(
                Some(&metrics),
                None,
                Box::pin(async {
                    let tx = db.transaction().await.unwrap();
                    let mut m = start(&tx).await;
                    let (mut game, point) = Box::pin(m.position(&tx, 0)).await.unwrap();
                    Box::pin(m.advance(&tx, &mut game, &point, Runner, Input::Concede))
                        .await
                        .unwrap();
                    m.persist(&tx).await.unwrap();
                    tx.rollback().await.unwrap();
                    Err::<(), _>(Error::Expired)
                }),
            )
            .await;
            assert!(matches!(rejected, Err(Error::Expired)));
            assert!(
                db.query("SELECT 1 FROM native_matches", &[])
                    .await
                    .unwrap()
                    .is_empty()
            );
            let mut m = observe::operation(
                Some(&metrics),
                None,
                Box::pin(async {
                    let tx = db.transaction().await.unwrap();
                    let m = start(&tx).await;
                    commit(tx).await;
                    Ok(m)
                }),
            )
            .await
            .unwrap();
            let session = Session(m.id.clone());
            let restarted = right.resume(&runner);
            observe::operation(
                Some(&metrics),
                None,
                Box::pin(async {
                    let tx = db.transaction().await.unwrap();
                    m.history(&tx, Corp, "history", &json!({})).await.unwrap();
                    m.history(&tx, Corp, "log", &json!({"branch":0,"revision":0}))
                        .await
                        .unwrap();
                    let seed = std::mem::replace(&mut m.seed, "wrong-deal".into());
                    assert!(Box::pin(m.position(&tx, 0)).await.is_err());
                    m.seed = seed;
                    Match::forget_cached_heads(&m.id);
                    Box::pin(m.position(&tx, 0)).await.unwrap();
                    tx.commit().await.unwrap();
                    let open = session.watch(&runner).await;
                    runner
                        .send("move", session.stamp(&open, json!({"key":"hold"})))
                        .await;
                    session.watch(&restarted).await;
                    Ok(())
                }),
            )
            .await
            .unwrap();
            let head = observe::operation(
                Some(&metrics),
                None,
                Box::pin(async {
                    let tx = db.transaction().await.unwrap();
                    let mut m = Match::load(&tx, &session.0, "second", true).await.unwrap();
                    Box::pin(attack(&mut m, &tx)).await;
                    commit(tx).await;
                    Ok(m.head)
                }),
            )
            .await
            .unwrap();
            observe::operation(
                Some(&metrics),
                None,
                Box::pin(async {
                    session.history(&runner).await;
                    let end = session.watch(&runner).await;
                    runner
                        .send("rewind", session.stamp(&end, json!({"to":0})))
                        .await;
                    Match::forget_cached_heads(&session.0);
                    session.act(&restarted, "concede").await;
                    let closed = session.watch(&restarted).await;
                    assert_eq!(closed["brief"]["winner"], "corp");
                    Ok(())
                }),
            )
            .await
            .unwrap();
            metrics.verify_scoring_branch(head);
        })
    })
    .await;
}
