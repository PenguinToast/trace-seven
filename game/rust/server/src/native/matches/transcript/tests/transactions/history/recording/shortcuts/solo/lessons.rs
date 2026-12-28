//! Exercise signed guided choices through ordinary command dispatch.
//! Each cue can be refreshed, branched, or advanced on another node.
use super::super::super::playback::roundtrip::expand;
use super::*;

fn instruction(state: &Value) -> &Value {
    let hint = &state["instruction"];
    assert!(
        hint["key"].is_string(),
        "no instruction at {} ({})",
        state["view"]["phase"],
        state["step"]
    );
    offer(state, |a| a["key"] == hint["key"])
}
fn alternative<'a>(state: &'a Value, kind: &str) -> Option<&'a Value> {
    let keys = state["instruction"]["alternatives"].as_array()?;
    actions(state)
        .iter()
        .find(|a| a["kind"] == kind && keys.contains(&a["key"]))
}
async fn choose(s: &Session, p: &Peer, state: &Value, action: &Value) -> Value {
    p.send("move", s.stamp(state, json!({"key":action["key"]})))
        .await;
    settle(s, p).await
}
async fn follow(s: &Session, p: &Peer, state: &Value) -> Value {
    choose(s, p, state, instruction(state)).await
}
fn rewound(now: &Value, prior: &Value) {
    fresh(now, prior);
    let rebind = |key: &mut Value| {
        let i = actions(prior)
            .iter()
            .position(|a| a["key"] == *key)
            .expect("lesson key must refer to a visible action");
        *key = actions(now)[i]["key"].clone();
    };
    let mut expected = prior["instruction"].clone();
    rebind(&mut expected["key"]);
    if let Some(options) = expected
        .get_mut("alternatives")
        .and_then(Value::as_array_mut)
    {
        options.iter_mut().for_each(rebind);
        // The wire order is lexical. Signing on a new branch can reverse it.
        options.sort_unstable_by(|a, b| a.as_str().unwrap().cmp(b.as_str().unwrap()));
    }
    assert_eq!(now["instruction"], expected);
}
fn hq(state: &Value) -> &Value {
    state["view"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hq")
        .unwrap()
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_first_run_records_the_prelude_and_final_steal_then_rewinds_the_lesson() {
    testdb::replicas(|_, node, _| async move {
        let p = node.peer("learner").await;
        let s = start(
            &p,
            json!({"side":"runner","runId":"lessons","lesson":"firstRun","level":0}),
        )
        .await;
        let opening = s.watch(&p).await;
        assert_eq!(opening["view"]["decision"], "runner");
        assert_eq!(opening["view"]["runner"]["clicks"], 4);
        assert_eq!(opening["instruction"]["number"], 1);
        assert_eq!(opening["instruction"]["total"], 3);
        assert_eq!(instruction(&opening)["server"], "hq");
        assert!(
            opening["view"]["corp"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["id"] == "offworld_office")
        );
        let mut state = opening.clone();
        for _ in 0..3 {
            state = follow(&s, &p, &state).await;
        }
        assert_eq!(state["view"]["runner"]["points"], 2);
        assert_eq!(state["brief"]["winner"], "runner");
        let request = json!({"match":s.0,"perspective":"runner","formatVersion":3,"stats":true});
        let tape = p.send("replay", request.clone()).await;
        assert_eq!(tape["opponentClicks"]["basicCredit"], 3);
        let views = expand(&tape["steps"]);
        let mut steals = std::collections::BTreeMap::new();
        for (step, v) in views.iter().enumerate() {
            for event in v["events"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| e["kind"] == "steal" && e["side"] == "runner")
            {
                steals
                    .entry(event["eventId"].as_str().unwrap())
                    .or_insert(step);
            }
        }
        assert_eq!(steals.len(), 1);
        assert_eq!(steals.values().next().copied(), Some(views.len() - 1));
        rewind(&s, &p, &opening["brief"]["revision"]).await;
        p.reject("replay", request, "Complete the match").await;
        let restored = s.watch(&p).await;
        rewound(&restored, &opening);
        assert_eq!(restored["view"]["runner"]["points"], 0);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn runner_guidance_reopens_after_loss_and_free_play_closes_only_the_opposite_hand() {
    testdb::replicas(|_, left, right| async move {
        let p = left.peer("learner").await;
        let s = start(
            &p,
            json!({"side":"runner","chapter":1,"level":0,"runId":"lessons"}),
        )
        .await;
        let first = settle(&s, &p).await;
        assert_eq!(first["brief"]["lesson"], "runnerIntro");
        assert!(first.get("opponentDecklist").is_none());
        assert_eq!(first["instruction"]["number"], 1);
        assert_eq!(first["openHands"], true);
        assert_eq!(first["lessonBoard"], json!([]));
        let corp = &first["view"]["corp"];
        assert!(
            corp["hand"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["id"] == "superconducting_hub")
        );
        assert!(corp.get("deckOrder").is_none());
        assert!(
            first["view"]["servers"]
                .as_array()
                .unwrap()
                .iter()
                .all(|site| site["ice"] == json!([]))
        );
        let attack = follow(&s, &p, &first).await;
        assert_eq!(attack["instruction"]["number"], 2);
        assert_eq!(
            attack["lessonBoard"],
            json!(["hq", "ice", "clicks", "credits", "bothCredits"])
        );
        assert!(hq(&attack)["ice"][0].is_object() && hq(&attack)["ice"][0].get("id").is_none());
        let corp = &attack["view"]["corp"];
        assert!(
            corp["hand"]
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c["id"].is_string() && c["id"] != "superconducting_hub")
        );
        assert!(corp["discard"][0].is_object() && corp["discard"][0].get("id").is_none());
        let approach = follow(&s, &p, &attack).await;
        assert_eq!(approach["instruction"]["number"], 3);
        assert_eq!(hq(&approach)["ice"][0]["id"], "palisade");
        assert_eq!(approach["view"]["runner"]["clicks"], 3);
        s.act(&p, "concede").await;
        assert_eq!(s.watch(&p).await["brief"]["winner"], "corp");
        rewind(&s, &p, &attack["brief"]["revision"]).await;
        let back = s.watch(&p).await;
        rewound(&back, &attack);
        assert_eq!(back["lessonBoard"], attack["lessonBoard"]);
        invalid(&p, s.stamp(&attack, json!({"key":instruction(&attack)["key"]}))).await;
        follow(&s, &p, &back).await;
        let p = right.resume(&p);
        let resumed = s.watch(&p).await;
        rewound(&resumed, &replayed(&resumed, &approach));
        assert_eq!(resumed["lessonBoard"], approach["lessonBoard"]);
        command(&s, &p, "free-play").await;
        let free = s.watch(&p).await;
        assert_eq!(free["independent"], true);
        assert!(free.get("instruction").is_none());
        assert_ne!(free["openHands"], true);
        assert!(free.get("lessonBoard").is_none());
        assert_eq!(free["view"], closed(&resumed));
        s.act(&p, "continue").await;
        assert_eq!(s.watch(&p).await["view"]["mission"]["progress"], json!([0]));
        let normal = start(
            &p,
            json!({"side":"runner","chapter":1,"level":0,"runId":"second-shift-test","guided":true}),
        )
        .await;
        let opening = settle(&normal, &p).await;
        assert!(opening["brief"].get("lesson").is_none());
        assert!(opening.get("instruction").is_none());
        assert_ne!(opening["openHands"], true);
        assert!(
            opening["view"]["corp"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c.get("id").is_none())
        );
        normal.act(&p, "mulligan").await;
        let next = settle(&normal, &p).await;
        assert_eq!(next["view"]["mission"]["id"], "receipt");
        assert!(next.get("instruction").is_none());
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn palisade_retries_keep_the_archives_cue_and_reserve_a_final_click_for_the_run() {
    testdb::replicas(|_, node, _| async move {
        let p = node.peer("learner").await;
        let s = start(
            &p,
            json!({"side":"runner","runId":"lessons","lesson":"runnerIntro","level":0}),
        )
        .await;
        let mut state = settle(&s, &p).await;
        for _ in 0..80 {
            if instruction(&state)["server"] == "archives" {
                break;
            }
            state = follow(&s, &p, &state).await;
        }
        assert_eq!(instruction(&state)["server"], "archives");
        let gain = alternative(&state, "credit").unwrap();
        let funded = choose(&s, &p, &state, gain).await;
        assert_eq!(
            funded["instruction"]["number"],
            state["instruction"]["number"]
        );
        assert_eq!(
            funded["view"]["runner"]["credits"],
            state["view"]["runner"]["credits"].as_i64().unwrap() + 1
        );
        state = follow(&s, &p, &funded).await;
        let number = state["instruction"]["number"].clone();
        for clicks in [2, 1] {
            assert_eq!(state["view"]["runner"]["clicks"], clicks);
            state = choose(&s, &p, &state, alternative(&state, "continue").unwrap()).await;
            assert!(state["view"].get("run").is_none());
            assert_eq!(instruction(&state)["server"], "archives");
            assert_eq!(state["instruction"]["number"], number);
            state = follow(&s, &p, &state).await;
            assert_eq!(state["instruction"]["number"], number);
        }
        assert_eq!(state["view"]["runner"]["clicks"], 0);
        assert!(alternative(&state, "continue").is_none());
        assert_eq!(instruction(&state)["id"], "cleaver");
        rewind(&s, &p, &funded["brief"]["revision"]).await;
        state = settle(&s, &p).await;
        rewound(&state, &funded);
        while state["view"]["runner"]["clicks"].as_i64().unwrap() > 1 {
            state = choose(&s, &p, &state, alternative(&state, "credit").unwrap()).await;
        }
        assert!(alternative(&state, "credit").is_none());
        for _ in 0..80 {
            if !state["brief"]["winner"].is_null() {
                break;
            }
            state = follow(&s, &p, &state).await;
        }
        assert_eq!(state["brief"]["winner"], "runner");
        assert_eq!(state["view"]["runner"]["credits"], 3);
    })
    .await;
}

fn grip(s: &Value) -> &[Value] {
    s["view"]["runner"]["hand"].as_array().unwrap()
}
async fn break_once(s: &Session, p: &Peer, other: &Peer, before: &Value) -> Value {
    let line = offer(before, |a| {
        a["id"] == "carmen" && a["breakQuote"].is_object()
    });
    assert!(
        before["instruction"]["alternatives"]
            .as_array()
            .unwrap()
            .contains(&line["key"])
    );
    p.reject(
        "move",
        s.stamp(before, json!({"key":line["key"]})),
        "Select subroutines",
    )
    .await;
    let ice = &line["breakQuote"]["ice"];
    let defender = before["view"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|site| site["ice"].as_array().unwrap())
        .find(|d| d["uid"] == *ice)
        .unwrap();
    let row = defender["subs"][0]["rowId"].as_str().unwrap();
    p.send(
        "move",
        s.stamp(
            before,
            json!({"key":format!("break/{}",line["key"].as_str().unwrap()),"breakPlan":{"ice":ice,"subs":[row]}}),
        ),
    )
    .await;
    let p = other;
    let partial = settle(s, p).await;
    assert_eq!(
        partial["instruction"]["number"],
        before["instruction"]["number"]
    );
    assert_eq!(partial["view"]["runner"]["credits"], 2);
    s.act(p, "continue").await;
    let past = settle(s, p).await;
    assert_eq!(
        past["instruction"]["number"],
        before["instruction"]["number"].as_i64().unwrap() + 1
    );
    assert_eq!(
        past["view"]["corp"]["credits"],
        before["view"]["corp"]["credits"].as_i64().unwrap() + 1
    );
    assert_eq!(grip(&past).len(), grip(before).len());
    rewind(s, p, &partial["brief"]["revision"]).await;
    rewound(&settle(s, p).await, &partial);
    rewind(s, p, &before["brief"]["revision"]).await;
    let retry = settle(s, p).await;
    rewound(&retry, before);
    s.act(p, "continue").await;
    let hit = settle(s, p).await;
    assert_eq!(hit["instruction"]["number"], past["instruction"]["number"]);
    assert_eq!(hit["view"]["runner"]["credits"], 3);
    assert_eq!(grip(&hit).len(), grip(before).len() - 1);
    hit
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn breaker_lesson_rejects_unsafe_discards_and_accepts_a_different_plan_after_rewind() {
    testdb::replicas(|_, left, right| async move {
        let mut p = left.peer("learner").await;
        let mut request =
            json!({"side":"runner","runId":"lessons","lesson":"runnerBreakers","level":0,"chapter":1});
        p.reject("solo", request.clone(), "No lesson").await;
        request.as_object_mut().unwrap().remove("chapter");
        let s = start(&p, request).await;
        let mut state = settle(&s, &p).await;
        assert_eq!(state["brief"]["lesson"], "runnerBreakers");
        assert!(state["brief"].get("chapter").is_none());
        assert_eq!(state["view"]["mission"]["id"], "receipt");
        let (mut discarded, mut practiced) = (false, false);
        for _ in 0..160 {
            if state["brief"]["winner"].is_string() {
                break;
            }
            let key = instruction(&state)["key"].as_str().unwrap();
            if state["instruction"]["keep"].is_array() {
                let copies = |id: &str| {
                    grip(&state)
                        .iter()
                        .filter(|c| c["id"] == id)
                        .map(|c| c["uid"].clone())
                        .collect::<Vec<_>>()
                };
                let discard = |cards: Vec<Value>| {
                    s.stamp(&state, json!({"key":format!("discard/{key}"),"discards":cards}))
                };
                p.reject("move", discard(copies("carmen")), "Keep at least one")
                    .await;
                let unchanged = s.watch(&p).await;
                assert_eq!(unchanged["instruction"], state["instruction"]);
                assert_eq!(unchanged["view"], state["view"]);
                p.send(
                    "move",
                    discard(vec![copies("carmen")[0].clone(), copies("unity")[0].clone()]),
                )
                .await;
                discarded = true;
            } else if state["instruction"]["practice"] == true && !practiced {
                let peer = right.resume(&p);
                state = break_once(&s, &p, &peer, &state).await;
                p = peer;
                practiced = true;
                continue;
            } else {
                p.send("move", s.stamp(&state, json!({"key":key}))).await;
            }
            state = settle(&s, &p).await;
        }
        assert!(discarded && practiced);
        assert_eq!(state["brief"]["winner"], "runner");
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_flatline_can_be_rewound_to_the_last_instruction_and_played_again() {
    testdb::replicas(|_, node, _| async move {
        let p = node.peer("learner").await;
        let s = start(
            &p,
            json!({"side":"corp","chapter":7,"runId":"lessons","level":0}),
        )
        .await;
        let mut state = settle(&s, &p).await;
        let mut before = state.clone();
        for _ in 0..100 {
            if state["brief"]["winner"].is_string() {
                break;
            }
            before = state;
            state = follow(&s, &p, &before).await;
        }
        assert_eq!(state["brief"]["winner"], "corp");
        assert_eq!(state["brief"]["winCondition"], "flatline");
        let history = s.history(&p).await;
        let to = &history.last().unwrap()["rev"];
        assert_eq!(*to, before["brief"]["revision"]);
        rewind(&s, &p, to).await;
        let restored = s.watch(&p).await;
        assert!(restored["brief"].get("winner").is_none());
        assert!(restored["brief"].get("winCondition").is_none());
        rewound(&restored, &before);
        let done = follow(&s, &p, &restored).await;
        assert_eq!(done["view"], replayed(&done, &state)["view"]);
    })
    .await;
}

// rewindHistory:50
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn repeated_practice_undo_keeps_the_archives_lesson_cursor_across_warm_and_cold_forks() {
    use crate::native::matches::Match;
    testdb::replicas(|db, node, other| async move {
        let p = node.peer("learner").await;
        let s = start(
            &p,
            json!({"side":"runner","runId":"lessons","lesson":"runnerIntro","level":0}),
        )
        .await;
        let mut state = settle(&s, &p).await;
        for _ in 0..80 {
            if instruction(&state)["server"] == "archives" {
                break;
            }
            state = follow(&s, &p, &state).await;
        }
        assert_eq!(instruction(&state)["server"], "archives");
        let pos = state["instruction"]["number"].clone();
        let cue_steps = saved(&db, &s).await["lessonSteps"].clone();
        let practice = state["step"].as_i64().unwrap();
        state = choose(&s, &p, &state, alternative(&state, "credit").unwrap()).await;
        let discarded = state["step"].as_i64().unwrap();
        s.act(&p, "undo").await;
        let mut kept = vec![];
        for cold in [false, true] {
            let state = settle(&s, &p).await;
            let once = choose(&s, &p, &state, alternative(&state, "credit").unwrap()).await;
            let repeat = once["step"].as_i64().unwrap();
            assert!(repeat > discarded);
            kept.push(repeat);
            choose(&s, &p, &once, alternative(&once, "credit").unwrap()).await;
            let peer = other.resume(&p);
            let active = if cold {
                Match::forget_cached_heads(&s.0);
                &peer
            } else {
                &p
            };
            s.act(active, "undo").await;
            let restored = settle(&s, active).await;
            assert_eq!(restored["step"], repeat);
            assert_eq!(restored["instruction"]["number"], pos);
            assert_eq!(instruction(&restored)["server"], "archives");
            assert_eq!(saved(&db, &s).await["lessonSteps"], cue_steps);
            // Native retries remain ordinary surviving branch links, without
            // an additional list of repeated revision numbers in the save.
            let mut at = repeat;
            for rev in kept.iter().rev() {
                assert_eq!(*rev, at);
                let parent: i32 = db
                    .query_one(
                        "SELECT parent FROM native_steps WHERE id=$1 AND rev=$2",
                        &[&s.0, &(at as i32)],
                    )
                    .await
                    .unwrap()
                    .get(0);
                at = i64::from(parent);
            }
            assert_eq!(at, practice);
        }
    })
    .await;
}
