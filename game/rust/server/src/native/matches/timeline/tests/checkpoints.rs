//! Same seed, commands and alternate branch in separate empty schemas. The
//! only variable is the number of patches allowed before a full frame.
use super::{
    Client, Input, Instant, KEY, ManualMatch, Match, Original, PATCH_LIMIT, Point, SIDES, Side,
    Value, bot, json, opening, testdb, timings,
};
use crate::native::matches::timeline::{Action, Frame};
use std::collections::BTreeMap;

const SAMPLES: usize = 20;
type Originals = BTreeMap<i32, Original>;

#[tokio::test]
#[ignore = "compares checkpoint policies on checkout-local PostgreSQL"]
async fn checkpoint_policy_comparison() {
    let opening = sample(false).await;
    let periodic = sample(true).await;
    assert!(
        opening == periodic,
        "different commands, history or replay across policies"
    );
}

async fn sample(periodic: bool) -> (Vec<(i32, usize)>, Vec<Value>) {
    let (send, receive) = tokio::sync::oneshot::channel();
    testdb::isolated(move |mut db| async move {
        KEY.get_or_init(|| [42; 32]);
        eprintln!(
            "checkpoint policy: {}",
            if periodic {
                "up to 16 patches"
            } else {
                "opening only"
            }
        );
        let run = exercise(&mut db, periodic);
        let result = if periodic {
            PATCH_LIMIT.scope(16, run).await
        } else {
            run.await
        };
        assert!(send.send(result).is_ok());
    })
    .await;
    receive.await.unwrap()
}

async fn exercise(db: &mut Client, periodic: bool) -> (Vec<(i32, usize)>, Vec<Value>) {
    let (mut m, mut game, mut point) = opening(db).await;
    let mut originals = Originals::from([(0, Original::capture(&game, &point))]);
    let mut moves = Vec::new();
    let mut forks = Vec::new();
    let mut writes = Vec::new();
    let mut alternate = None;
    for length in [256, 96] {
        for _ in 0..length {
            if m.winner.is_some() {
                break;
            }
            let side = game.trusted_game().side;
            let index = alternate
                .take()
                .unwrap_or_else(|| bot::choose(&game.observation(side).unwrap(), 1).unwrap());
            if m.branch == 0
                && let Some((other, _)) = game
                    .menu(side)
                    .iter()
                    .enumerate()
                    .find(|(i, a)| *i != index && matches!(a, Action::Credit | Action::Draw))
            {
                forks.push((m.head, other));
            }
            moves.push((m.head, index));
            let start = Instant::now();
            let tx = db.transaction().await.unwrap();
            point = m
                .advance(&tx, &mut game, &point, side, Input::Move(index.into()))
                .await
                .unwrap();
            m.persist(&tx).await.unwrap();
            tx.commit().await.unwrap();
            writes.push(start.elapsed());
            assert!(
                originals
                    .insert(m.head, Original::capture(&game, &point))
                    .is_none()
            );
        }
        if m.branch == 0 {
            assert!(m.head >= 100, "deal too short");
            let (target, other) = forks
                .iter()
                .copied()
                .rev()
                .find(|&(rev, _)| rev <= m.head * 2 / 3)
                .unwrap();
            eprintln!("rewind head={} target={target}", m.head);
            (m, game, point) = rewind(db, &m, &point, target).await;
            originals[&target].check(target, &game, &point);
            alternate = Some(other);
        }
    }
    timings("append + commit (loaded parent)", writes);
    // A complete game exercises the normal replay authorization path.
    if m.winner.is_none() {
        let tx = db.transaction().await.unwrap();
        point = m
            .advance(&tx, &mut game, &point, Side::Corp, Input::Concede)
            .await
            .unwrap();
        m.persist(&tx).await.unwrap();
        tx.commit().await.unwrap();
        originals.insert(m.head, Original::capture(&game, &point));
    }
    sizes(db, periodic, originals.len()).await;
    resume(db, &m, &originals[&m.head]).await;
    seeks(db, &m, &originals).await;
    let tapes = replay(db, &m).await;
    (moves, tapes)
}

