//! Real SQL reads, including off-branch positions. Keep the oracle outside
//! the timeline so the reader cannot satisfy a seek from a retained frame.
mod checkpoints;
mod printed;
mod undo;

tokio::task_local! {
    pub(super) static PATCH_LIMIT: u32;
}

use super::super::{fixed_game, perspective};
use super::{ARCHIVE, Input, ManualMatch, Match, Point, SIDES, Side, Timing, bot};
use crate::native::{KEY, testdb};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use tokio_postgres::Client;

#[test]
fn caption_loss_cannot_change_a_signed_draw_or_publicize_a_private_bid() {
    use super::super::plan::Choice;
    use super::{Chosen, Command, Decision};
    use trace7_live::manual::{Action, Side::*};

    let game = fixed_game("caption-identity", "boosted");
    let describe = |action, row| {
        let selected = Choice::from(0).selected(&action).unwrap();
        Decision {
            by: Corp,
            turn: 3,
            phase: "action".into(),
            choice: Chosen::single(game.trusted_game(), &selected, false, row),
            command: Command::Move(selected),
            reversible: false,
        }
    };
    let draw = describe(Action::Draw, Value::Null);
    assert_eq!(draw.kind(), "draw");
    assert_eq!(draw.caption(Corp), "Draw 1 card");
    assert_eq!(draw.caption(Runner), "Draw 1 card");

    // An actor-facing encounter selection must never turn into a public
    // ability, and a real breaker activation can lose its whole caption.
    use trace7_live::manual::RunChoice;
    let pick = describe(
        Action::Encounter(RunChoice::Sub(0)),
        json!({"kind":"ability"}),
    );
    assert_eq!(pick.kind(), "choice");
    let breaker = describe(Action::Encounter(RunChoice::GripBreak), Value::Null);
    assert_eq!(breaker.kind(), "runner-ability");

    let bid = describe(Action::Bid(4), json!({"kind":"draw", "label":"Bid 4₡"}));
    assert_eq!(bid.kind(), "choice");
    assert_eq!(bid.caption(Corp), "Bid 4₡");
    assert_eq!(
        bid.info(2, Runner).label_message,
        json!({"key":"Corp decision"})
    );
}

#[test]
fn start_answer_remains_a_pass_until_the_public_move_and_draw() {
    use super::super::{board, events::Events, plan::Choice, playback};
    use super::Command;
    use trace7_live::manual::{Action, Binding, Phase, Side::*};

    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"priority", "target":{"kind":"points"}, "side":"corp","active":"runner","clicks":1,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5, "deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":2},
        "servers":[{"id":"hq","root":[{"id":"the_holo_man","rezzed":true}]}]
    })).unwrap();
    game.set_priority([false, true], false, false);
    game.set_start_smart([true, false]);
    for _ in 0..8 {
        let state = game.trusted_game();
        if state.phase == Phase::Start {
            break;
        }
        let actor = state.side;
        let i = game
            .menu(actor)
            .iter()
            .position(|a| matches!(a, Action::Continue | Action::Credit | Action::EndTurn))
            .unwrap();
        game.apply(actor, game.revision(), i).unwrap();
    }
    let opened = SIDES.map(|s| board::view(&game, s));
    assert_eq!(opened[0]["earlyChoice"]["state"], "open");
    assert!(opened[1].get("earlyChoice").is_none());
    assert_eq!(
        perspective::project(&opened, "public").unwrap()["phase"],
        "start-window"
    );
    let mut wrong_owner = opened.clone();
    for v in &mut wrong_owner {
        v["decision"] = "runner".into();
    }
    assert!(perspective::project(&wrong_owner, "public").is_err());
    let actions = game.acting_view(Corp).unwrap();
    let rows = actions["actions"].as_array().unwrap();
    let i = rows
        .iter()
        .position(|a| a["mode"] == "rd" && a["earlyAnswer"] == true)
        .unwrap();
    let before = game.clone();
    let command = Command::select(&Choice::from(i), game.menu(Corp)).unwrap();
    let mut decision = command.describe(Corp, &before, Some(&opened));
    game.begin_recording();
    game.apply(Corp, game.revision(), i).unwrap();
    let state = before.trusted_game();
    decision.finish(&game, state.disclosure());
    assert_eq!(decision.kind(), "pass");
    let queued = SIDES.map(|s| board::view(&game, s));
    assert_eq!(queued[0]["earlyChoice"]["state"], "queued");
    let mut facts = Events::capture(&game);
    facts.bind_previous(&before);
    for seat in SIDES {
        let mut view = queued[seat as usize].clone();
        assert_eq!(decision.caption(seat), "Pass priority");
        facts.project(&game, seat, Corp, decision.kind(), &mut view);
        assert_eq!(view["log"], json!([]));
        assert_eq!(view["events"], json!([]));
    }
    for p in ["public", "corp", "runner", "omni"] {
        let observed = perspective::project(&queued, p).unwrap();
        assert!(observed.get("earlyChoice").is_none());
    }
    let binding = Binding {
        key: &[5; 32],
        id: "priority",
        seed: "puzzle/priority",
        formats: ["puzzle"; 2],
        step: game.revision() as u32,
    };
    let played = super::storage::Played::from(&decision);
    let (_, frame) = binding.save_step(&game, &played, None).unwrap();
    let (mut game, recorded) = binding
        .resume_step::<super::storage::Played>(&frame)
        .unwrap();
    let mut different_policy = before.clone();
    different_policy.set_start_smart([false; 2]);
    different_policy.set_priority([true; 2], false, false);
    let decision = recorded.restore(&different_policy, None, &game);
    assert_eq!(decision.kind(), "pass");
    assert_eq!(decision.caption(Runner), "Pass priority");
    assert!(decision.actor_message().is_none());
    let i = game
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::Continue)
        .unwrap();
    let slots = super::Slots::capture(&game);
    game.begin_recording();
    game.apply(Runner, game.revision(), i).unwrap();
    let after = SIDES.map(|s| board::view(&game, s));
    let mut events = Events::capture(&game);
    events.bind_slots(&slots);
    for (seat, mut view) in SIDES.into_iter().zip(after) {
        events.project(&game, seat, Runner, "pass", &mut view);
        let replay = playback::compact(view.clone()).unwrap();
        assert_eq!(
            view["log"],
            json!(["The Holo Man moves to R&D", "corp draws 1 card"])
        );
        assert_eq!(replay["boardReceipts"][0]["kind"], "move");
        assert_eq!(replay["boardReceipts"][0]["uid"], opened[0]["focus"]["uid"]);
        assert_eq!(replay["events"][0]["at"], 1);
        assert_eq!(replay["events"][1]["at"], 2);
        assert_eq!(replay["events"][1]["kind"], "draw");
    }
}

