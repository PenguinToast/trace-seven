//! Read the shipped inventory from rust/coverage.mjs. Keep the probes on
//! public production APIs, so a new admission check also affects this report.
use serde::Deserialize;
use serde_json::{Value, json, value::to_raw_value};
use std::io;
use trace7_live::manual::{
    CURRENT_CARD_POOL, ManualMatch, Pair, RegisteredDeck, Side, cards::definition, id, registration,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input: Value = serde_json::from_reader(io::stdin().lock())?;
    let mut out = json!({"formats":{}, "decks":{}, "pairs":{}});
    let mut unknown = Vec::new();
    let mut missing = Vec::new();
    for name in input["prints"].as_array().ok_or("missing prints")? {
        match id(name.as_str().ok_or("invalid print")?) {
            Err(_) => unknown.push(name),
            Ok(print) if definition(print).is_none() => missing.push(name),
            Ok(_) => {}
        }
    }
    let puzzles: Vec<trace7_rules::puzzle::Position> = Vec::deserialize(&input["puzzles"])?;
    let inventories = puzzles
        .iter()
        .map(|p| {
            let [corp, runner] = p.decks()?;
            Ok::<_, String>(
                [corp.identity, runner.identity]
                    .into_iter()
                    .chain(corp.copies)
                    .chain(runner.copies)
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    out["puzzles"] = json!(inventories);
    out["unknown"] = json!(unknown);
    out["missing"] = json!(missing);
    for format in input["formats"].as_array().ok_or("missing formats")? {
        let name = format.as_str().ok_or("invalid format")?;
        out["formats"][name] = trace7_formats::known_format(name).into();
    }
    let mut seats = [Vec::new(), Vec::new()];
    for (key, deck) in input["decks"].as_object().ok_or("missing decks")? {
        let raw = to_raw_value(deck)?;
        let side: Side = serde_json::from_value(deck["side"].clone())?;
        let valid = serde_json::from_str::<trace7_formats::Registration>(raw.get()).is_ok();
        let result = registration(&raw, side);
        out["decks"][key] =
            json!({"valid":valid, "registered":result.is_ok(), "error":result.as_ref().err()});
        if result.is_ok() {
            seats[side as usize].push((key, raw));
        }
    }
    let [corps, runners] = seats;
    for (corp, c) in &corps {
        for (runner, r) in &runners {
            let bytes = serde_json::to_vec(&[c, r])?;
            let result = ManualMatch::from_decks("coverage", &bytes);
            out["pairs"][*corp][*runner] = json!({"opened":result.is_ok(), "error":result.err()});
        }
    }
    out["cases"] = input["cases"]
        .as_array()
        .ok_or("missing scenarios")?
        .iter()
        .map(|case| opening(case, &input["decks"]).unwrap_or_else(|error| json!({"error":error})))
        .collect();
    serde_json::to_writer(io::stdout().lock(), &out)?;
    Ok(())
}

fn opening(case: &Value, decks: &Value) -> Result<Value, String> {
    let seat = |side: &str| {
        case[side]
            .as_str()
            .and_then(|k| decks.get(k))
            .ok_or("Unknown scenario deck")
    };
    let seed = case["seed"].as_str().ok_or("Missing scenario seed")?;
    let pair = Pair::new(
        RegisteredDeck::checked(seat("corp")?, Side::Corp)?,
        RegisteredDeck::checked(seat("runner")?, Side::Runner)?,
    )?;
    let game = ManualMatch::scenario_at(
        seed,
        pair,
        case["mission"].as_str(),
        case.get("setup"),
        CURRENT_CARD_POOL,
    )?;
    let g = game.trusted_game();
    let copy = |p: &trace7_rules::Piece| (p.id, g.handle(p));
    let pile = |cards: &[trace7_rules::Piece]| cards.iter().map(copy).collect::<Vec<_>>();
    let player = |p: &trace7_rules::Player| [pile(&p.deck), pile(&p.hand), pile(&p.discard)];
    let servers = g
        .servers
        .iter()
        .map(|s| {
            (
                &s.id,
                s.root_contents().map(copy).collect::<Vec<_>>(),
                pile(&s.ice),
            )
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"index":g.random_index,"mission":g.mission_view(),"corp":player(&g.corp),"runner":player(&g.runner),"servers":servers, "rig":pile(&g.rig)}),
    )
}
