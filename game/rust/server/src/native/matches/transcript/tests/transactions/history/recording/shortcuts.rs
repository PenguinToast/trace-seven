//! Complete command-level tests including request deduplication, private
//! answers, authenticated restart and consent on a different branch.
use super::*;
use serde_json::Value;

mod approaches;
mod archive_picks;
mod archive_reads;
mod draw;
mod drops;
mod paid;
mod pass_play;
mod preparations;
mod reports;
mod rewards;
mod solo;
mod turn_order;
mod workers;

fn actions(state: &Value) -> &[Value] {
    state["view"]["actions"].as_array().unwrap()
}
fn offer(state: &Value, pick: impl Fn(&Value) -> bool) -> &Value {
    actions(state).iter().find(|a| pick(a)).unwrap_or_else(|| {
        panic!(
            "missing choice at {}: {}",
            state["view"]["phase"], state["view"]["actions"]
        )
    })
}
fn revision(state: &Value) -> u64 {
    state["brief"]["revision"].as_u64().unwrap()
}
async fn pick(s: &Session, p: &Peer, choose: impl Fn(&Value) -> bool) {
    let state = s.watch(p).await;
    let a = offer(&state, choose);
    p.send("move", s.stamp(&state, json!({"key":a["key"]})))
        .await;
}
async fn command(s: &Session, p: &Peer, key: &str) {
    let state = s.watch(p).await;
    p.send("move", s.stamp(&state, json!({"key":key}))).await;
}
async fn invalid(p: &Peer, args: Value) {
    let nonce = crate::native::matches::random::<18>().unwrap();
    assert!(
        p.request("move", args.clone(), &nonce).await.is_err(),
        "accepted {args}"
    );
}
async fn once(p: &Peer, args: Value, rev: u64) {
    let nonce = crate::native::matches::random::<18>().unwrap();
    for _ in 0..2 {
        assert_eq!(p.request("move", args.clone(), &nonce).await.unwrap(), rev);
    }
    p.reject("move", args, "board changed").await;
}
async fn puzzle(p: &Peer, id: &str) -> Session {
    Session(
        p.send("solo", json!({"puzzle":id}))
            .await
            .as_str()
            .unwrap()
            .into(),
    )
}

fn seeded_deal(
    seed: &str,
    setup: Value,
    configure: impl FnOnce(&mut Value),
) -> (ManualMatch, Value) {
    use crate::native::{matches::test_seats, rooms::deck};
    use trace7_rules::{Deck, Game, id, mission::Mission};
    let mut seats = test_seats();
    for side in [trace7_command::Side::Corp, trace7_command::Side::Runner] {
        let name = side.name();
        seats[name]["deck"] = deck::opponent(&json!(format!("starter-{name}")), side).unwrap();
    }
    configure(&mut seats);
    let decks = ["corp", "runner"].map(|side| {
        let list = &seats[side]["deck"];
        Deck {
            identity: id(list["identity"].as_str().unwrap()).unwrap(),
            format: list["format"].as_str().unwrap().into(),
            copies: list["cards"]
                .as_object()
                .unwrap()
                .iter()
                .flat_map(|(card, n)| {
                    std::iter::repeat_n(id(card).unwrap(), n.as_u64().unwrap() as usize)
                })
                .collect(),
        }
    });
    let setup = serde_json::from_value(setup).unwrap();
    let mut game =
        Game::recorded_deal(seed, decks, Some((Mission::new("receipt").unwrap(), setup))).unwrap();
    game.mission = None;
    (ManualMatch::opened(game), seats)
}

/// An ordinary room with a fixed opening. Use the same setup and shuffle
/// as a story deal but let the normal victory conditions end the game.
async fn placed(
    db: &mut tokio_postgres::Client,
    seed: &str,
    setup: Value,
    configure: impl FnOnce(&mut Value),
) -> Session {
    use crate::native::matches::random;
    let (game, seats) = seeded_deal(seed, setup, configure);
    Session::insert(
        db,
        seed,
        game,
        json!({
           "seats":seats,"room":random::<18>().unwrap(),"spectators":true,"listed":true,
           "watchKey":random::<18>().unwrap(),"fullKey":random::<18>().unwrap()
        }),
        Timing::smart(),
    )
    .await
}

fn position() -> Value {
    json!({"id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":SYNDICATE,"credits":10,"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":10,"deck":["sure_gamble"]}})
}

async fn table(db: &mut tokio_postgres::Client, pos: Value) -> Session {
    let mut game = ManualMatch::from_puzzle(&pos).unwrap();
    let mut timing = Timing::smart();
    timing.configure(&mut game);
    timing.settle(&mut game).unwrap();
    let mut seats = crate::native::matches::test_seats();
    for side in ["corp", "runner"] {
        seats[side]["deck"]["format"] = "puzzle".into();
    }
    Session::insert(
        db,
        "puzzle/quoted",
        game,
        json!({"seats":seats,"room":"run-cases"}),
        timing,
    )
    .await
}

