//! The rules catalog. Print identifiers in a running game are compact,
//! ordered indices. An archive or protocol always carries the stable name.
mod data;
mod pool;
pub use pool::{CURRENT_CARD_POOL, LAST_UNVERSIONED_POOL, Scope, nameable, solo_card_format};
mod systems;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{fmt, num::NonZeroU16, str::FromStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Side {
    Corp = 0,
    Runner = 1,
}

impl Side {
    pub const fn other(self) -> Self {
        match self {
            Self::Corp => Self::Runner,
            Self::Runner => Self::Corp,
        }
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::Corp => "corp",
            Self::Runner => "runner",
        }
    }
    pub const fn is_corp(self) -> bool {
        matches!(self, Self::Corp)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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

impl Kind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Agenda => "agenda",
            Self::Asset => "asset",
            Self::Event => "event",
            Self::Hardware => "hardware",
            Self::Ice => "ice",
            Self::Identity => "identity",
            Self::Operation => "operation",
            Self::Program => "program",
            Self::Resource => "resource",
            Self::Upgrade => "upgrade",
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Face {
    pub title: String,
    pub text: String,
    pub art: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtypes: Option<Vec<String>>,
}

/// Printed data only. Rules and effects belong to the card implementation.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub code: String,
    pub title: String,
    pub text: String,
    pub art: String,
    pub faces: Vec<Face>,
    pub designer: String,
    pub artist: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub side: Side,
    pub subtypes: Vec<String>,
    pub set: String,
    pub faction: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collaboration: Option<Vec<String>>,
    pub formats: Vec<String>,
    pub cost: Option<i16>,
    pub strength: Option<i16>,
    pub link: i16,
    pub memory: Option<i16>,
    pub trash: Option<i16>,
    pub advancement: Option<i16>,
    pub points: Option<i16>,
    pub unique: bool,
    pub copies: u8,
    pub min_size: u8,
    pub limit: Option<u8>,
    pub influence: Option<u8>,
}

impl Card {
    pub fn has_subtype(&self, subtype: &str) -> bool {
        self.subtypes.iter().any(|s| s == subtype)
    }
}

#[derive(Clone, Copy, Hash, Eq, PartialEq, Ord, PartialOrd)]
#[repr(transparent)]
pub struct PrintId(NonZeroU16);

impl PrintId {
    /// For indexing per-print tables within this process only.
    pub const fn index(self) -> usize {
        self.0.get() as usize - 1
    }
    pub fn card(self) -> &'static Card {
        card(self)
    }
    pub fn name(self) -> &'static str {
        &card(self).id
    }
}

impl fmt::Display for PrintId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
impl fmt::Debug for PrintId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
impl FromStr for PrintId {
    type Err = String;
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        id(name)
    }
}

impl Serialize for PrintId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}
impl<'de> Deserialize<'de> for PrintId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Name;
        impl de::Visitor<'_> for Name {
            type Value = PrintId;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a known print name")
            }
            fn visit_str<E: de::Error>(self, name: &str) -> Result<Self::Value, E> {
                id(name).map_err(E::custom)
            }
        }
        d.deserialize_str(Name)
    }
}

pub fn id(name: &str) -> Result<PrintId, String> {
    data::lookup(name).ok_or_else(|| format!("Unknown card: {name}"))
}
pub fn card(print: PrintId) -> &'static Card {
    &all()[print.index()]
}
/// All executable prints, including scenario-only pieces. Use a public
/// scope for naming menus, never the contents of a deck or this full slice.
pub fn all() -> &'static [Card] {
    &data::CATALOG.cards
}
pub fn count() -> usize {
    all().len()
}
pub fn prints() -> impl ExactSizeIterator<Item = PrintId> + DoubleEndedIterator {
    (1..=count() as u16).map(|n| PrintId(NonZeroU16::new(n).unwrap()))
}

#[cfg(test)]
mod tests;
