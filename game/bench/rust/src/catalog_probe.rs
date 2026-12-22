//! E1181/E1185/E1190/E1325/E1328/E1334/E1422/E1493. Opt-in replay of verified supplemental prints.
//!
//! The deal engine uses contiguous internal IDs for array indexing. The
//! compact policy sees E1170 IDs, including gaps for unsupported designs.
//! Never allocate an action for a print merely because it has a vocabulary ID.
#[path = "catalog_capacity.rs"]
pub(crate) mod capacity;
use crate::catalog::{Card, Kind, Side, primary_count};
use crate::deal::CardId;
use crate::rig::programs::Interface;
use capacity::Modifiers;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

const MANIFEST: &str = "658e371083cf920e450703380e7aca203052a97e2c49fd9e2b1dd6aea0979830";

const VANILLA: &str = "6544f977147d398466f80b6939486c44ed75caab9f027876742f9132a3a59974";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Sub {
    #[serde(alias = "end")]
    EndRun,
    LoseClick,
    #[serde(alias = "trashProgram")]
    TrashProgram,
    ReturnToGrip,
    Net1,
    Net2,
    Net3,
    Core1,
}

impl Sub {
    // Resolve only the printed row, never the card itself. Encounters,
    // detached effects and public previews must agree on the same row.
    fn source(self) -> (&'static str, u8) {
        match self {
            Self::EndRun => ("ablative_barrier", 0),
            Self::LoseClick => ("m_i_c", 0),
            Self::TrashProgram => ("bloop", 1),
            Self::ReturnToGrip => ("f2p", 0),
            Self::Net1 => ("tithe", 0),
            Self::Net2 => ("ivik", 0),
            Self::Net3 => ("bathynomus", 0),
            Self::Core1 => ("bloop", 0),
        }
    }
}

const REBOOT: &str = "4542d6da66c2e7cd5a0cc41a8e147bb732fa1a855c4276a254a750d2151ff54a";

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(crate) enum Effect {
    #[serde(rename = "corp_click")]
    CorpClick,
    #[serde(rename = "gain_clicks_2")]
    GainClicks2,
    #[serde(rename = "gain_3")]
    Gain3,
    #[serde(rename = "gain_15")]
    Gain15,
    #[serde(rename = "link_1")]
    Link1,
    #[serde(rename = "mu_1")]
    Mu1,
    #[serde(rename = "draw_3")]
    Draw3,
    #[serde(rename = "draw_5")]
    Draw5,
    #[serde(rename = "mu_2")]
    Mu2,
    #[serde(rename = "mu_1_link_1")]
    Mu1Link1,
    #[serde(rename = "hand_size_2")]
    HandSize2,
}

impl Effect {
    fn permits(self, card: &Card) -> bool {
        use Effect::*;
        let (side, kind) = match self {
            CorpClick => (Side::Corp, Kind::Agenda),
            GainClicks2 | Gain3 | Gain15 => (Side::Corp, Kind::Operation),
            Draw3 | Draw5 => (Side::Runner, Kind::Event),
            Mu1 | Mu2 | Mu1Link1 => (Side::Runner, Kind::Hardware),
            Link1 | HandSize2 => (Side::Runner, Kind::Resource),
        };
        card.side == side && card.kind == kind && card.printed.rows == 0
    }
}

const INCOME: &str = "94686c7036afb6e5ba7cb27a3b672c7aa84d4a36792c69d014b417b9edc730cd";

const PACKETS: &str = "39f52e3c0824558b7e2e6deebdabbe179070502eb41e01458939c66e6b6e2109";

const CAPACITY: &str = "7d8f1690a1316d9c26d9e83e93a82ee1bcbba05f943bd71fa1add6db4d871542";

const DRAW: &str = "ed2fae0a62e4b672ac0ceb06f407b5e385de349e49ac7984d107ddec1cd1134a";

const CONDITIONAL: &str = "c56a3bff3cae174290d9dd469ea0311b4318cc539b28799e569a4cd299779136";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Condition {
    Unprotected,
    RezzedAsset,
    LargerHq,
    StoreCycle,
}

