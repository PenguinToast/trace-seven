//! tests/server/frozenPositions.test.ts:105. These saved inline rules
//! settled immediately. Recover the actual active source and its remaining
//! instruction, leaving any payment or earlier effect committed.
use super::{
    Action, CASES, FIXTURES, Game, ManualMatch, Phase, Piece, Value, json, material, reload, same,
};
use std::collections::BTreeMap;
use trace7_archive::digest;
use trace7_rules::{Server, definition};

// These fixtures have no seat replay frames. Piles marked "board" link
// back to observable facts. Resolve the omniscient variant for this
// test-only inventory, keeping physical copies separate.
fn omni(v: &Value) -> &Value {
    if let Some(choices) = v["$v"].as_array() {
        let mut visible = choices
            .chunks_exact(2)
            .filter(|pair| pair[0].as_u64().unwrap() & 4 != 0);
        let choice = visible.next().unwrap();
        assert!(visible.next().is_none());
        &choice[1]
    } else {
        v
    }
}
fn load(sample: &Value) -> (Game, u32) {
    let s = &sample["settlement"];
    let root = &s["image"]["root"];
    let board = &s["facts"]["board"];
    let mut g = super::super::opening_game(sample, board);
    let archive = s["image"]["pieces"].as_object().unwrap();
    let ids = archive
        .keys()
        .enumerate()
        .map(|(n, k)| (k.as_str(), n as u32))
        .collect::<BTreeMap<_, _>>();
    let mut filler = g.runner.identity.clone();
    let cards = archive
        .iter()
        .map(|(key, p)| {
            g.rotate(&mut filler);
            let counter = |k: &str| p["counters"][k].as_i64().unwrap_or_default();
            let piece: Piece = serde_json::from_value(json!({
                "uid": ids[key.as_str()],
                "handle": filler.handle,
                "id": p["id"],
                "host": p["host"].as_str().map(|h| ids[h]),
                "rezzed": p["rezzed"],
                "faceup": p["faceup"],
                "installed": p["installed"].as_i64().unwrap().max(0),
                "credits": counter("credit"),
                "advancement": counter("advancement"),
                "virus": counter("virus"),
                "agenda": counter("agenda"),
                "power": counter("power")
            }))
            .unwrap();
            (key.as_str(), piece)
        })
        .collect::<BTreeMap<_, _>>();
    let piece = |v: &Value| cards[omni(v).as_str().unwrap()].clone();
    let pile = |v: &Value| v.as_array().unwrap().iter().map(piece).collect::<Vec<_>>();
    for (side, p) in [("runner", &mut g.runner), ("corp", &mut g.corp)] {
        let raw = &root[side];
        let seat = &board[side];
        let zone = |name: &str| {
            if raw[name] == "board" {
                omni(&seat[name])
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| piece(&omni(p)["uid"]))
                    .collect()
            } else {
                pile(&raw[name])
            }
        };
        p.identity = piece(&raw["identity"]);
        p.hand = zone("hand");
        p.deck = zone("deck");
        p.scored = zone("scored");
        p.discard = zone("discard");
        p.resolving = zone("other");
        p.credits = seat["credits"].as_i64().unwrap().try_into().unwrap();
        p.clicks = seat["clicks"].as_i64().unwrap().try_into().unwrap();
        p.points = seat["points"].as_i64().unwrap().try_into().unwrap();
        p.core = raw["core"].as_i64().unwrap().try_into().unwrap();
    }
    g.runner.tags = board["runner"]["tags"]
        .as_i64()
        .unwrap()
        .try_into()
        .unwrap();
    g.bad_pub = board["corp"]["badPub"]
        .as_i64()
        .unwrap()
        .try_into()
        .unwrap();
    g.rig = pile(&root["rig"]);
    g.servers = root["servers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| Server {
            id: s["id"].as_str().unwrap().into(),
            ice: pile(&s["ice"]),
            root: pile(&s["root"]),
        })
        .collect();
    g.serial = root["serial"].as_i64().unwrap().try_into().unwrap();
    g.turn = root["turn"].as_i64().unwrap().try_into().unwrap();
    g.goal = root["goal"].as_i64().unwrap().try_into().unwrap();
    g.random_index = root["randomIndex"].as_i64().unwrap().try_into().unwrap();
    g.active = serde_json::from_value(root["active"].clone()).unwrap();
    g.side = g.active;
    g.manual_windows = [true; 2];
    let uid = if let Some(key) = s["progress"]["p"]["$piece"].as_str() {
        ids[key]
    } else {
        let mut matches = cards
            .values()
            .filter(|p| p.id.name() == s["owner"]["card"].as_str().unwrap());
        let uid = matches.next().unwrap().uid;
        assert!(matches.next().is_none());
        uid
    };
    g.bind(sample["match"]["seed"].as_str().unwrap(), ["starter"; 2])
        .unwrap();
    (g, uid)
}

