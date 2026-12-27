//! Shared data schema for the build-time compiler and runtime reader.
//! Ordinals are internal to a single build. External saves always use names.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, num::NonZeroU16};

pub const CURRENT_CARD_POOL: u8 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Side {
    Corp = 0,
    Runner = 1,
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

#[derive(Debug, Deserialize, Serialize)]
pub struct Face {
    pub title: String,
    pub text: String,
    pub art: String,
    #[serde(skip_serializing_if = "crate::omit_missing")]
    pub subtypes: Option<Vec<String>>,
}

/// Printed data only. Rules and effects belong to the card implementation.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub code: String,
    /// A printed trash symbol on the cost side of an ability.
    #[serde(default)]
    pub has_trash_cost: bool,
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
    #[serde(skip_serializing_if = "crate::omit_missing")]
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

#[derive(Serialize, Deserialize)]
pub(crate) struct Membership<'a> {
    pub since: u8,
    #[serde(borrow)]
    pub formats: Vec<&'a str>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Catalog<'a> {
    pub cards: Vec<Card>,
    pub requires_card_id: Vec<bool>,
    pub former_titles: BTreeMap<NonZeroU16, String>,
    // Reboot names append in publication order, independently of print order.
    pub reboot: Vec<NonZeroU16>,
    #[serde(borrow)]
    pub membership: Vec<Membership<'a>>,
    pub ordered: Vec<(NonZeroU16, usize)>,
    pub subtypes: BTreeMap<&'a str, u8>,
    pub fixed_corp: Vec<NonZeroU16>,
}
