//! Compile the same authored data as the client. Only fields used by deck
//! validation and public print lookups are present in the runtime catalog.
#[path = "src/data.rs"]
pub mod data;

use data::{Card, Current, Historical};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::PathBuf,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BanList<'a> {
    #[serde(borrow)]
    banned: HashSet<&'a str>,
    max_big_agendas: Option<u32>,
}

fn input(path: &str) -> Vec<u8> {
    println!("cargo:rerun-if-changed={path}");
    fs::read(path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let cards = input("../../data/cards.json");
    let decks = input("../../data/decks.json");
    let lists = input("../../data/banLists.json");
    let mut cards: Vec<Card> = serde_json::from_slice(&cards)?;
    let bans: BTreeMap<&str, BanList> = serde_json::from_slice(&lists)?;
    for card in &mut cards {
        // Availability flags describe the pool before bans, including identity bans.
        card.formats.retain(|format| {
            !bans
                .get(format)
                .is_some_and(|list| list.banned.contains(card.id))
        });
    }
    let limits = bans
        .into_iter()
        .filter_map(|(name, list)| list.max_big_agendas.map(|limit| (name, limit)))
        .collect();
    let mut templates: BTreeMap<&str, data::Template> = serde_json::from_slice(&decks)?;
    templates.retain(|name, _| {
        matches!(
            *name,
            "starter-runner" | "starter-corp" | "boosted-runner" | "boosted-corp"
        )
    });
    let current = Current {
        cards,
        templates,
        limits,
    };
    fs::write(
        out.join("current.bin"),
        postcard::to_extend(&current, Vec::new())?,
    )?;

    let cards = input("../../data/historicalCards.json");
    let rules = input("../../data/historicalRules.json");
    let history = input("../../data/formatHistory.json");
    let rebalanced = input("../../data/rebootCards.json");
    let pools = input("../../data/rebootPools.json");
    let mut cards: Vec<Card> = serde_json::from_slice(&cards)?;
    let enabled: HashSet<&str> = serde_json::from_slice(&rules)?;
    cards.retain(|card| enabled.contains(card.id));
    let historical = Historical {
        cards,
        reboot_cards: serde_json::from_slice(&rebalanced)?,
        original: serde_json::from_slice(&history)?,
        reboot: serde_json::from_slice(&pools)?,
    };
    fs::write(
        out.join("history.bin"),
        postcard::to_extend(&historical, Vec::new())?,
    )?;
    Ok(())
}
