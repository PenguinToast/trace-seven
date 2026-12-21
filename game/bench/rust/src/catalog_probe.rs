//! E1181. Opt-in replay of a fixed historical breaker subset.
//!
//! The deal engine uses contiguous internal IDs for array indexing. The
//! compact policy sees E1170 IDs, including gaps for unsupported designs.
//! Never allocate an action for a print merely because it has a vocabulary ID.
use crate::catalog::{Card, Kind, Side, primary_count};
use crate::deal::CardId;
use crate::rig::programs::Interface;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

const MANIFEST: &str = "658e371083cf920e450703380e7aca203052a97e2c49fd9e2b1dd6aea0979830";

#[derive(Deserialize)]
struct Print {
    title: String,
    #[serde(flatten)]
    card: Card,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Breaker {
    id: String,
    index: i16,
    card: Print,
    target: String,
    fee: i16,
    batch: u16,
    pump_cost: i16,
    boost: i16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Extra {
    breakers: Vec<Breaker>,
}

// Freeze the table before any graph, preview or reaction index uses it.
static TABLE: OnceLock<Vec<Breaker>> = OnceLock::new();

pub fn install(bytes: &[u8]) -> Result<(), String> {
    let bytes = bytes.trim_ascii();
    if format!("{:x}", Sha256::digest(bytes)) != MANIFEST || primary_count() != 613 {
        return Err("Unverified breaker registry".into());
    }
    let mut rows = serde_json::from_slice::<Extra>(bytes)
        .map_err(|e| e.to_string())?
        .breakers;
    if rows.len() != 22
        || rows
            .windows(2)
            .any(|p| p[0].id >= p[1].id || p[0].index >= p[1].index)
    {
        return Err("Changed physical print order".into());
    }
    for b in &mut rows {
        let c = &mut b.card.card;
        if !(614..=2653).contains(&b.index)
            || b.id != c.id
            || c.kind != Kind::Program
            || c.side != Side::Runner
            || b.card.title.is_empty()
            || c.strength.is_none()
            || b.batch == 0
            || b.fee < 0
            || b.pump_cost < 0
            || b.boost < 0
            || (b.boost == 0) != (b.pump_cost == 0)
        {
            return Err("Invalid fixed breaker".into());
        }
        c.compact_title = std::mem::take(&mut b.card.title);
    }
    TABLE
        .set(rows)
        .map_err(|_| "Catalogue already in use".to_string())
}

fn rows() -> &'static [Breaker] {
    TABLE.get_or_init(Vec::new)
}

pub(crate) fn len() -> usize {
    rows().len()
}

pub(crate) fn id(name: &str) -> Option<CardId> {
    rows()
        .binary_search_by(|b| b.id.as_str().cmp(name))
        .ok()
        .map(|i| (primary_count() + i + 1) as CardId)
}

fn extra(id: CardId) -> Option<&'static Breaker> {
    rows().get((id as usize).checked_sub(primary_count() + 1)?)
}

pub(crate) fn card(id: CardId) -> &'static Card {
    &extra(id)
        .expect("Unregistered supplemental print")
        .card
        .card
}

pub(crate) fn interface(id: CardId) -> Option<Interface> {
    let b = extra(id)?;
    Some(Interface {
        target: &b.target,
        fee: b.fee,
        batch: b.batch,
        pump_cost: b.pump_cost,
        boost: b.boost,
    })
}

// Called after caption, history and link generation. Only the first word
// of each face/choice is a print. Leave addresses and actor memory alone.
pub(crate) fn project(words: &mut [i16]) {
    if rows().is_empty() {
        return;
    }
    let board = words[0] as usize * 32;
    let actions = words[1] as usize * crate::tensor::ACTION;
    let (faces, tail) = words[52..].split_at_mut(board);
    for row in faces
        .chunks_exact_mut(32)
        .chain(tail[..actions].chunks_exact_mut(crate::tensor::ACTION))
    {
        if row[0] > primary_count() as i16 {
            row[0] = extra(row[0] as CardId)
                .expect("Unregistered observation")
                .index;
        }
    }
}
