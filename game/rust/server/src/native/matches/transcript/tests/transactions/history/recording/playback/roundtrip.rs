//! Independent replay consumer. Applies the public board-delta vocabulary
//! without any engine action lookup, then compares with uninterrupted play.
mod private_room;
use super::*;
use crate::native::matches::{
    bot, fixed_game, perspective, playback, test_seats,
    timeline::{Input, Point},
};
use flate2::{
    Compression,
    write::{GzEncoder, ZlibEncoder},
};
use std::io::Write;
use trace7_live::manual::Frame;

fn merge(target: &mut Value, changes: &Value) {
    for (key, value) in changes.as_object().unwrap() {
        if value.is_null() {
            target.as_object_mut().unwrap().remove(key);
        } else {
            target[key] = value.clone();
        }
    }
}

fn apply(board: &mut Value, delta: &Value) {
    if board.is_null() {
        *board = delta.clone();
        return;
    }
    for (key, value) in delta.as_object().unwrap() {
        match key.as_str() {
            "corp" | "runner" => merge(&mut board[key], value),
            "serverChanges" => {
                for (i, part) in value.as_object().unwrap() {
                    merge(&mut board["servers"][i.parse::<usize>().unwrap()], part);
                }
            }
            "logDrop" | "eventDrop" | "events" | "logMessages" => {}
            _ if value.is_null() => {
                board.as_object_mut().unwrap().remove(key);
            }
            _ => board[key] = value.clone(),
        }
    }
    for (name, trim) in [("events", "eventDrop"), ("logMessages", "logDrop")] {
        match delta.get(name) {
            Some(Value::Null) => {
                board.as_object_mut().unwrap().remove(name);
                continue;
            }
            Some(v)
                if name == "events" && delta.get(trim).is_none() || board.get(name).is_none() =>
            {
                board[name] = v.clone();
                continue;
            }
            _ => {}
        }
        if let Some(count) = delta[trim].as_u64() {
            board[name].as_array_mut().unwrap().drain(..count as usize);
        }
        if let Some(rest) = delta[name].as_array() {
            board[name].as_array_mut().unwrap().extend_from_slice(rest);
        }
    }
}

pub(in super::super) fn expand(entries: &Value) -> Vec<Value> {
    let mut board = Value::Null;
    entries
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            apply(&mut board, &e["board"]);
            board.clone()
        })
        .collect()
}

fn compact_views(tape: &Value) -> Vec<Value> {
    tape["views"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| playback::compact(v.clone()).unwrap())
        .collect()
}

fn originals(game: &ManualMatch, p: &Point) -> [Value; 4] {
    ["corp", "runner", "omni", "public"].map(|scope| {
        let mut v = p.perspective(scope).unwrap();
        if scope == "omni" {
            perspective::reveal_decks(game, &mut v);
            v["side"] = "corp".into();
        }
        playback::compact(v).unwrap()
    })
}

fn lines(boards: &[Value]) -> Vec<Value> {
    boards
        .iter()
        .flat_map(|v| {
            let mut copy = v.clone();
            playback::messages::expand(&mut copy).unwrap();
            copy["log"].as_array().unwrap().clone()
        })
        .collect()
}

fn gzip_size(bytes: &[u8]) -> usize {
    let mut z = GzEncoder::new(Vec::new(), Compression::default());
    z.write_all(bytes).unwrap();
    z.finish().unwrap().len()
}

async fn table(db: &mut Client) -> Session {
    recording_table(db, None).await
}

async fn recording_table(db: &mut Client, room: Option<&str>) -> Session {
    let mut seats = test_seats();
    for name in ["corp", "runner"] {
        seats[name]["deck"]["format"] = "starter".into();
    }
    Session::insert(
        db,
        "playback-size",
        fixed_game("playback-size", "starter"),
        json!({"seats":seats, "room":room}),
        Timing::manual(),
    )
    .await
}