#[derive(Clone, Copy)]
pub(crate) struct Income {
    pub condition: Option<Condition>,
    pub load: u8,
    pub payout: u8,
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
    Capacity {
        #[serde(rename = "mod")]
        modifiers: Modifiers,
    },
    Breaker {
        target: String,
        fee: i16,
        batch: u16,
        pump_cost: i16,
        boost: i16,
    },
    Packets {
        click: bool,
        subs: Vec<Sub>,
    },
    Vanilla {
        subs: Vec<Sub>,
    },
    Reboot {
        effect: Effect,
    },
    Income {
        load: u8,
        payout: u8,
    },
    Conditional {
        condition: Condition,
        payout: u8,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
enum Extra {
    Breakers(Vec<Entry>),
    Vanilla(Vec<Entry>),
    Reboot(Vec<Entry>),
    Income(Vec<Entry>),
    Conditional(Vec<Entry>),
    Draw(Vec<Entry>),
    Capacity(Vec<Entry>),
    Packets(Vec<Entry>),
}

fn decode(bytes: &[u8], pin: &str) -> Result<Vec<Entry>, String> {
    let bytes = bytes.trim_ascii();
    if format!("{:x}", Sha256::digest(bytes)) != pin || primary_count() != 613 {
        return Err(if pin == MANIFEST {
            "Unverified breaker registry".into()
        } else if pin == PACKETS {
            "Unverified packet registry".into()
        } else if pin == CAPACITY {
            "Unverified capacity registry".into()
        } else if pin == DRAW {
            "Unverified income draw registry".into()
        } else if pin == CONDITIONAL {
            "Unverified conditional income registry".into()
        } else if pin == INCOME {
            "Unverified income registry".into()
        } else if pin == REBOOT {
            "Unverified Reboot registry".into()
        } else {
            "Unverified subroutine registry".into()
        });
    }
    let table = serde_json::from_slice::<Extra>(bytes).map_err(|e| e.to_string())?;
    match table {
        Extra::Breakers(rows) if pin == MANIFEST && rows.len() == 22 => Ok(rows),
        Extra::Vanilla(rows) if pin == VANILLA && rows.len() == 20 => Ok(rows),
        Extra::Reboot(rows) if pin == REBOOT && rows.len() == 11 => Ok(rows),
        Extra::Income(rows) if pin == INCOME && rows.len() == 5 => Ok(rows),
        Extra::Conditional(rows) if pin == CONDITIONAL && rows.len() == 4 => Ok(rows),
        Extra::Capacity(rows) if pin == CAPACITY && rows.len() == 20 => Ok(rows),
        Extra::Draw(rows) if pin == DRAW && rows.len() == 2 => Ok(rows),
        Extra::Packets(rows) if pin == PACKETS && rows.len() == 14 => Ok(rows),
        _ => Err("Wrong supplemental card group".into()),
    }
}

// Freeze the table before any graph, preview or reaction index uses it.
static TABLE: OnceLock<Vec<Entry>> = OnceLock::new();

/// Accept only a nonempty prefix of the reviewed manifest sequence.
pub fn install(tables: &[Vec<u8>]) -> Result<(), String> {
    const PINS: [&str; 8] = [
        MANIFEST,
        VANILLA,
        REBOOT,
        INCOME,
        CONDITIONAL,
        DRAW,
        CAPACITY,
        PACKETS,
    ];
    if tables.is_empty() || tables.len() > PINS.len() {
        return Err("Wrong number of supplemental tables".into());
    }
    let mut rows = Vec::new();
    for (bytes, pin) in tables.iter().zip(PINS) {
        rows.extend(decode(bytes, pin)?);
    }
    rows.sort_unstable_by_key(|e| e.index);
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
            Rules::Packets { click, subs }
                if c.kind == Kind::Ice
                    && c.side == Side::Corp
                    && c.strength.is_some()
                    && *click == c.subtypes.iter().any(|s| s == "bioroid")
                    && usize::from(c.printed.rows) == subs.len()
                    && !subs.is_empty()
                    && !subs
                        .iter()
                        .any(|s| matches!(s, Sub::LoseClick | Sub::ReturnToGrip)) => {}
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
            Rules::Capacity { modifiers } if modifiers.permits(c) => {}
            Rules::Reboot { effect } if effect.permits(c) => {}
            Rules::Income { load, payout }
                if c.side == Side::Corp
                    && c.kind == Kind::Asset
                    && c.printed.rows == 0
                    && c.cost.is_some()
                    && c.trash.is_some()
                    && *payout > 0
                    && load.is_multiple_of(*payout) => {}
            Rules::Conditional { condition, payout }
                if c.side == Side::Corp
                    && c.printed.rows == 0
                    && c.cost.is_some()
                    && c.trash.is_some()
                    && *payout > 0
                    && c.kind
                        == match condition {
                            Condition::Unprotected
                            | Condition::LargerHq
                            | Condition::StoreCycle => Kind::Asset,
                            Condition::RezzedAsset => Kind::Upgrade,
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

pub(crate) fn source(name: &str, index: u8) -> (&str, u8) {
    match id(name).and_then(extra).map(|e| &e.rules) {
        Some(Rules::Vanilla { subs } | Rules::Packets { subs, .. }) => subs
            .get(usize::from(index))
            .map_or((name, index), |s| s.source()),
        _ => (name, index),
    }
}

pub(crate) fn click_break(id: CardId) -> bool {
    extra(id).is_some_and(|e| matches!(e.rules, Rules::Packets { click: true, .. }))
}

pub(crate) fn income(id: CardId) -> Option<Income> {
    match &extra(id)?.rules {
        Rules::Income { load, payout } => Some(Income {
            condition: None,
            load: *load,
            payout: *payout,
        }),
        Rules::Conditional { condition, payout } => Some(Income {
            condition: Some(*condition),
            load: 0,
            payout: *payout,
        }),
        _ => None,
    }
}

pub(crate) fn effect(id: CardId) -> Option<Effect> {
    match &extra(id)?.rules {
        Rules::Reboot { effect } => Some(*effect),
        _ => None,
    }
}

pub(crate) fn is_ice(id: CardId) -> bool {
    extra(id).is_some_and(|e| e.card.card.kind == Kind::Ice)
}

pub(crate) fn empty_identity(id: CardId) -> bool {
    extra(id).is_some_and(|e| {
        e.card.card.kind == Kind::Identity && matches!(e.rules, Rules::Vanilla { .. })
    })
}

// The capacity registry admits only hand-size modifiers on Corp
// identities and memory on Runner identities. Both read live text.
pub(crate) fn capacity_identity(id: CardId) -> bool {
    extra(id).is_some_and(|e| {
        e.card.card.kind == Kind::Identity && matches!(e.rules, Rules::Capacity { .. })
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
