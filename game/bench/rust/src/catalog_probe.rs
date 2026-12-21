//! E1181/E1185. Opt-in replay of verified supplemental prints.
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

const VANILLA: &str = "6544f977147d398466f80b6939486c44ed75caab9f027876742f9132a3a59974";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Sub {
    EndRun,
    LoseClick,
    TrashProgram,
    ReturnToGrip,
}

#[derive(Deserialize)]
struct Print {
    title: String,
    #[serde(flatten)]
    card: Card,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    index: i16,
    card: Print,
    #[serde(flatten)]
    rules: Rules,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Rules {
    Breaker {
        target: String,
        fee: i16,
        batch: u16,
        pump_cost: i16,
        boost: i16,
    },
    Vanilla {
        subs: Vec<Sub>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
enum Extra {
    Breakers(Vec<Entry>),
    Vanilla(Vec<Entry>),
}

fn decode(bytes: &[u8], pin: &str) -> Result<Vec<Entry>, String> {
    let bytes = bytes.trim_ascii();
    if format!("{:x}", Sha256::digest(bytes)) != pin || primary_count() != 613 {
        return Err(if pin == MANIFEST {
            "Unverified breaker registry".into()
        } else {
            "Unverified subroutine registry".into()
        });
    }
    let table = serde_json::from_slice::<Extra>(bytes).map_err(|e| e.to_string())?;
    match table {
        Extra::Breakers(rows) if pin == MANIFEST && rows.len() == 22 => Ok(rows),
        Extra::Vanilla(rows) if pin == VANILLA && rows.len() == 20 => Ok(rows),
        _ => Err("Wrong supplemental card group".into()),
    }
}

// Freeze the table before any graph, preview or reaction index uses it.
static TABLE: OnceLock<Vec<Entry>> = OnceLock::new();

pub fn install(bytes: &[u8], vanilla: Option<&[u8]>) -> Result<(), String> {
    let mut rows = decode(bytes, MANIFEST)?;
    if let Some(data) = vanilla {
        rows.extend(decode(data, VANILLA)?);
        rows.sort_unstable_by_key(|e| e.index);
    }
    if rows
        .windows(2)
        .any(|p| p[0].id >= p[1].id || p[0].index >= p[1].index)
    {
        return Err("Changed physical print order".into());
    }
    for b in &mut rows {
        let c = &mut b.card.card;
        if !(614..=2653).contains(&b.index) || b.id != c.id || b.card.title.is_empty() {
            return Err("Invalid supplemental print".into());
        }
        match &b.rules {
            Rules::Breaker {
                fee,
                batch,
                pump_cost,
                boost,
                ..
            } if c.kind == Kind::Program
                && c.side == Side::Runner
                && c.strength.is_some()
                && *batch > 0
                && *fee >= 0
                && *pump_cost >= 0
                && *boost >= 0
                && (*boost == 0) == (*pump_cost == 0) => {}
            Rules::Vanilla { subs }
                if usize::from(c.printed.rows) == subs.len()
                    && match c.kind {
                        Kind::Ice => {
                            !subs.is_empty() && c.strength.is_some() && c.side == Side::Corp
                        }
                        Kind::Agenda => {
                            subs.is_empty()
                                && c.side == Side::Corp
                                && c.points.is_some()
                                && c.advancement.is_some()
                        }
                        Kind::Identity => subs.is_empty(),
                        _ => false,
                    } => {}
            _ => return Err("Invalid supplemental effect".into()),
        }
        c.compact_title = std::mem::take(&mut b.card.title);
    }
    TABLE
        .set(rows)
        .map_err(|_| "Catalogue already in use".to_string())
}

fn rows() -> &'static [Entry] {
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

fn extra(id: CardId) -> Option<&'static Entry> {
    rows().get((id as usize).checked_sub(primary_count() + 1)?)
}

pub(crate) fn card(id: CardId) -> &'static Card {
    &extra(id)
        .expect("Unregistered supplemental print")
        .card
        .card
}

pub(crate) fn interface(id: CardId) -> Option<Interface> {
    let Rules::Breaker {
        target,
        fee,
        batch,
        pump_cost,
        boost,
    } = &extra(id)?.rules
    else {
        return None;
    };
    Some(Interface {
        target,
        fee: *fee,
        batch: *batch,
        pump_cost: *pump_cost,
        boost: *boost,
    })
}

pub(crate) fn sub(name: &str, index: u8) -> Option<Sub> {
    match &extra(id(name)?)?.rules {
        Rules::Vanilla { subs } => subs.get(usize::from(index)).copied(),
        Rules::Breaker { .. } => None,
    }
}

pub(crate) fn is_ice(id: CardId) -> bool {
    extra(id).is_some_and(|e| e.card.card.kind == Kind::Ice)
}

pub(crate) fn empty_identity(id: CardId) -> bool {
    extra(id).is_some_and(|e| e.card.card.kind == Kind::Identity)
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