fn select_grip(s: &Session, state: &Value, finish: bool) -> Value {
    let a = offer(state, |a| a["gripPump"].is_number());
    let quote = &a["gripBreak"];
    let count = if finish {
        quote["cards"].as_u64().unwrap() as usize
    } else {
        1
    };
    let grip = state["view"]["runner"]["hand"].as_array().unwrap();
    let cards: Vec<_> = grip.iter().take(count).map(|p| &p["uid"]).collect();
    let mut choice = json!({"subs":[],"cards":cards});
    if finish {
        choice["ice"] = quote["ice"].clone();
        let target = state["view"]["servers"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["ice"].as_array().unwrap())
            .find(|p| p["uid"] == quote["ice"])
            .unwrap();
        choice["subs"] = json!([target["subs"][0]["rowId"]]);
    }
    s.stamp(
        state,
        json!({"key":format!("grip-break/{}",a["key"].as_str().unwrap()),"gripBreak":choice}),
    )
}

// gripBreak:102
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_mid_payment_draw_stops_the_shortcut_and_forgets_the_unspent_card_on_restart() {
    testdb::replicas(|_, left, right| async move {
        let p = left.peer("second").await;
        let s = puzzle(&p, "scar-tissue").await;
        for id in [
            "finality",
            "strike_fund",
            "yes",
            "buffer_drive",
            "strike_fund",
            "yes",
        ] {
            pick(&s, &p, |a| {
                if id == "yes" {
                    a["answer"] == true
                } else {
                    a["id"] == id
                }
            })
            .await;
        }
        let start = s.watch(&p).await;
        let boost = select_grip(&s, &start, false);
        let mut bare = boost.clone();
        bare["key"] = boost["key"]
            .as_str()
            .unwrap()
            .strip_prefix("grip-break/")
            .unwrap()
            .into();
        invalid(&p, bare).await;
        let mut missing = boost.clone();
        missing.as_object_mut().unwrap().remove("gripBreak");
        invalid(&p, missing).await;
        assert_eq!(p.send("move", boost).await, revision(&start) + 2);
        pick(&s, &p, |a| a["answer"] == true).await;
        let before = s.watch(&p).await;
        let attempt = select_grip(&s, &before, true);
        let cards = attempt["gripBreak"]["cards"].as_array().unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!(p.send("move", attempt.clone()).await, revision(&before) + 2);
        let p = right.resume(&p);
        pick(&s, &p, |a| a["answer"] == true).await;
        let after = s.watch(&p).await;
        assert!(
            after["view"]["runner"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["uid"] == cards[1])
        );
        let counters = |state: &Value| {
            state["view"]["rig"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"] == "audrey_v2")
                .unwrap()["counters"]["virus"]
                .as_u64()
                .unwrap_or_default()
        };
        assert_eq!(counters(&after), 1);
        let finish = select_grip(&s, &after, true);
        assert_eq!(finish["gripBreak"]["cards"].as_array().unwrap().len(), 1);
        assert_eq!(p.send("move", finish.clone()).await, revision(&after) + 3);
        p.reject("move", finish, "board changed").await;
        assert_eq!(counters(&s.watch(&p).await), 0);
    })
    .await;
}

// gripBreak:74
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn holding_opposing_priority_discards_the_requested_grip_payment() {
    testdb::replicas(|mut db, left, _| async move {
        let c = left.peer("first").await;
        let p = left.peer("second").await;
        let mut pos = position();
        pos["side"] = "corp".into();
        pos["clicks"] = 3.into();
        pos["runner"]["hand"] = json!(["strike_fund"]);
        pos["rig"] = json!(["audrey_v2"]);
        let s = table(&mut db, pos).await;
        let start = s.watch(&p).await;
        let response = start["view"]["responses"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["gripPump"].is_number())
            .unwrap();
        let card = &start["view"]["runner"]["hand"][0]["uid"];
        let plan = json!({"key":format!("grip-break/{}",response["key"].as_str().unwrap()),
                           "gripBreak":{"cards":[card],"subs":[]}});
        command(&s, &c, "hold").await;
        // The wire Hold command reopens first priority immediately. The
        // private TS fixture applied settings before refreshing that menu.
        let held = s.watch(&p).await;
        assert!(held["view"].get("responses").is_none());
        invalid(&p, s.stamp(&held, plan)).await;
        let priority = s.watch(&c).await;
        assert_eq!(revision(&priority), revision(&held));
        assert_eq!(priority["view"]["decision"], "corp");
        assert!(
            !priority["view"]
                .to_string()
                .contains(card.as_str().unwrap())
        );
        // Request the second window before the active side passes. A
        // Smart pass may otherwise combine it back into the Corp menu.
        command(&s, &p, "stop/response/always").await;
        s.act(&c, "continue").await;
        let after = s.watch(&p).await;
        assert_eq!(
            after["view"]["runner"]["hand"],
            start["view"]["runner"]["hand"]
        );
        // Choose the ability on the new menu. The prior payment must not
        // follow it, even when the copy in the grip has not changed.
        pick(&s, &p, |a| a["gripPump"].is_number()).await;
        let after = s.watch(&p).await;
        assert_eq!(&after["view"]["runner"]["hand"][0]["uid"], card);
        offer(&after, |a| {
            a["pickPurpose"] == "trash" && &a["card"] == card
        });
    })
    .await;
}
mod table_contracts;
#[cfg(feature = "native-metrics")]
mod telemetry;
