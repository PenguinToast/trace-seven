//! Real SQL reads, including off-branch positions. Keep the oracle outside
//! the timeline so the reader cannot satisfy a seek from a retained frame.
use super::super::{fixed_game, perspective};
use super::{ARCHIVE, Input, ManualMatch, Match, Point, SIDES, Side, Timing, bot};
use crate::native::{KEY, testdb};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use tokio_postgres::Client;

struct Original {
    private: [Value; 2],
    public: Value,
    position: Value,
}

impl Original {
    fn capture(game: &ManualMatch, point: &Point) -> Self {
        Self {
            private: point.views.clone(),
            public: perspective::project(&point.views, "public").unwrap(),
            position: serde_json::to_value((
                game.trusted_game(),
                game.revision(),
                SIDES.map(|s| game.menu(s)),
                point.parent,
                point.at,
                &point.decision,
                &point.timing,
            ))
            .unwrap(),
        }
    }

    fn check(&self, rev: i32, game: &ManualMatch, point: &Point) {
        let loaded = Self::capture(game, point);
        for side in SIDES {
            let i = side as usize;
            assert!(
                self.private[i] == loaded.private[i],
                "{} projection changed at {rev}",
                side.name()
            );
        }
        assert!(
            self.public == loaded.public,
            "public projection changed at {rev}"
        );
        assert!(
            self.position == loaded.position,
            "state, menu or annotation changed at {rev}"
        );
    }
}

fn timings(label: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let n = samples.len();
    let us = |d: Duration| d.as_secs_f64() * 1e6;
    let mean = us(samples.iter().sum()) / n as f64;
    let median = (us(samples[(n - 1) / 2]) + us(samples[n / 2])) / 2.0;
    let p95 = us(samples[(n * 95).div_ceil(100) - 1]);
    eprintln!("{label} n={n} mean={mean:.1}us median={median:.1}us p95={p95:.1}us");
}

async fn record(db: &mut Client) -> (Match, BTreeMap<i32, Original>) {
    let mut m: Match = serde_json::from_value(json!({
        "id":"seek", "seed":"native-solo", "title":"Timeline", "at":1,
        "revision":0, "branch":0, "head":0, "score":null,
        "seats":{"corp":{"owner":"first","deck":{"format":"boosted"}},
                 "runner":{"owner":"second","deck":{"format":"boosted"}}}
    }))
    .unwrap();
    let mut game = fixed_game(&m.seed, "boosted");
    let timing = Timing::default();
    timing.configure(&mut game);
    m.track(&game);
    let tx = db.transaction().await.unwrap();
    m.insert(&tx).await.unwrap();
    let mut point = m.record(&tx, &game, -1, None, None, timing).await.unwrap();
    tx.commit().await.unwrap();

    let mut originals = BTreeMap::from([(m.head, Original::capture(&game, &point))]);
    let mut writes = Vec::new();
    let mut fork = None;
    for step in 0..100 {
        let side = game.trusted_game().side;
        let board = game.acting_view(side).unwrap();
        let index = bot::choose(&board, 1).unwrap();
        let options = game.menu(side).len();
        if step < 80 && options > 1 {
            fork = Some((m.head, (index + 1) % options));
        }

        // Time an append from an already loaded head through commit, without
        // policy selection, oracle construction or reads from earlier steps.
        let start = Instant::now();
        let tx = db.transaction().await.unwrap();
        point = m
            .advance(&tx, &mut game, &point, side, Input::Move(index.into()))
            .await
            .unwrap();
        m.persist(&tx).await.unwrap();
        tx.commit().await.unwrap();
        writes.push(start.elapsed());
        originals.insert(m.head, Original::capture(&game, &point));
    }
    timings("record transaction", writes);

    // Simulate a corrupted edge far enough behind the latest checkpoint
    // that both the head and the requested target still load independently.
    // The rewind itself must authenticate the connecting branch.
    let tx = db.transaction().await.unwrap();
    tx.execute(
        "UPDATE native_steps SET parent=0 WHERE id=$1 AND rev=3",
        &[&m.id],
    )
    .await
    .unwrap();
    m.position(&tx, m.head).await.unwrap();
    m.position(&tx, 0).await.unwrap();
    assert_eq!(
        m.rewind(&tx, "rewind", Side::Corp, &json!({"to":0}), &point)
            .await
            .err()
            .as_deref(),
        Some(ARCHIVE)
    );
    tx.rollback().await.unwrap();

    // Exercise the normal rewind checks. Wire revisions continue increasing
    // while the rules and the next delta start from an earlier decision.
    let (to, alternate) = fork.unwrap();
    let tx = db.transaction().await.unwrap();
    let parent = m
        .rewind(&tx, "rewind", Side::Corp, &json!({"to":to}), &point)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(parent, to);
    let (mut game, previous) = m.position(&tx, parent).await.unwrap();
    originals[&parent].check(parent, &game, &previous);
    m.head = parent;
    m.branch += 1;
    m.track(&game);
    let side = game.trusted_game().side;
    let child = m
        .advance(
            &tx,
            &mut game,
            &previous,
            side,
            Input::Move(alternate.into()),
        )
        .await
        .unwrap();
    assert_eq!(child.parent, parent);
    assert!(parent < m.head - 1);
    originals.insert(m.head, Original::capture(&game, &child));
    m.persist(&tx).await.unwrap();
    tx.commit().await.unwrap();
    (m, originals)
}

