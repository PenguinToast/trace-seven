//! The author, opponent and solver must agree even across independent
//! processes, a checked JSON round trip and a branch replacement.
use super::{super::catalog, session::*};
use crate::native::matches;
use std::collections::BTreeSet;
use trace7_live::manual::Side;

fn sample(side: Side) -> Value {
    let mut p = matches::sample_position(side);
    p["id"] = format!("opening-{}", side.name()).into();
    p["hints"] = json!(["Watch the remote.", "Use the first opening."]);
    p["insight"] = "Make the last click count.".into();
    p["active"] = json!(side.other());
    p["clicks"] = json!(1);
    p
}
fn inspect(p: &Value, fields: Value) -> Value {
    let mut input = json!({"mode":"record"});
    input
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    let result = matches::author_play(&input, p.clone()).unwrap();
    assert!(result["error"].is_null(), "{}", result["error"]);
    result
}
fn capture(p: &Value) -> Value {
    inspect(p, json!({"capture":true}))
}
fn option(offer: &Value, predicate: impl Fn(&Value) -> bool) -> Value {
    offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| predicate(row))
        .unwrap_or_else(|| panic!("missing option {}", offer["options"]))["move"]
        .clone()
}
// This fixture plays the same visible moves in the editor and in the
// published puzzle. The solver never receives the author's private selector.
fn opening_key(view: &Value, kind: &str) -> Value {
    let mut choices = view["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| match kind {
            "run" => a["kind"] == "run" && a["server"] == "remote1",
            "steal" => a["access"] == "steal" && a["creditCost"] == 0,
            _ => a["kind"] == kind,
        });
    let action = choices.next().unwrap_or_else(|| panic!("missing {kind}"));
    assert!(choices.next().is_none(), "ambiguous {kind}");
    action["key"].clone()
}
fn record_line(p: &mut Value, mut r: Value, kinds: &[&str]) {
    for &kind in kinds {
        let view = &r["view"];
        assert_eq!(
            matches::puzzle_turn(view, p["side"].as_str().unwrap()).unwrap(),
            i64::from(kind != "rez")
        );
        let key = opening_key(view, kind);
        r = inspect(p, json!({"action":{"key":key}}));
        p["moves"] = r["moves"].clone();
    }
    assert_eq!(r["verified"], true);
}
async fn import(db: &Client, p: &Value) -> bool {
    catalog::import(db, p, &mut BTreeSet::new()).await.unwrap()
}
async fn play_line(peer: &Peer, id: &Value, side: &str, moves: &[Value]) -> Value {
    for step in moves {
        let state = until_solver(peer, id, side).await;
        submit(peer, &state, step).await;
    }
    until_solver(peer, id, side).await
}
async fn rewind(peer: &Peer, state: &Value, to: &Value, restart: bool) {
    let mut fields = stamp(state);
    fields["to"] = to.clone();
    if restart {
        fields["restart"] = true.into();
    }
    peer.send("rewind", fields).await;
}
async fn demo(peer: &Peer, id: &Value) -> Value {
    peer.send("puzzleSolution", json!({"match":id,"formatVersion":1}))
        .await
}