struct Original {
    private: [Value; 2],
    public: Value,
    omni: Value,
    position: Value,
}

impl Original {
    fn capture(game: &ManualMatch, point: &Point) -> Self {
        Self {
            private: point.views.clone(),
            public: point.perspective("public").unwrap(),
            omni: point.perspective("omni").unwrap(),
            position: serde_json::to_value((
                game.trusted_game(),
                game.revision(),
                SIDES.map(|s| game.menu(s)),
                point.parent,
                point.at,
                point.decision.as_ref().map(|d| {
                    (
                        &d.command,
                        d.by,
                        d.reversible,
                        SIDES.map(|seat| d.info(point.parent, seat)),
                    )
                }),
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
            self.omni == loaded.omni,
            "authorized full projection changed at {rev}"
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

async fn opening(db: &mut Client) -> (Match, ManualMatch, Point) {
    opening_with(db, fixed_game("native-solo", "boosted")).await
}

async fn opening_with(db: &mut Client, mut game: ManualMatch) -> (Match, ManualMatch, Point) {
    let mut m: Match = serde_json::from_value(json!({
        "id":"seek", "seed":"native-solo", "title":"Timeline", "at":1,
        "revision":0, "branch":0, "head":0, "score":{},
        "seats":crate::native::matches::test_seats()
    }))
    .unwrap();
    let timing = Timing::manual();
    timing.configure(&mut game);
    m.track(&game);
    let tx = db.transaction().await.unwrap();
    m.insert(&tx).await.unwrap();
    let point = m.record(&tx, &game, -1, None, None, timing).await.unwrap();
    tx.commit().await.unwrap();
    (m, game, point)
}

async fn record(db: &mut Client) -> (Match, BTreeMap<i32, Original>) {
    let (mut m, mut game, mut point) = opening(db).await;

    let mut originals = BTreeMap::from([(m.head, Original::capture(&game, &point))]);
    let mut writes = Vec::new();
    let mut fork = None;
    for step in 0..100 {
        let side = game.trusted_game().side;
        let board = game.observation(side).unwrap();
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
    m.cold_position(&tx, m.head).await.unwrap();
    m.cold_position(&tx, 0).await.unwrap();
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
    let restored_choice = game.menu(side)[alternate].clone();
    let child = m
        .advance(
            &tx,
            &mut game,
            &previous,
            side,
            Input::Move(alternate.into()),
        )
        .await
        .unwrap_or_else(|e| panic!("branch {parent}, {side:?}, {restored_choice:?}: {e}"));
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
    let mut decisions = BTreeMap::new();
    let mut reads = Vec::new();
    for row in order {
        let rev: i32 = row.get(0);
        let start = Instant::now();
        let (game, point) = m.cold_position(&tx, rev).await.unwrap();
        reads.push(start.elapsed());
        originals[&rev].check(rev, &game, &point);
        if let Some(d) = &point.decision {
            decisions.insert(
                rev,
                SIDES.map(|side| {
                    let mut info = point.info(d, side);
                    info.free = m.can_take_back(&point, side);
                    info
                }),
            );
        }
    }
    timings("random position seek", reads);
    // Compare the lightweight reader to the full live-seat projections,
    // including receipts, fork selection and the reversible suffix.
    for side in SIDES {
        let actual = m.history(&tx, side, "history", &json!({})).await.unwrap();
        let mut free = true;
        let mut expected = Vec::new();
        for (rev, _) in branch.iter().skip(1).rev() {
            let info = &mut decisions.get_mut(rev).unwrap()[side as usize];
            free &= info.free;
            info.free = free;
            expected.push(json!(info));
        }
        expected.reverse();
        assert_eq!(
            actual["history"],
            json!(expected),
            "{} history",
            side.name()
        );
    }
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
        // The cache must not mask an edit to the requested step or its parent.
        m.position(db, dependent.map_or(victim, |(_, child)| child))
            .await
            .unwrap();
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
        // Exercise a corrupt edge behind the nearest independent checkpoint.
        let (m, originals) = PATCH_LIMIT.scope(16, record(&mut db)).await;
        seek(&mut db, &m, &originals).await;
        damage(&mut db, &m).await;
    })
    .await;
}
