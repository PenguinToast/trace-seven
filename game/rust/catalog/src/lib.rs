//! The rules catalog. Print identifiers in a running game are compact,
//! ordered indices. An archive or protocol always carries the stable name.
mod data;
mod model;
mod pool;
pub use model::{CURRENT_CARD_POOL, Card, Face, Kind, Side};
pub use pool::{ICE_TYPES, LAST_UNVERSIONED_POOL, Scope, nameable, solo_card_format};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{fmt, num::NonZeroU16, str::FromStr};

// The public print format omits absent collaboration and face subtype
// fields. The build script always writes their positional Option tags.
fn omit_missing<T>(value: &Option<T>) -> bool {
    value.is_none()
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

impl Card {
    pub fn is_run_event(&self) -> bool {
        self.kind == Kind::Event && self.has_subtype("run")
    }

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
    /// Distinguish ambiguous or renamed Heist prints in replay captions.
    pub fn requires_card_id(self) -> bool {
        data::CATALOG.requires_card_id[self.index()]
    }
    /// An explicit reference can name only this print and its disclosed face.
    /// Earlier system titles are valid only on the front of the same design.
    pub fn matches_title(self, face: usize, title: &str) -> bool {
        if face == 0 {
            self.card().title == title
                || data::CATALOG
                    .former_titles
                    .get(&self.0)
                    .is_some_and(|t| t == title)
        } else {
            self.card()
                .faces
                .get(face - 1)
                .is_some_and(|f| f.title == title)
        }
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