async fn track_writes(db: &Client) {
    db.batch_execute("CREATE TABLE writes (rev int,len int,kind text);
    CREATE TABLE boards (rev int,frame bytea);
    CREATE FUNCTION remember() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
        INSERT INTO writes VALUES(NEW.rev,octet_length(NEW.frame),TG_OP);
        RETURN NEW;
    END $$;
    CREATE TRIGGER arrivals AFTER INSERT OR UPDATE ON native_steps FOR EACH ROW EXECUTE FUNCTION remember()").await.unwrap();
}

fn no_controls(board: &Value) {
    for name in [
        "actions",
        "nextAction",
        "nextActions",
        "responses",
        "prepare",
        "prepared",
        "prompt",
        "promptMessage",
        "window",
        "stops",
        "log",
        "menu",
        "identityAbility",
        "selected",
        "pickHint",
        "pickGroup",
        "effectChoices",
        "reason",
    ] {
        assert!(board.get(name).is_none(), "{name}");
    }
}

async fn verify_sizes(db: &Client, count: usize) {
    let rows = db
        .query(
            "SELECT s.rev,s.parent,octet_length(s.frame),w.len,w.kind,
        pg_column_size(s.frame),octet_length(b.frame),pg_column_size(b.frame)
        FROM native_steps s JOIN writes w USING (rev) JOIN boards b USING (rev) ORDER BY s.rev",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), count);
    let mut sizes = [0; 4];
    for (i, row) in rows.into_iter().enumerate() {
        assert_eq!(row.get::<_, i32>(0), i as i32);
        assert_eq!(row.get::<_, i32>(1), i as i32 - 1);
        assert_eq!(row.get::<_, i32>(2), row.get::<_, i32>(3));
        assert_eq!(row.get::<_, String>(4), "INSERT");
        for (slot, k) in [2, 5, 6, 7].into_iter().enumerate() {
            sizes[slot] += row.get::<_, i32>(k);
        }
    }
    assert!(sizes[0] * 2 < sizes[2], "{sizes:?}");
    assert!(sizes[1] * 2 < sizes[3], "{sizes:?}");
}

async fn compare(p: &Peer, s: &Session, seat: &str, expected: &[Value]) -> Value {
    let tape = replay(p, s, seat).await;
    let old = p
        .send("replay", json!({"match":s.0,"perspective":seat}))
        .await;
    let bytes = serde_json::to_vec(&tape).unwrap();
    let full = serde_json::to_vec(&old).unwrap();
    assert!(
        bytes.len() * 2 < full.len(),
        "{seat}: {} v {}",
        bytes.len(),
        full.len()
    );
    assert!(gzip_size(&bytes) < gzip_size(&full), "{seat}");
    let steps = tape["steps"].as_array().unwrap();
    let legacy = steps
        .iter()
        .enumerate()
        .filter_map(|(i, row)| {
            let m = &row["move"];
            (m["kind"] == "legacy").then_some((i, m))
        })
        .collect::<Vec<_>>();
    assert!(
        legacy.is_empty(),
        "{seat} moves missing typed facts: {legacy:#?}"
    );
    for row in steps {
        let m = &row["move"];
        assert!(m["kind"].is_string(), "missing playback move {m}");

        if seat != "omni" && m["actor"].is_string() && m["actor"] != seat {
            assert_eq!(*m, json!({"kind":"private","actor":m["actor"]}));
        }
        no_controls(&row["board"]);
    }
    let decoded = expand(&tape["steps"]);
    let expanded = compact_views(&old);
    assert_eq!(decoded.len(), expected.len());
    assert_eq!(expanded.len(), expected.len());
    for (i, actual) in decoded.iter().enumerate() {
        assert_eq!(actual, &expected[i], "{seat} live {i}");
        assert_eq!(actual, &expanded[i], "{seat} compatibility {i}");
    }
    assert_eq!(lines(&decoded), lines(&expanded));
    assert_eq!(tape, replay(p, s, seat).await);
    tape
}

// playback:75
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn each_parent_delta_restores_every_view_and_a_pinned_finish_outlives_the_next_fork() {
    // Sharing a room closes rewind. Exercise both permission states with
    // the same deal and preserve the full per-frame comparison for each.
    roundtrip(false).await;
    roundtrip(true).await;
}

async fn roundtrip(shared: bool) {
    testdb::replicas(move |mut db, left, right| {
        Box::pin(async move {
            let c = left.peer("first").await;
            let r = left.peer("second").await;
            let staff = admin(&db, left.peer("staff").await).await;
            track_writes(&db).await;
            db.execute(
                "UPDATE accounts SET auto_share_replay=$1 WHERE owner IN ('first','second')",
                &[&shared],
            )
            .await
            .unwrap();
            let s = recording_table(&mut db, Some("playback-room")).await;
            let mut m = get_match(&db, &s).await;
            let (mut game, mut point) = m.position(&db, 0).await.unwrap();
            let mut seen = vec![];
            let mut fork = None;
            loop {
                let rev = m.head;
                let current = originals(&game, &point);
                let bytes = stored(&db, &s, rev).await;
                assert_eq!(Frame::is_delta(&bytes), rev != 0);
                let mut full = ZlibEncoder::new(Vec::new(), Compression::default());
                serde_json::to_writer(&mut full, &current).unwrap();
                db.execute(
                    "INSERT INTO boards VALUES($1,$2)",
                    &[&rev, &full.finish().unwrap()],
                )
                .await
                .unwrap();
                let fresh = get_match(&db, &s).await;
                for field in [
                    "frame",
                    "boards",
                    "menu",
                    "actions",
                    "prompt",
                    "promptMessage",
                    "program",
                    "pieces",
                ] {
                    assert!(
                        !serde_json::to_value(&fresh)
                            .unwrap()
                            .as_object()
                            .unwrap()
                            .contains_key(field)
                    );
                }
                let cold = fresh.historical_point(&db, rev).await.unwrap();
                assert_eq!(cold.parent, rev - 1);
                for seat in ["corp", "runner", "omni", "public"] {
                    assert_eq!(
                        cold.perspective(seat).unwrap(),
                        point.perspective(seat).unwrap(),
                        "{seat} / {rev}"
                    );
                }
                let (reopened, p) = fresh.position(&db, rev).await.unwrap();
                assert_eq!(
                    serde_json::to_value(reopened.trusted_game()).unwrap(),
                    serde_json::to_value(game.trusted_game()).unwrap()
                );
                for seat in SIDES {
                    assert_eq!(reopened.menu(seat), game.menu(seat));
                    assert_eq!(
                        fresh.snapshot(&reopened, &p, seat),
                        m.snapshot(&game, &point, seat)
                    );
                }
                if rev == 35 {
                    fork = Some(SIDES.map(|seat| m.snapshot(&game, &point, seat)));
                }
                if matches!(rev, 31 | 65) {
                    m = fresh;
                    game = reopened;
                    point = p;
                }
                seen.push(current);
                if m.winner.is_some() {
                    break;
                }
                let seat = game.trusted_game().side;
                let decision = if rev == 80 {
                    Input::Concede
                } else {
                    let index = bot::choose(&game.observation(seat).unwrap(), 1).unwrap();
                    Input::pick(&game, seat, index)
                };
                let tx = db.transaction().await.unwrap();
                point = m
                    .advance_one(&tx, &mut game, &point, seat, decision)
                    .await
                    .unwrap();
                m.persist(&tx).await.unwrap();
                tx.commit().await.unwrap();
            }
            assert!(seen.len() >= 66);
            verify_sizes(&db, seen.len()).await;
            let finish = s.watch(&c).await;
            let winner = m.winner.unwrap().winning_side().unwrap();
            assert_eq!(finish["brief"]["shared"], shared);
            if !shared {
                for seat in ["runner", "omni"] {
                    c.reject(
                        "replay",
                        json!({"match":s.0,"perspective":seat,"formatVersion":3}),
                        "share",
                    )
                    .await;
                }
            }
            for (i, seat) in ["corp", "runner", "omni"].into_iter().enumerate() {
                if !shared && seat == "omni" {
                    continue;
                }
                let frames = seen.iter().map(|row| row[i].clone()).collect::<Vec<_>>();
                let owner = if seat == "runner" { &r } else { &c };
                compare(&right.resume(owner), &s, seat, &frames).await;
                if seat != "omni" {
                    let log = if i == 0 { &c } else { &r }
                        .send("log", s.stamp(&finish, json!({})))
                        .await;
                    assert_eq!(log, Value::Array(lines(&frames)));
                }
            }
            if shared {
                c.reject("rewind", s.stamp(&finish, json!({"to":35})), "shared")
                    .await;
                return;
            }
            let request = report_position(&s, &c, &finish).await;
            let pinned = staff.send("adminReplay", request.clone()).await;
            assert_eq!(pinned["reportedMove"], seen.len() - 1);
            c.send("rewind", s.stamp(&finish, json!({"to":35}))).await;
            if s.watch(&r).await["rewind"].is_object() {
                agree(&r, &s).await;
            }
            let restored = fork.unwrap();
            for (p, v) in [(&c, &restored[0]), (&r, &restored[1])] {
                fresh(&s.watch(&right.resume(p)).await, v);
            }
            s.act(if winner == Corp { &c } else { &r }, "concede").await;
            let child = head(&db, &s).await;
            assert!(Frame::is_delta(&stored(&db, &s, child).await));
            let fork = get_match(&db, &s).await;
            assert_eq!(fork.historical_point(&db, child).await.unwrap().parent, 35);
            let now = s.watch(&c).await;
            let page = c.send("log", s.stamp(&now, json!({"details":true}))).await;
            let path = page["steps"]
                .as_array()
                .unwrap()
                .iter()
                .map(|step| step["step"].as_i64().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(path, (0..=35).chain([i64::from(child)]).collect::<Vec<_>>());
            c.reject(
                "log",
                s.stamp(&now, json!({"details":true,"after":36})),
                "incomplete",
            )
            .await;
            let tape = replay(&c, &s, "corp").await;
            let branch = expand(&tape["steps"]);
            assert_eq!(branch.len(), 37);
            assert_eq!(branch.last().unwrap()["winner"], winner.other().name());
            assert_eq!(
                right.resume(&staff).send("adminReplay", request).await,
                pinned
            );
            alter(&db, &s, 1).await;
            assert!(fork.historical_point(&db, 1).await.is_err());
        })
    })
    .await;
}

fn page(s: &Session, current: &Value, through: i32, after: Option<i32>) -> Value {
    let mut query = s.stamp(current, json!({"details":true}));
    query["revision"] = through.into();
    if let Some(rev) = after {
        query["after"] = rev.into();
    }
    query
}

// playback:554
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_long_log_overlapping_two_pages_reconstructs_one_branch_with_and_without_preferences() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let _ = left.peer("second").await;
        let s = table(&mut db).await;
        let mut m = get_match(&db, &s).await;
        let (mut game, mut point) = m.position(&db, 0).await.unwrap();
        let tx = db.transaction().await.unwrap();
        for _ in 0..331 {
            point = m
                .advance_one(&tx, &mut game, &point, Corp, Input::hold(&point, Corp))
                .await
                .unwrap();
        }
        let through = m.head;
        for side in SIDES {
            let keep = game
                .menu(side)
                .iter()
                .position(|a| a == &Action::Keep)
                .unwrap();
            let input = Input::pick(&game, side, keep);
            point = m
                .advance_one(&tx, &mut game, &point, side, input)
                .await
                .unwrap();
        }
        let final_position = m
            .advance_one(&tx, &mut game, &point, Corp, Input::Concede)
            .await
            .unwrap();
        m.persist(&tx).await.unwrap();
        tx.commit().await.unwrap();
        let end = s.watch(&c).await;
        let views = compact_views(
            &c.send("replay", json!({"match":s.0,"perspective":"corp"}))
                .await,
        );
        assert_eq!(views.len(), m.head as usize + 1);
        let finished = originals(&game, &final_position);
        assert_eq!(views.last().unwrap(), &finished[0]);
        let replay = expand(&replay(&c, &s, "corp").await["steps"]);
        assert_eq!(replay.len(), 4);
        assert_eq!(lines(&replay), lines(&views));
        assert_eq!(replay[0], views[0]);
        assert_eq!(replay[1..], views[views.len() - 3..]);
        let resumed = right.resume(&c);
        let initial = resumed.send("log", page(&s, &end, through, None)).await;
        let tail = c.send("log", page(&s, &end, m.head, None)).await;
        assert_eq!(
            resumed.send("log", page(&s, &end, m.head, None)).await,
            tail
        );
        assert_eq!(
            resumed.send("log", page(&s, &end, through, None)).await,
            initial
        );
        assert_eq!(tail["steps"].as_array().unwrap().len(), 64);
        let prefix = c
            .send(
                "log",
                page(
                    &s,
                    &end,
                    tail["previous"]["step"].as_i64().unwrap() as i32,
                    Some(-1),
                ),
            )
            .await;
        assert!(prefix.get("previous").is_none());
        let mut current = Value::Null;
        let mut rev = 0;
        for page in [prefix, tail] {
            assert_eq!(page["previous"]["board"], current);
            for entry in page["steps"].as_array().unwrap() {
                assert_eq!(entry["step"], rev);
                apply(&mut current, &entry["board"]);
                let mut expected = views[rev].clone();
                for key in ["choices", "decklist"] {
                    expected.as_object_mut().unwrap().remove(key);
                }
                assert_eq!(current, expected, "{rev}");
                rev += 1;
            }
        }
        assert_eq!(rev, views.len());
        let transcript = c.send("log", s.stamp(&end, json!({}))).await;
        assert_eq!(transcript, Value::Array(lines(&views)));
    })
    .await;
}