async fn rewind(
    db: &mut Client,
    m: &Match,
    head: &Point,
    target: i32,
) -> (Match, ManualMatch, Point) {
    let mut times = Vec::new();
    for n in 1..=SAMPLES {
        let tx = db.transaction().await.unwrap();
        let mut loaded = Match::load(&tx, &m.id, m.owner(Side::Corp), false)
            .await
            .unwrap();
        let start = Instant::now();
        let to = loaded
            .rewind(&tx, "rewind", Side::Corp, &json!({"to":target}), head)
            .await
            .unwrap()
            .unwrap();
        let (game, mut point) = loaded.position(&tx, to).await.unwrap();
        times.push(start.elapsed());
        assert_eq!(to, target);
        if n == SAMPLES {
            timings("rewind authorization + target recovery", times);
            loaded.pending_timing = point.timing.after_rewind();
            loaded.head = to;
            loaded.branch += 1;
            loaded.track_rewind(&game);
            loaded.persist(&tx).await.unwrap();
            tx.commit().await.unwrap();
            return (loaded, game, point);
        }
        tx.rollback().await.unwrap();
    }
    unreachable!()
}

async fn sizes(db: &Client, periodic: bool, n: usize) {
    let rows = db
        .query(
            "SELECT rev, parent, octet_length(frame), substring(frame FROM 1 FOR 4)
                         FROM native_steps ORDER BY rev",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), n);
    let mut depths = BTreeMap::<i32, usize>::new();
    let mut payload = 0_i64;
    let mut fulls = 0;
    for row in rows {
        let (rev, parent): (i32, i32) = (row.get(0), row.get(1));
        payload += i64::from(row.get::<_, i32>(2));
        let delta = row.get::<_, &[u8]>(3) == Frame::DELTA_PREFIX;
        let depth = if parent < 0 { 0 } else { depths[&parent] + 1 };
        let full = rev == 0 || (periodic && depth > 16);
        assert_eq!(!delta, full, "wrong checkpoint policy at {rev}");
        if full {
            fulls += 1;
        }
        depths.insert(rev, if full { 0 } else { depth });
    }
    let row = db
        .query_one(
            "SELECT pg_table_size('native_steps'), pg_indexes_size('native_steps'),
                                  pg_total_relation_size('native_steps')",
            &[],
        )
        .await
        .unwrap();
    let (table, indexes, total): (i64, i64, i64) = (row.get(0), row.get(1), row.get(2));
    eprintln!(
        "native_steps rows={n} full={fulls} payload_bytes={payload} table_bytes={table} index_bytes={indexes} total_bytes={total}"
    );
}

async fn resume(db: &mut Client, m: &Match, head: &Original) {
    // Cold bypasses all decoded frames. Neither measurement flushes Postgres
    // buffers or the OS page cache. Include metadata and transaction costs.
    m.position(db, m.head).await.unwrap();
    let mut cold = Vec::new();
    let mut warm = Vec::new();
    for i in 0..SAMPLES * 2 {
        let start = Instant::now();
        let tx = db.transaction().await.unwrap();
        let loaded = Match::load(&tx, &m.id, m.owner(Side::Corp), false)
            .await
            .unwrap();
        let (game, point) = if i % 2 == 0 {
            loaded.cold_position(&tx, loaded.head).await
        } else {
            loaded.position(&tx, loaded.head).await
        }
        .unwrap();
        tx.commit().await.unwrap();
        let elapsed = start.elapsed();
        if i % 2 == 0 {
            cold.push(elapsed);
        } else {
            warm.push(elapsed);
        }
        assert_eq!(m.head, loaded.head);
        head.check(m.head, &game, &point);
    }
    timings("resume (cold)", cold);
    timings("resume (warm)", warm);
}

async fn seeks(db: &Client, m: &Match, originals: &Originals) {
    let order = db
        .query(
            "SELECT rev FROM native_steps ORDER BY md5('seek-' || rev::text)",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(order.len(), originals.len());
    let mut times = Vec::new();
    for row in order {
        let rev = row.get(0);
        let start = Instant::now();
        let (game, point) = m.cold_position(db, rev).await.unwrap();
        times.push(start.elapsed());
        originals[&rev].check(rev, &game, &point);
    }
    timings(
        "all shuffled seeks (cold, including discarded future)",
        times,
    );
}

async fn replay(db: &mut Client, m: &Match) -> Vec<Value> {
    let tx = db.transaction().await.unwrap();
    let path = m.branch(&tx).await.unwrap();
    assert!(path.windows(2).any(|w| w[1].0 > w[0].0 + 1), "no fork");
    let mut results = Vec::new();
    let mut times = Vec::new();
    for side in SIDES {
        let history = m.history(&tx, side, "history", &Value::Null).await.unwrap();
        let decisions = history["history"].as_array().unwrap();
        assert_eq!(decisions.len(), path.len() - 1);
        for (decision, &(_, parent)) in decisions.iter().zip(&path[1..]) {
            assert_eq!(decision["rev"], parent);
        }
        results.push(history);
        let request = json!({"perspective":side.name(), "formatVersion":3});
        for i in 0..SAMPLES / 2 {
            let start = Instant::now();
            let mut tape = m.history(&tx, side, "replay", &request).await.unwrap();
            times.push(start.elapsed());
            // Compare every replay delta and move across schemas, allowing
            // only the wall clock of the two recordings to differ.
            let steps = tape["steps"].as_array_mut().unwrap();
            assert_eq!(steps.len(), path.len());
            for step in steps {
                if step.get("recordedAt").is_some() {
                    step["recordedAt"] = true.into();
                }
            }
            if i == 0 {
                results.push(tape);
            } else {
                assert!(results.last() == Some(&tape));
            }
        }
    }
    tx.commit().await.unwrap();
    timings("authorized v3 replay (one seat)", times);
    results
}

/// tests/server/cardPoolRewind.test.ts:10. The first decision on a later
/// build can be a rewind. Both cold loads must use the original public pool.
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn rewinding_before_the_first_new_move_preserves_the_pool_across_restarts() {
    use trace7_live::manual::{Pair, RegisteredDeck};
    testdb::isolated(|mut db| async move {
        KEY.get_or_init(|| [42; 32]);
        let lists: Value =
            serde_json::from_str(include_str!("../../../../../../../data/decks.json")).unwrap();
        let [corp, runner] = SIDES.map(|side| {
            RegisteredDeck::checked(&lists[format!("boosted-{}", side.name())], side).unwrap()
        });
        let old =
            ManualMatch::from_room_at("native-solo", Pair::new(corp, runner).unwrap(), 1).unwrap();
        let (mut m, mut game, mut point) = super::opening_with(&mut db, old).await;
        let tx = db.transaction().await.unwrap();
        for _ in 0..12 {
            let side = game.trusted_game().side;
            let index = game
                .menu(side)
                .iter()
                .position(|a| matches!(a, Action::Keep | Action::Continue | Action::Credit))
                .unwrap();
            let paid = matches!(game.menu(side)[index], Action::Credit);
            point = m
                .advance(&tx, &mut game, &point, side, Input::Move(index.into()))
                .await
                .unwrap();
            if paid {
                break;
            }
        }
        assert_eq!(game.trusted_game().corp.credits, 6);
        m.persist(&tx).await.unwrap();
        tx.commit().await.unwrap();

        let tx = db.transaction().await.unwrap();
        let mut loaded = Match::load(&tx, &m.id, m.owner(Side::Corp), false)
            .await
            .unwrap();
        let (_, latest) = loaded.cold_position(&tx, loaded.head).await.unwrap();
        let target = loaded
            .rewind(
                &tx,
                "rewind",
                Side::Corp,
                &json!({"to": latest.parent}),
                &latest,
            )
            .await
            .unwrap()
            .unwrap();
        let (ancestor, mut position) = loaded.cold_position(&tx, target).await.unwrap();
        loaded.head = target;
        loaded.branch += 1;
        loaded.pending_timing = position.timing.after_rewind();
        loaded.track_rewind(&ancestor);
        loaded.persist(&tx).await.unwrap();
        tx.commit().await.unwrap();

        for after_move in [false, true] {
            let tx = db.transaction().await.unwrap();
            let mut reloaded = Match::load(&tx, &m.id, m.owner(Side::Corp), false)
                .await
                .unwrap();
            let (mut before, point) = reloaded.cold_position(&tx, reloaded.head).await.unwrap();
            assert_eq!(before.trusted_game().pool_version, 1);
            assert_eq!(
                before.trusted_game().corp.credits,
                if after_move { 6 } else { 5 }
            );
            if after_move {
                assert_eq!(point.parent, target);
                assert!(reloaded.head > m.head);
            } else {
                let index = before
                    .menu(Side::Corp)
                    .iter()
                    .position(|a| *a == Action::Credit)
                    .unwrap();
                reloaded
                    .advance(
                        &tx,
                        &mut before,
                        &point,
                        Side::Corp,
                        Input::Move(index.into()),
                    )
                    .await
                    .unwrap();
                reloaded.persist(&tx).await.unwrap();
            }
            tx.commit().await.unwrap();
        }
    })
    .await;
}
