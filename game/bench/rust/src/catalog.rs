//! Printed-card registry and stable model vocabulary. Legality is an input to
//! deck construction, never a filter on the simulator's vocabulary.
use crate::deal::CardId;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Corp,
    Runner,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::Corp => Self::Runner,
            Self::Runner => Self::Corp,
        }
    }
    pub fn is_corp(self) -> bool {
        self == Self::Corp
    }
    pub fn name(self) -> &'static str {
        if self.is_corp() { "corp" } else { "runner" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Agenda,
    Asset,
    Event,
    Hardware,
    Ice,
    Identity,
    Operation,
    Program,
    Resource,
    Upgrade,
}

#[derive(Debug, Deserialize)]
pub struct Card {
    pub id: String,
    // Compact checkpoint vocabulary, independent of the live display title.
    #[serde(skip)]
    pub compact_title: String,
    pub faction: String,
    pub side: Side,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub cost: Option<i16>,
    pub link: Option<i16>,
    pub advancement: Option<u8>,
    pub strength: Option<i16>,
    #[serde(rename = "text", deserialize_with = "printed_rules")]
    pub printed: Printed,
    pub memory: Option<u8>,
    pub points: Option<i8>,
    pub trash: Option<u8>,
    pub subtypes: Vec<String>,
    pub unique: bool,
    pub copies: u8,
}

#[derive(Debug)]
pub struct Printed {
    pub rows: u8,
    pub trash_cost: bool,
}

// The Back checks the cost before the first colon on each line, never a
// trash symbol mentioned in the effect (including its own printed text).
fn trash_cost(text: &str) -> bool {
    text.lines().any(|line| {
        line.split_once(':')
            .is_some_and(|(cost, _)| cost.contains("[trash]"))
    })
}

// Read the printed symbols once at catalog load. A quoted or gained
// subroutine is not a printed row, so only count leading markers.
fn printed_rules<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Printed, D::Error> {
    let text = String::deserialize(d)?;
    let rows = text
        .lines()
        .filter(|line| line.starts_with("[subroutine]"))
        .count();
    Ok(Printed {
        rows: u8::try_from(rows).map_err(serde::de::Error::custom)?,
        trash_cost: trash_cost(&text),
    })
}

static CARDS: LazyLock<Vec<Card>> = LazyLock::new(|| {
    let mut cards: Vec<Card> =
        serde_json::from_str(include_str!("../../../data/cards.json")).expect("printed catalog");
    let mut titles: BTreeMap<String, String> =
        serde_json::from_str(include_str!("../compact_titles.json")).expect("compact titles");
    assert_eq!(
        titles.len(),
        cards.len(),
        "Compact print vocabulary changed"
    );
    for c in &mut cards {
        c.compact_title = titles.remove(&c.id).expect("Missing compact title");
        assert!(!c.compact_title.is_empty());
    }
    cards.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    assert!(cards.len() <= i16::MAX as usize && cards.windows(2).all(|p| p[0].id < p[1].id));
    cards
});

pub(crate) fn primary_count() -> usize {
    CARDS.len()
}

pub fn count() -> usize {
    #[cfg(feature = "catalog-probe")]
    return primary_count() + crate::catalog_probe::len();
    #[cfg(not(feature = "catalog-probe"))]
    primary_count()
}

#[inline]
pub fn policy_prints(_words: &mut [i16]) {
    #[cfg(feature = "catalog-probe")]
    crate::catalog_probe::project(_words);
}

pub fn id(name: &str) -> Result<CardId, String> {
    #[cfg(feature = "catalog-probe")]
    if let Some(id) = crate::catalog_probe::id(name) {
        return Ok(id);
    }
    CARDS
        .binary_search_by(|c| c.id.as_str().cmp(name))
        .map(|i| (i + 1) as CardId)
        .map_err(|_| format!("Unknown print {name}"))
}

pub fn card(id: CardId) -> &'static Card {
    #[cfg(feature = "catalog-probe")]
    if id as usize > primary_count() {
        return crate::catalog_probe::card(id);
    }
    &CARDS[id as usize - 1]
}

#[derive(Deserialize)]
pub struct Registration {
    pub identity: String,
    pub side: Side,
    pub cards: BTreeMap<String, usize>,
    pub format: String,
}

#[derive(Clone)]
pub struct Deck {
    pub identity: CardId,
    pub copies: Vec<CardId>,
    pub goal: u8,
}

impl Registration {
    /// Expand an engine-validated registration. The oracle owns format checks
    /// and special deck construction exceptions.
    pub fn expand(&self, expected: Side) -> Result<Deck, String> {
        let identity = id(&self.identity)?;
        if expected != self.side
            || card(identity).side != self.side
            || card(identity).kind != Kind::Identity
        {
            return Err("Registration has wrong identity or seat".to_string());
        }
        let mut copies = Vec::with_capacity(64);
        for (name, n) in &self.cards {
            let print = id(name)?;
            if card(print).kind == Kind::Identity
                || card(print).side != self.side
                || *n == 0
                || *n > card(print).copies as usize
            {
                return Err(format!("Invalid registration for {name}"));
            }
            copies.extend(std::iter::repeat_n(print, *n));
        }
        if copies.len() < 5 {
            return Err("Cannot draw an opening hand".to_string());
        }
        Ok(Deck {
            identity,
            copies,
            goal: if self.format == "starter" { 6 } else { 7 },
        })
    }
}
