//! Deterministic deals for the socket and timing comparisons. This is a
//! test-only entry point. The game executable never accepts a caller's seed.
use super::*;
use trace7_live::manual::{ManualMatch, RegisteredDeck, Side as Player};
use trace7_rules::{CURRENT_CARD_POOL, Deck, Phase, PrintId, puzzle::analysis};

// Historical draw starts in an action window, not a puzzle. The analysis
// constructor checks the two inventories, including stolen Corp agendas
// and a Runner with no cards left, without adding a solver or a turn limit.
fn action_window(seed: &str, seats: &Value, position: &Value) -> ManualMatch {
    let seat = |side: Player| {
        let list = &seats[side.name()]["deck"];
        let state = &position[side.name()];
        assert_eq!(list["identity"], state["identity"]);
        let cards = BTreeMap::<String, u16>::deserialize(&list["cards"]).unwrap();
        let deck = Deck {
            identity: PrintId::deserialize(&list["identity"]).unwrap(),
            format: list["format"].as_str().unwrap().to_owned(),
            copies: cards
                .into_iter()
                .flat_map(|(name, count)| {
                    std::iter::repeat_n(trace7_rules::id(&name).unwrap(), usize::from(count))
                })
                .collect(),
        };
        let piles = analysis::Piles {
            credits: i16::deserialize(&state["credits"]).unwrap(),
            hand: state
                .get("hand")
                .map_or_else(Vec::new, |v| Vec::deserialize(v).unwrap()),
            scored: Vec::deserialize(&state["scored"]).unwrap(),
            deck: vec![],
            discard: vec![],
        };
        (deck, piles)
    };
    let (left, corp) = seat(Player::Corp);
    let (right, runner) = seat(Player::Runner);
    let mut game = analysis::Position {
        active: Player::deserialize(&position["side"]).unwrap(),
        turn: 5,
        clicks: u8::deserialize(&position["clicks"]).unwrap(),
        corp,
        runner,
        rig: vec![],
        servers: vec![],
    }
    .open(seed, [left, right])
    .unwrap();
    game.runner.tags = u16::deserialize(&position["runner"]["tags"]).unwrap();
    game.phase = Phase::Action;
    game.begin_recording();
    ManualMatch::opened(game)
}

fn opening(seed: &str, seats: &Value, options: &Value) -> ManualMatch {
    if let Some(position) = options.get("position") {
        assert!(options["setup"].is_null());
        return action_window(seed, seats, position);
    }
    // Some timing cases deliberately stack a single print to isolate
    // a private response. Use the engine's trusted fixture registration.
    let deck = |side: Player| {
        let list = &seats[side.name()]["deck"];
        RegisteredDeck::from_recording(
            side,
            list["format"].as_str().unwrap(),
            list["identity"].as_str().unwrap(),
            &serde_json::from_value(list["cards"].clone()).unwrap(),
        )
        .unwrap()
    };
    let pair = Pair::new(deck(Player::Corp), deck(Player::Runner)).unwrap();
    let pool = options
        .get("cardPoolVersion")
        .map_or(CURRENT_CARD_POOL, |v| u8::deserialize(v).unwrap());
    if let Some(setup) = options.get("setup") {
        ManualMatch::scenario_at(seed, pair, None, Some(setup), pool)
    } else if options["room"].is_string() {
        ManualMatch::from_room_at(seed, pair, pool)
    } else {
        ManualMatch::from_pair_at(seed, pair, pool)
    }
    .unwrap()
}

#[tokio::test]
#[ignore = "invoked by rust/seeded.mjs with an isolated database"]
async fn openings() {
    let Ok(token) = std::env::var("TRACE7_TEST_OPENINGS") else {
        return;
    };
    assert_eq!(token.len(), 36);
    let mut db = trace7_database::native::connect().await.unwrap();
    let local: bool = db.query_one(
        "SELECT inet_server_addr() IS NULL AND (
            current_schema() ~ '^nr_test_[a-f0-9]{32}$' OR
            (current_database()='bench' AND current_user='bench_owner' AND current_schema()='public'))",
        &[],
    ).await.unwrap().get(0);
    assert!(local);
    crate::native::install_key(&db).await.unwrap();
    let tx = db.transaction().await.unwrap();
    let rows = tx.query(
        "SELECT ordinal, body FROM test_openings WHERE token=$1 AND id IS NULL ORDER BY ordinal FOR UPDATE",
        &[&token],
    ).await.unwrap();
    assert!((1..=129).contains(&rows.len()));
    for row in rows {
        let ordinal: i32 = row.get(0);
        let body: Value = row.get(1);
        let seats: Seats = serde_json::from_value(body["seats"].clone()).unwrap();
        let title = body["title"].as_str().unwrap();
        let options = &body["options"];
        let seed = options["seed"].as_str().unwrap().to_owned();
        let mut room = options["room"].as_str().map(|id| Room {
            id: id.to_owned(),
            format: options["format"].as_str().unwrap_or("starter").into(),
            title: title.into(),
            last_active_at: Some(now()),
            grace_started_at: None,
            seats: Seats::new(),
            policy: Policy::new(options).unwrap(),
            game: None,
            chat_id: None,
            messages: Vec::new(),
        });
        let settings = match &room {
            Some(table) => table.policy.match_options(&table.id).unwrap(),
            None => json!({"level":options["level"]}),
        };
        let game = opening(&seed, &body["seats"], options);
        let update = matches::start_solo(
            &tx,
            &seats,
            title,
            &settings,
            matches::Opening::Seeded(Box::new(game), seed),
        )
        .await
        .unwrap();
        let id = update.value.as_str().unwrap();
        if let Some(table) = room.as_mut() {
            table.seats = seats;
            table.game = Some(id.to_owned());
            table.insert(&tx).await.unwrap();
        }
        assert_eq!(
            tx.execute(
                "UPDATE test_openings SET id=$1 WHERE token=$2 AND ordinal=$3",
                &[&id, &token, &ordinal]
            )
            .await
            .unwrap(),
            1
        );
    }
    tx.commit().await.unwrap();
}
