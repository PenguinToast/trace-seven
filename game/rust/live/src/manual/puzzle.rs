//! The caller supplies an authenticated puzzle definition from the catalog.
//! Authored positions bypass constructed deck validation and shuffled openings.
use super::{ManualMatch, Side, Value};
use serde::Deserialize;
use serde_json::json;
use trace7_rules::puzzle::Position;
pub use trace7_rules::puzzle::{HostPile, address, limits, valid_history_count};

fn parse(definition: &Value) -> Result<Position, String> {
    Position::deserialize(definition).map_err(|_| "Unsupported puzzle setup".into())
}

pub fn decks(definition: &Value) -> Result<Value, String> {
    let mut lists = json!({});
    for (side, deck) in [Side::Corp, Side::Runner]
        .into_iter()
        .zip(parse(definition)?.decks()?)
    {
        let mut counts = std::collections::BTreeMap::new();
        for card in deck.copies {
            *counts.entry(card).or_insert(0u32) += 1;
        }
        lists[side.name()] = json!({"name":definition["title"],"identity":deck.identity,
            "side":side,"format":"puzzle","cards":counts});
    }
    Ok(lists)
}
impl ManualMatch {
    pub fn from_puzzle(definition: &Value) -> Result<Self, String> {
        Ok(Self::opened(parse(definition)?.open()?))
    }

    pub fn from_recorded_puzzle(definition: &Value) -> Result<Self, String> {
        Ok(Self::opened(parse(definition)?.open_recording()?))
    }
}