async fn seek(db: &mut Client, m: &Match, originals: &BTreeMap<i32, Original>) {
    let tx = db.transaction().await.unwrap();
    // Only the selected ancestors belong to the visible history.
    let branch = m.branch(&tx).await.unwrap();
    let &(head, parent) = branch.last().unwrap();
    assert_eq!(head, m.head);
    assert!(branch.iter().all(|&(r, _)| r <= parent || r == head));

    // A reproducible shuffle includes every step exactly once, including the
    // abandoned future. Use separate position calls, with no decoded parent.
    let order = tx
        .query(
            "SELECT rev FROM native_steps WHERE id=$1 ORDER BY md5('seek-' || rev::text)",
            &[&m.id],
        )
        .await
        .unwrap();
    assert_eq!(order.len(), originals.len());
    let mut reads = Vec::new();
    for row in order {
        let rev: i32 = row.get(0);
        let start = Instant::now();
        let (game, point) = m.position(&tx, rev).await.unwrap();
        reads.push(start.elapsed());
        originals[&rev].check(rev, &game, &point);
    }
    timings("random position seek", reads);
    tx.commit().await.unwrap();
}

async fn damage(db: &mut Client, m: &Match) {
    let rows = db
        .query(
            "SELECT rev,parent,frame FROM native_steps WHERE id=$1 ORDER BY rev",
            &[&m.id],
        )
        .await
        .unwrap();
    let size: i64 = db
        .query_one("SELECT pg_total_relation_size('native_steps')", &[])
        .await
        .unwrap()
        .get(0);
    let mut depth = BTreeMap::<i32, u32>::new();
    let mut deltas = Vec::new();
    let mut dependent = None;
    let mut bytes = 0;
    for row in &rows {
        let rev: i32 = row.get(0);
        let parent: i32 = row.get(1);
        let frame: &[u8] = row.get(2);
        bytes += frame.len();
        let n = if super::Frame::is_delta(frame) {
            let n = depth[&parent] + 1;
            assert!(
                n <= trace7_live::manual::MAX_DELTAS,
                "delta chain too long at {rev}"
            );
            if n > 1 {
                dependent = Some((parent, rev));
            }
            deltas.push((rev, frame));
            n
        } else {
            assert!(frame.starts_with(b"T7R\x03"), "unexpected frame at {rev}");
            0
        };
        depth.insert(rev, n);
    }
    eprintln!(
        "native_steps rows={} deltas={} payload_bytes={bytes} total_bytes={size}",
        rows.len(),
        deltas.len()
    );

    // Damage an intermediate delta when available and verify its dependent
    // seek fails too. Roll each mutation back before the next attempt.
    assert!(
        deltas.len() >= 2,
        "need two distinct deltas to test substitution"
    );
    let victim = dependent.map_or(deltas[0].0, |(parent, _)| parent);
    let original = deltas.iter().find(|(r, _)| *r == victim).unwrap().1;
    let substitute = deltas.iter().find(|(r, _)| *r != victim).unwrap().1;
    let mut corrupt = original.to_vec();
    *corrupt.last_mut().unwrap() ^= 1;
    for replacement in [None, Some(substitute), Some(corrupt.as_slice())] {
        let tx = db.transaction().await.unwrap();
        let count = if let Some(frame) = replacement {
            tx.execute(
                "UPDATE native_steps SET frame=$3 WHERE id=$1 AND rev=$2",
                &[&m.id, &victim, &frame],
            )
            .await
            .unwrap()
        } else {
            tx.execute(
                "DELETE FROM native_steps WHERE id=$1 AND rev=$2",
                &[&m.id, &victim],
            )
            .await
            .unwrap()
        };
        assert_eq!(count, 1);
        for rev in std::iter::once(victim).chain(dependent.map(|(_, child)| child)) {
            assert_eq!(m.position(&tx, rev).await.err().as_deref(), Some(ARCHIVE));
        }
        tx.rollback().await.unwrap();
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn random_seeks_restore_both_seats_across_rewind_and_reject_damaged_deltas() {
    testdb::isolated(|mut db| async move {
        KEY.get_or_init(|| [42; 32]);
        let (m, originals) = record(&mut db).await;
        seek(&mut db, &m, &originals).await;
        damage(&mut db, &m).await;
    })
    .await;
}