// playback:369
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_one_step_corruption_cannot_disclose_the_mandatory_draw_even_after_it_leaves_hq() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let mut seats = test_seats();
        for name in ["corp", "runner"] {
            seats[name]["deck"]["format"] = "starter".into();
        }
        let (seed, game) = (0..64)
            .find_map(|i| {
                let seed = format!("mandatory-ice-{i}");
                let game = fixed_game(&seed, "starter");
                (game.trusted_game().corp.deck.first()?.id.card().kind
                    == trace7_live::manual::Kind::Ice)
                    .then_some((seed, game))
            })
            .expect("opening with an ice for the mandatory draw");
        let s = Session::insert(
            &mut db,
            &seed,
            game,
            json!({"seats":seats}),
            Timing::manual(),
        )
        .await;
        s.act(&c, "keep").await;
        s.act(&r, "keep").await;
        while s.watch(&c).await["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["kind"] != "credit")
        {
            let v = s.watch(&c).await;
            assert!(head(&db, &s).await < 9);
            let p = if v["view"]["decision"] == "corp" {
                &c
            } else {
                &r
            };
            s.act(p, "continue").await;
        }
        let before = s.watch(&c).await;
        let rev = head(&db, &s).await;
        let last = before["view"]["corp"]["hand"]
            .as_array()
            .unwrap()
            .last()
            .unwrap();
        assert!(last["id"].is_string());
        let install = before["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["card"] == last["uid"] && a["server"] == "hq")
            .unwrap_or_else(|| panic!("{last}"));
        c.send("move", s.stamp(&before, json!({"key":install["key"]})))
            .await;
        s.act(&c, "concede").await;
        let clean = replay(&r, &s, "runner").await;
        let boards = expand(&clean["steps"]);
        let hand = boards[rev as usize]["corp"]["hand"].as_array().unwrap();
        assert_eq!(hand.len(), 6);
        assert!(hand.iter().all(|c| c.get("id").is_none()));
        assert_eq!(
            boards[rev as usize + 1]["corp"]["hand"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
        let m = get_match(&db, &s).await;
        let position = m.historical_point(&db, rev).await.unwrap();
        let parent = m.historical_point(&db, position.parent).await.unwrap();
        let binding = m.binding(rev);
        let (mut game, facts) = binding.read_step::<Value>(position.test_frame()).unwrap();
        let mut state = game.trusted_game().clone();
        // Construct an alternative position with real disclosure rights,
        // as if this Runner had already accessed the mandatory draw.
        let uid = state.corp.hand.last().unwrap().uid;
        trace7_rules::run::start(&mut state, "hq", None, trace7_live::manual::cards::Run::ANY)
            .unwrap();
        state.run.as_mut().unwrap().breach.first_hq = Some(uid);
        // Choose the mandatory draw but let the actual breach authorize it.
        // Selecting a candidate by itself must not create a disclosure.
        for _ in 0..16 {
            if state
                .run
                .as_ref()
                .is_some_and(|r| r.breach.access == Some(uid))
            {
                break;
            }
            state.apply(trace7_rules::Action::Continue).unwrap();
        }
        assert_eq!(state.run.as_ref().unwrap().breach.access, Some(uid));
        state.generation = 0;
        game = ManualMatch::opened(state);
        let alternative = trace7_live::manual::board(&game, Runner);
        let shown = alternative["corp"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c.get("id"))
            .collect::<Vec<_>>();
        assert_eq!(shown, [&last["id"]]);
        let (changed, _) = binding
            .save_step(&game, &facts, Some(parent.test_frame()))
            .unwrap();
        let original = stored(&db, &s, rev).await;
        replace(&db, &s, rev, &changed).await;
        // Even a validly signed alternative cannot be spliced into the
        // authentic suffix, which names its parent by MAC as well as step.
        for (p, seat) in [(&r, "runner"), (&c, "corp")] {
            right
                .resume(p)
                .reject(
                    "replay",
                    json!({"match":s.0,"perspective":seat,"formatVersion":3}),
                    ARCHIVE,
                )
                .await;
        }
        db.execute(
            "UPDATE native_matches SET data=data - 'scorecard' WHERE id=$1",
            &[&s.0],
        )
        .await
        .unwrap();
        c.reject("matchTotals", json!({"match":s.0,"branch":0}), ARCHIVE)
            .await;
        replace(&db, &s, rev, &original).await;
        assert_eq!(replay(&right.resume(&r), &s, "runner").await, clean);
    })
    .await;
}

// playback:495
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn warm_replicas_verify_their_adjacent_pair_and_cold_recovery_folds_all_missed_deltas() {
    use crate::native::matches::Match;
    testdb::replicas(|db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session(starter(&c, &r).await);
        let peer = right.resume(&c);
        let mut current = s.watch(&c).await;
        for rev in 1..=75 {
            let (writer, reader) = if rev % 2 == 1 && rev <= 64 || rev == 75 {
                (&peer, &c)
            } else {
                (&c, &peer)
            };
            writer
                .send("move", s.stamp(&current, json!({"key":"hold"})))
                .await;
            let next = s
                .watch(if rev == 73 || rev == 74 {
                    writer
                } else {
                    reader
                })
                .await;
            assert_eq!(next["step"], rev);
            let m = get_match(&db, &s).await;
            let (_, point) = m.position(&db, rev).await.unwrap();
            assert_eq!(point.parent, rev - 1);
            assert_eq!(point.decision.unwrap().by, Corp);
            current = next;
        }
        // No warmer may authorize the next choice from memory alone. Within
        // one process verified ancestry is shared by independent connections.
        let original = alter(&db, &s, 73).await;
        assert_eq!(s.watch(&c).await, current);
        Match::forget_cached_heads(&s.0);
        c.reject("watch", json!({"match":s.0}), ARCHIVE).await;
        replace(&db, &s, 73, &original).await;
        assert_eq!(s.watch(&c).await, current);
        for rev in [76, 77] {
            peer.send("move", s.stamp(&current, json!({"key":"hold"})))
                .await;
            current = s.watch(&c).await;
            assert_eq!(current["step"], rev);
        }
    })
    .await;
}