/// Retrying a puzzle replays its opponent's opening as new actions on the
/// new branch. Compare the complete causal graph modulo a bijection of its
/// newly issued event handles, including every reference to those handles.
fn retried_opening(current: &Value, prior: &Value) {
    use std::collections::{HashMap, HashSet};
    fn replace(v: &mut Value, ids: &HashMap<&str, &str>) {
        match v {
            Value::String(id) => {
                if let Some(&fresh) = ids.get(id.as_str()) {
                    *id = fresh.to_owned();
                }
            }
            Value::Array(rows) => rows.iter_mut().for_each(|r| replace(r, ids)),
            Value::Object(fields) => fields.values_mut().for_each(|r| replace(r, ids)),
            _ => (),
        }
    }
    let mut ids = HashMap::new();
    let mut unique = HashSet::new();
    let from = prior["events"].as_array().unwrap();
    let to = current["events"].as_array().unwrap();
    assert_eq!(from.len(), to.len());
    for (old, new) in from.iter().zip(to) {
        let a = old["eventId"].as_str().unwrap();
        let b = new["eventId"].as_str().unwrap();
        assert_ne!(a, b);
        assert!(ids.insert(a, b).is_none() && unique.insert(b));
    }
    let mut expected = prior.clone();
    replace(&mut expected, &ids);
    fresh_offer(current, &expected);
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn either_opponent_can_start_turn_zero_before_a_restore_undo_and_restart() {
    replicas(async |db, left, right| {
        let player = left.peer("a").await;
        for seat in [Side::Runner, Side::Corp] {
            let side = seat.name();
            let active = seat.other().name();
            let mut p = sample(seat);
            p["servers"][1]["ice"] = if seat == Side::Corp {
                json!([{"id":"maskirovka","rezzed":false}])
            } else {
                json!([])
            };
            p["rig"] = json!([]);
            p["intel"] =
                json!([{"side":side,"resource":"clicks"},{"side":active,"resource":"clicks"}]);
            let offer = &capture(&p)["offer"];
            assert!(offer.is_object());
            assert_eq!(offer["step"]["at"]["turn"], 0);
            assert_eq!(offer["step"]["at"]["active"], active);
            let opening = option(offer, |o| {
                let m = &o["move"];
                if active == "corp" {
                    m["kind"] == "credit"
                } else {
                    m["kind"] == "run" && m["server"] == "remote1"
                }
            });
            p["decisions"] = json!([{"at":offer["step"]["at"],"move":opening}]);
            let b = inspect(&p, json!({}));
            let line: &[&str] = if seat == Side::Corp {
                &["rez", "continue", "advance", "score"]
            } else {
                &["run", "continue", "steal"]
            };
            record_line(&mut p, b, line);
            if seat == Side::Runner {
                let steal = &p["moves"][2];
                assert_eq!(steal["kind"], "steal");
                assert_eq!(steal["card"]["id"], "offworld_office");
                assert_eq!(steal["credits"], 0);
                assert!(steal["variant"].is_string());
                let mut stale = p.clone();
                stale["moves"][2]["variant"] = "00000000000000000000000000000000".into();
                let rejected = catalog::import(&db, &stale, &mut BTreeSet::new())
                    .await
                    .unwrap_err();
                assert!(rejected.contains("Incomplete solution, line 1, after 2 decisions"));
            }
            assert!(import(&db, &p).await);
            let id = player.send("solo", json!({"puzzle":p["id"]})).await;
            let first = until_solver(&player, &id, side).await;
            let start = &demo(&player, &id).await["views"][0];
            assert_eq!(start["active"], active);
            assert_eq!(start["side"], side);
            assert_eq!(start[active]["clicks"], 1);
            assert_eq!(start[side]["clicks"], 0);
            if active == "corp" {
                assert_eq!(
                    first["view"]["corp"]["credits"],
                    p["corp"]["credits"].as_u64().unwrap() + 1
                );
            } else {
                assert_eq!(first["view"]["run"]["server"], "remote1");
            }
            assert!(first["step"].as_u64().unwrap() > 0);
            assert_eq!(first["opponentPaceOpening"], true);
            assert_eq!(first["undo"], false);
            matches::Match::forget_cached_heads(id.as_str().unwrap());
            let restored = right.resume(&player);
            let ready = until_solver(&restored, &id, side).await;
            assert_eq!(ready["view"], first["view"]);
            assert_eq!(ready["undo"], false);
            let answer =
                play_line(&restored, &id, side, &p["moves"].as_array().unwrap()[..1]).await;
            assert!(answer.get("opponentPaceOpening").is_none());
            assert_eq!(answer["undo"], true);
            play(&restored, &id, "undo").await;
            assert_eq!(until_solver(&restored, &id, side).await["undo"], false);
            for kind in line {
                let state = until_solver(&restored, &id, side).await;
                let mut fields = stamp(&state);
                fields["key"] = opening_key(&state["view"], kind);
                restored.send("move", fields).await;
            }
            let solved = until_solver(&restored, &id, side).await;
            assert_eq!(solved["view"]["winner"], side);
            rewind(&restored, &solved, &json!(0), false).await;
            let retry = until_solver(&restored, &id, side).await;
            retried_opening(&retry["view"], &first["view"]);
            assert_eq!(retry["undo"], false);
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_same_first_funding_key_can_author_two_different_complete_payments() {
    replicas(async |db, left, right| {
        let mut p = sample(Side::Corp);
        p["rig"] = json!([{"id":"paladin_poemu","counters":{"credit":2}},{"id":"urban_art_vernissage","counters":{"credit":2}}]);
        p["runner"]["hand"] = json!(["buzzsaw"]);
        p["timing"] =
            json!({"corp":{"stops":{"payment":"always"}},"runner":{"stops":{"initiation":"always"}}});
        let b = capture(&p);
        assert_eq!(b["view"]["stops"]["initiation"], "always");
        p["decisions"] = json!([{"at":b["offer"]["step"]["at"],"move":{"kind":"timing","actor":"runner","window":"payment","policy":"always"}}]);
        let b = capture(&p);
        assert_eq!(b["view"]["stops"]["payment"], "always");
        let install = option(&b["offer"], |o| o["move"]["kind"] == "install");
        p["decisions"]
            .as_array_mut()
            .unwrap()
            .push(json!({"at":b["offer"]["step"]["at"],"move":install}));
        let b = capture(&p);
        let at = &b["offer"]["step"]["at"];
        let payment = &b["view"];
        let key = &payment["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["mode"] == 0)
            .unwrap()["key"];
        let first = option(&b["offer"], |o| o["key"] == *key);
        assert_eq!(first["source"]["id"], "paladin_poemu");
        assert_eq!(
            payment["funding"]["sources"][1]["uid"],
            payment["rig"][1]["uid"]
        );
        let split = |n: i32| {
            let mut move_ = first.clone();
            move_["remaining"] = json!([{"account":"card","credits":n,"source":{"id":"urban_art_vernissage","uid":"rig.2"}},{"account":"pool","credits":4-n}]);
            move_
        };
        p["decisions"]
            .as_array_mut()
            .unwrap()
            .push(json!({"at":at,"move":split(1)}));
        let offer = &inspect(&p, json!({"stop":2}))["offer"];
        assert_eq!(option(offer, |o| o["key"] == offer["selected"]), split(1));
        let b = capture(&p);
        assert_eq!(b["view"]["side"], "corp");
        record_line(&mut p, b, &["continue", "advance", "score"]);
        let mut alternate = p["decisions"].clone();
        alternate[2]["move"] = split(0);
        p["alternatives"] = json!([{"moves":p["moves"],"decisions":alternate}]);
        assert!(import(&db, &serde_json::from_str(&p.to_string()).unwrap()).await);
        let player = left.peer("a").await;
        let id = player.send("solo", json!({"puzzle":p["id"]})).await;
        let first = until_solver(&player, &id, "corp").await;
        assert_eq!(first["view"]["stops"]["payment"], "always");
        let balance = first["view"]["runner"]["credits"].as_u64().unwrap();
        assert!(matches!(balance, 1 | 2));
        matches::Match::forget_cached_heads(id.as_str().unwrap());
        let player = right.resume(&player);
        assert_eq!(
            until_solver(&player, &id, "corp").await["view"],
            first["view"]
        );
        let solved = solve(&player, &id, &p).await;
        assert_eq!(solved["view"]["winner"], "corp");
        rewind(&player, &solved, &json!(0), true).await;
        assert_eq!(
            until_solver(&player, &id, "corp").await["view"]["runner"]["credits"],
            3 - balance
        );
        assert_eq!(solve(&player, &id, &p).await["view"]["winner"], "corp");
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_three_turn_goal_retains_its_count_and_deadline_on_the_last_turn() {
    replicas(async |db, left, right| {
        let player = left.peer("a").await;
        let p = definition(&db, "demolition-contract").await;
        let id = player.send("solo", json!({"puzzle":p["id"]})).await;
        let moves = p["moves"].as_array().unwrap();
        let last = moves.iter().rposition(|m| m["kind"] == "end-turn").unwrap() + 1;
        let final_turn = play_line(&player, &id, "runner", &moves[..last]).await;
        assert_eq!(final_turn["view"]["puzzleCount"], 2);
        matches::Match::forget_cached_heads(id.as_str().unwrap());
        let player = right.resume(&player);
        assert_eq!(
            until_solver(&player, &id, "runner").await["view"],
            final_turn["view"]
        );
        let mut late = vec![json!({"kind":"credit","actor":"runner"}); 4];
        late.push(json!({"kind":"end-turn","actor":"runner"}));
        let missed = play_line(&player, &id, "runner", &late).await;
        assert_eq!(missed["view"]["winCondition"], "turnEnded");
        assert_ne!(missed["brief"]["solved"], true);
        rewind(&player, &missed, &final_turn["step"], false).await;
        let solved = play_line(&player, &id, "runner", &moves[last..]).await;
        assert_eq!(solved["view"]["puzzleCount"], 4);
        assert_eq!(solved["brief"]["solved"], true);
    })
    .await;
}

fn masked(view: &Value) {
    assert!(view["runner"].get("deckOrder").is_none());
    assert!(view["corp"].get("deckOrder").is_none());
    assert!(
        view["corp"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .all(|card| card.get("id").is_none())
    );
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn hidden_conditions_answer_at_the_moment_and_rotate_ties_only_on_restart() {
    replicas(async |db, left, right| {
        let mut player = left.peer("a").await;
        let mut p = definition(&db, "branch-office").await;
        p["id"] = "other-office".into();
        p["intel"] = json!([]);
        p["preferWhen"] = json!({"zone":"stack","card":"fermenter","atLeast":1});
        let mut extra = p.clone();
        for reply in extra["alternatives"][0]["replies"].as_array_mut().unwrap() {
            reply["comment"] = "private".into();
            reply["move"]["caption"] = "private".into();
        }
        extra["preferWhen"]["notes"] = "private".into();
        assert!(import(&db, &extra).await);
        assert_eq!(catalog::get(&db, "other-office").await.unwrap().unwrap(), p);
        let listings = player.send("puzzles", json!({})).await;
        let item = listings
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["id"] == p["id"])
            .unwrap();
        assert_eq!(item["plans"], 2);
        for key in ["moves", "replies", "preferWhen", "alternatives"] {
            assert!(item.get(key).is_none());
        }
        let id = player.send("solo", json!({"puzzle":p["id"]})).await;
        let moves = p["moves"].as_array().unwrap();
        let alt = p["alternatives"][0]["moves"].as_array().unwrap();
        let opening = &moves[..=moves.iter().position(|m| m["kind"] == "end-turn").unwrap()];
        assert_eq!(&alt[..opening.len()], opening);
        let first = play_line(&player, &id, "runner", opening).await;
        matches::Match::forget_cached_heads(id.as_str().unwrap());
        player = right.resume(&player);
        assert_eq!(
            until_solver(&player, &id, "runner").await["view"],
            first["view"]
        );
        rewind(&player, &first, &json!(0), false).await;
        let mut challenges = Vec::new();
        for turn in 0..2 {
            let mut position = play_line(&player, &id, "runner", opening).await;
            if turn == 0 {
                // The same line ran again after rewind. The event and
                // invocation IDs belong to their new branch. Resolve the
                // counter receipt to its actual cause on both branches
                // before comparing every other field.
                fn resolved(view: &Value) -> Value {
                    let mut v = view.clone();
                    let events = v["events"].as_array().unwrap();
                    assert_eq!(events.len(), 2);
                    assert_eq!(events[0]["kind"], "turn");
                    assert_eq!(events[1]["kind"], "effect");
                    assert_ne!(events[0]["eventId"], events[1]["eventId"]);
                    let receipt = &v["boardReceipts"][0];
                    assert_eq!(receipt["event"], events[1]["eventId"]);
                    assert_eq!(receipt["action"], events[1]["action"]);
                    assert_eq!(v["logMessages"][1]["action"], events[1]["action"]);
                    assert_eq!(receipt["action"]["id"], "fermenter");
                    assert_eq!(receipt["counter"], "virus");
                    for path in [
                        "/events/0/eventId",
                        "/events/1/eventId",
                        "/events/1/action/key",
                        "/boardReceipts/0/event",
                        "/boardReceipts/0/action/key",
                        "/logMessages/1/action/key",
                    ] {
                        assert!(v.pointer_mut(path).unwrap().take().is_string());
                    }
                    v
                }
                for path in [
                    "/events/0/eventId",
                    "/events/1/eventId",
                    "/events/1/action/key",
                ] {
                    assert_ne!(position["view"].pointer(path), first["view"].pointer(path));
                }
                fresh_offer(&resolved(&position["view"]), &resolved(&first["view"]));
            }
            let lockdown = position["view"]["corp"]["other"][0]["id"]
                .as_str()
                .unwrap()
                .to_owned();
            if lockdown == "next_activation_command" {
                rewind(&player, &position, &json!(0), false).await;
                let command = |kind: &str| json!({"kind":kind,"actor":"runner"});
                let drawn = play_line(
                    &player,
                    &id,
                    "runner",
                    &[command("draw"), command("end-turn")],
                )
                .await;
                assert_eq!(drawn["view"]["runner"]["hand"][0]["id"], "fermenter");
                assert_eq!(drawn["view"]["corp"]["other"][0]["id"], lockdown);
                rewind(&player, &drawn, &json!(0), false).await;
                let weak = play_line(
                    &player,
                    &id,
                    "runner",
                    &[command("credit"), command("end-turn")],
                )
                .await;
                assert_eq!(weak["view"]["corp"]["other"][0]["id"], "napd_cordon");
                masked(&weak["view"]);
                assert!(!weak["view"]["corp"]["hand"].as_array().unwrap().is_empty());
                matches::Match::forget_cached_heads(id.as_str().unwrap());
                player = left.resume(&player);
                assert_eq!(
                    until_solver(&player, &id, "runner").await["view"],
                    weak["view"]
                );
                let tape = player
                    .send(
                        "puzzleSolution",
                        json!({"match":id,"perspective":"omni","formatVersion":1}),
                    )
                    .await;
                assert_eq!(tape["perspective"], "runner");
                let views = tape["views"].as_array().unwrap();
                for view in views {
                    masked(view);
                }
                assert!(
                    views
                        .iter()
                        .any(|v| v["corp"]["other"][0]["id"] == "napd_cordon")
                );
                rewind(&player, &weak, &json!(0), false).await;
                position = play_line(&player, &id, "runner", opening).await;
                assert_eq!(position["view"]["corp"]["other"][0]["id"], lockdown);
            }
            let tape = demo(&player, &id).await;
            assert!(
                tape["views"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v["corp"]["other"][0]["id"] == lockdown)
            );
            let line = if lockdown == "napd_cordon" {
                moves
            } else {
                alt
            };
            let won = play_line(&player, &id, "runner", &line[opening.len()..]).await;
            assert_eq!(won["brief"]["winner"], "runner");
            if turn == 0 {
                rewind(&player, &won, &json!(0), true).await;
                assert_eq!(
                    until_solver(&player, &id, "runner").await["brief"]["solved"],
                    true
                );
            }
            challenges.push(lockdown);
        }
        challenges.sort();
        assert_eq!(challenges, ["napd_cordon", "next_activation_command"]);
    })
    .await;
}

async fn rejected(db: &Client, p: &Value, reason: &str) {
    let err = catalog::import(db, p, &mut BTreeSet::new())
        .await
        .unwrap_err();
    assert!(err.contains(reason), "expected {reason}, got {err}");
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn importing_strips_draft_metadata_rejects_invalid_positions_and_keeps_the_original_deal() {
    replicas(async |db, left, right| {
        let player = left.peer("a").await;
        let mut p = definition(&db, OFFICIAL).await;
        let mut original = p.clone();
        original.as_object_mut().unwrap().remove("solutionVersion");
        assert!(!import(&db, &original).await);
        assert_eq!(definition(&db, OFFICIAL).await, p);
        let key = "alternate-line";
        p["id"] = key.into();
        p["title"] = "Alternate line".into();
        p["intel"] = json!([{"zone":"rd","start":2,"count":1},{"zone":"grip","show":"count"},"One card is known."]);
        let mut newer = p.clone();
        newer["draft"] = json!({"notes":["private"]});
        newer["corp"]["label"] = "Seat 1".into();
        newer["target"]["label"] = "Finish".into();
        for clue in &mut newer["intel"].as_array_mut().unwrap()[..2] {
            clue["label"] = "Clue".into();
        }
        for m in newer["moves"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .filter(|m| m["kind"] == "play")
        {
            m["note"] = "Draft".into();
            m["card"]["art"] = 1.into();
        }
        let mut ignored = BTreeSet::new();
        assert!(catalog::import(&db, &newer, &mut ignored).await.unwrap());
        assert!(ignored.contains("moves[0].note"));
        assert!(ignored.contains("moves[0].card.art"));
        assert_eq!(newer["corp"]["label"], "Seat 1");
        assert_eq!(catalog::get(&db, key).await.unwrap().unwrap(), p);
        assert!(!import(&db, &p).await);
        newer["draft"] = Value::Null;
        assert!(!import(&db, &newer).await);
        db.execute(
            "UPDATE puzzle_catalog SET definition=definition-'solutionVersion' WHERE id=$1",
            &[&key],
        )
        .await
        .unwrap();
        let mut old = p.clone();
        old.as_object_mut().unwrap().remove("solutionVersion");
        assert_eq!(catalog::get(&db, key).await.unwrap().unwrap(), old);
        assert!(!import(&db, &old).await);
        // A renamed and edited copy cannot claim first-party equivalence.
        rejected(&db, &p, "different puzzle").await;
        assert_eq!(definition(&db, key).await, old);
        let listing = player.send("puzzles", json!({})).await;
        let item = listing
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == key)
            .unwrap();
        assert_eq!(item["target"], p["target"]);
        for key in [
            "moves", "corp", "runner", "servers", "rig", "flags", "draft",
        ] {
            assert!(item.get(key).is_none());
        }
        let cards = item["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>();
        assert!(cards.contains(&"whitespace"));
        assert!(cards.windows(2).all(|w| w[0] < w[1]));
        let clues = item["intel"].to_string();
        assert!(clues.contains("whitespace"));
        for secret in ["palisade", "tithe", "carmen"] {
            assert!(!clues.contains(secret));
        }
        let id = player.send("solo", json!({"puzzle":key})).await;
        let opening = watch(&player, &id).await;
        play(&player, &id, "credit").await;
        let after = watch(&player, &id).await;
        let mut changed = p.clone();
        changed["clicks"] = (p["clicks"].as_u64().unwrap() + 1).into();
        rejected(&db, &changed, "different puzzle").await;
        let mut next = p.clone();
        next["id"] = "another-puzzle".into();
        let invalid = |key: &str, value: Value| {
            let mut bad = next.clone();
            bad[key] = value;
            bad
        };
        let mut short = p["moves"].clone();
        short.as_array_mut().unwrap().pop();
        rejected(&db, &invalid("moves", short), "Incomplete solution").await;
        rejected(&db, &invalid("rig", json!(["project_ingatan"])), "rig card").await;
        newer["target"] = json!({"kind":"unknown"});
        rejected(&db, &newer, "target kind").await;
        for m in [
            json!({"kind":"credit","actor":"runner"}),
            json!({"kind":"private","actor":"corp"}),
            json!({"kind":"invented","actor":"corp"}),
            json!("Gain 1 credit"),
        ] {
            rejected(&db, &invalid("moves", json!([m])), "Invalid moves[0]").await;
        }
        for selector in [
            json!({"zone":"hq","side":"runner","resource":"credits"}),
            json!({"zone":"rd","start":3,"count":2}),
            json!({"zone":"root","server":"remote1"}),
            json!({"zone":"hq","counter":"power"}),
            json!({"zone":"rd","show":"card"}),
            json!({"side":"runner","resource":"mark"}),
        ] {
            rejected(&db, &invalid("intel", json!([selector])), "intel").await;
        }
        rejected(&db, &json!([next]), "single puzzle object").await;
        assert!(catalog::get(&db, "another-puzzle").await.unwrap().is_none());
        matches::Match::forget_cached_heads(id.as_str().unwrap());
        let player = right.resume(&player);
        assert_eq!(player.send("solo", json!({"puzzle":key})).await, id);
        assert_eq!(watch(&player, &id).await["view"], after["view"]);
        let tape = demo(&player, &id).await;
        assert_eq!(
            tape["views"].as_array().unwrap().last().unwrap()["winner"],
            p["side"]
        );
        play(&player, &id, "undo").await;
        let restored = watch(&player, &id).await;
        fresh_offer(&restored["view"], &opening["view"]);
        demo_opening(&tape["views"][0], &restored["view"]);
    })
    .await;
}