fn settle(mut g: Game, record: &Value, seed: &str) {
    g.phase = Phase::Response;
    g.passed = true;
    let game = ManualMatch::opened(g);
    let key = format!("settle-{}", record["index"]);
    let (mut game, parent) = reload(&game, seed, &key, 0, None);
    let side = game.trusted_game().side;
    let advance = game
        .menu(side)
        .iter()
        .position(|a| *a == Action::Continue)
        .unwrap();
    let mut expected = material(game.trusted_game());
    game.apply(side, game.revision(), advance).unwrap();
    let (restored, _) = reload(&game, seed, &key, 1, Some(&parent));
    let after = restored.trusted_game();
    assert!(matches!(
        after.phase,
        Phase::Response | Phase::Action | Phase::End | Phase::Finished
    ));
    expected
        .as_object_mut()
        .unwrap()
        .extend(record["delta"].as_object().unwrap().clone());
    same(&expected, &material(after), "after");
}

fn check(record: &Value) {
    let index = record["index"].as_u64().unwrap() as usize;
    let expected = &CASES[index];
    let sample = &FIXTURES[index];
    let seed = sample["match"]["seed"].as_str().unwrap();
    let (mut g, uid) = load(sample);
    assert_eq!(
        expected["ids"],
        json!([format!("settle:{}", g.piece(uid).unwrap().id.name())])
    );
    assert_eq!(expected["expected"], json!({"settled": record["receipt"]}));
    assert!(!record["delta"].as_object().unwrap().is_empty());
    let before = material(&g);
    let mut rows = before.as_object().unwrap().iter().collect::<Vec<_>>();
    rows.sort_by_key(|row| row.0);
    assert_eq!(
        record["initial"],
        digest(&serde_json::to_vec(&rows).unwrap()),
        "initial"
    );
    let print = g.piece(uid).unwrap().id;
    assert_eq!(record["owner"], print.name());
    let def = definition(print).unwrap();
    let route = &record["resume"];
    let completed = route["completed"].as_u64().unwrap() as usize;
    // Reconstruct only the unresolved suffix, exactly once. In particular
    // do not re-pay an ability or put a trashed source back into play.
    let triggered;
    let captured;
    let instructions = if let Some(event) = route.get("event") {
        let event = serde_json::from_value(event.clone()).unwrap();
        triggered = trace7_rules::cards::effects(print, event).collect::<Vec<_>>();
        triggered.as_slice()
    } else if let Some(counter) = route["counter"].as_str() {
        let progress = &sample["settlement"]["progress"];
        let amount = progress
            .get("n")
            .or_else(|| progress.get("amount"))
            .unwrap();
        let amount: i16 = amount.as_i64().unwrap().try_into().unwrap();
        let owner = print.card().side;
        let piece = g
            .player(owner)
            .discard
            .iter()
            .find(|p| p.uid == uid)
            .expect("already trashed");
        assert_eq!((piece.credits, piece.power, piece.advancement), (0, 0, 0));
        let mut counters = g.ability_counters(piece);
        match counter {
            "credits" => counters.credits = amount,
            "power" => counters.power = amount,
            "advancement" => counters.advancement = amount,
            _ => panic!("unknown captured counter"),
        }
        let [ability] = def.abilities else {
            panic!("ambiguous cash-out")
        };
        captured = [ability.cash_out_effect(counters).expect("cash-out effect")];
        &captured
    } else if let Some(id) = route["ability"].as_u64() {
        def.ability(id as usize).unwrap().effects()
    } else {
        assert_eq!(route["play"], true);
        def.play
    };
    assert!(completed < instructions.len());
    g.effects(print.card().side, uid, &instructions[completed..])
        .unwrap();
    settle(g, record, seed);
}

fn verify_settlements(data: &str, expected: usize) {
    let records: Vec<Value> = serde_json::from_str(data).unwrap();
    assert_eq!(records.len(), expected);
    let mut seen = std::collections::HashSet::new();
    for record in &records {
        let index = record["index"].as_u64().unwrap() as usize;
        assert!(seen.insert(index));
        eprintln!(
            "frozen position {index} {} from {}",
            record["owner"], CASES[index]["source"]
        );
        check(record);
    }
}

#[test]
fn resume_inline() {
    verify_settlements(include_str!("synchronous.json"), 52);
}

#[test]
fn settle_trashed_sources() {
    verify_settlements(include_str!("cashouts.json"), 7);
}
