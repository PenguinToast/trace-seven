//! Printed-card registry and stable model vocabulary. Legality is an input to
//! deck construction, never a filter on the simulator's vocabulary.
use crate::deal::CardId;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[repr(u8)]
#[cfg_attr(feature = "checkpoint", derive(serde::Serialize))]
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

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize))]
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
    pub title: String,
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
    /// Same visible instructions as engine/ruleIndex.ts. Training only
    /// needs their count, so it needn't keep strings for every printed row.
    #[cfg(feature = "checkpoint")]
    pub labels: Box<[Box<str>]>,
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
    let printed = text
        .lines()
        .filter_map(|line| line.strip_prefix("[subroutine]"));
    let rows = printed.clone().count();
    Ok(Printed {
        rows: u8::try_from(rows).map_err(serde::de::Error::custom)?,
        trash_cost: trash_cost(&text),
        #[cfg(feature = "checkpoint")]
        labels: printed.map(|s| s.trim().into()).collect(),
    })
}

static CARDS: LazyLock<Vec<Card>> = LazyLock::new(|| {
    let mut cards: Vec<Card> =
        serde_json::from_str(include_str!("../../../data/cards.json")).expect("printed catalog");
    cards.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    assert!(cards.len() <= i16::MAX as usize && cards.windows(2).all(|p| p[0].id < p[1].id));
    cards
});

pub fn count() -> usize {
    CARDS.len()
}

pub fn id(name: &str) -> Result<CardId, String> {
    CARDS
        .binary_search_by(|c| c.id.as_str().cmp(name))
        .map(|i| (i + 1) as CardId)
        .map_err(|_| format!("Unknown print {name}"))
}

pub fn card(id: CardId) -> &'static Card {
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
    pub format: String,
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
            format: self.format.clone(),
        })
    }
}

// Complete Image names any design in the public format, even a Corp card
// or identity. The pinned membership differs from current legality. Keep the
// model vocabulary unchanged and refuse formats with missing designs.
pub(crate) fn nameable(corp: &str, runner: &str) -> Option<&'static [CardId]> {
    #[derive(Deserialize)]
    struct Group {
        formats: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Pool {
        ordered: BTreeMap<String, usize>,
        membership: Vec<Group>,
    }
    static NAMES: LazyLock<BTreeMap<String, Vec<CardId>>> = LazyLock::new(|| {
        let pool: Pool = serde_json::from_str(include_str!("../../../engine/cardPool2026.json"))
            .expect("public card pool");
        let mut names: BTreeMap<String, Vec<CardId>> = BTreeMap::new();
        let mut unsupported = std::collections::BTreeSet::new();
        // Base-catalog formats are in print-ID order in the public manifest.
        for (name, group) in pool.ordered {
            let formats = &pool.membership[group].formats;
            let Ok(print) = id(&name) else {
                unsupported.extend(formats);
                continue;
            };
            for format in formats {
                names.entry(format.clone()).or_default().push(print);
            }
        }
        names.retain(|format, _| !unsupported.contains(format));
        names
    });
    // A mixed pair of ordinary formats defaults to Open in the referee.
    let format = if corp == runner {
        corp
    } else if NAMES.contains_key(corp) && NAMES.contains_key(runner) {
        "open"
    } else {
        return None;
    };
    NAMES.get(format).map(Vec::as_slice)
}

static LISTS: LazyLock<BTreeMap<String, Registration>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/decks.json")).expect("registered decks")
});

pub fn registered(name: &str) -> Option<&'static Registration> {
    LISTS.get(name)
}

/// Only admit the six registered manual pairings. Compare the complete
/// card counts, format and identity so a custom list cannot reuse a name.
pub fn registered_pair(corp: &Registration, runner: &Registration) -> Result<[Deck; 2], String> {
    let matches_list = |list: &Registration, names: [&str; 2]| {
        names.into_iter().any(|name| {
            registered(name).is_some_and(|known| {
                list.format == known.format
                    && list.identity == known.identity
                    && list.cards == known.cards
                    && list.side == known.side
            })
        })
    };
    let gateway =
        matches_list(corp, ["built", "mirror"]) && matches_list(runner, ["docklands", "conduit"]);
    let teaching = corp.format == runner.format
        && matches_list(corp, ["starter-corp", "boosted-corp"])
        && matches_list(runner, ["starter-runner", "boosted-runner"]);
    if !gateway && !teaching {
        return Err("Use the TypeScript simulator for this matchup".into());
    }
    Ok([corp.expand(Side::Corp)?, runner.expand(Side::Runner)?])
}
