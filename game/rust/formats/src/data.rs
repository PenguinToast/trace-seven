//! Shared between the catalog compiler and the admission checks. Use ordered
//! collections in the generated files so identical inputs yield identical bytes.
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::OnceLock,
};

#[derive(Deserialize, Serialize)]
pub struct Current<'a> {
    #[serde(borrow)]
    pub cards: Vec<Card<'a>>,
    pub templates: BTreeMap<&'a str, Template<'a>>,
    pub bans: BTreeMap<&'a str, BanList<'a>>,
}

/// Availability is compiled into each card. Keep the original list to
/// explain a rejection to the submitting player, never the opposing seat.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BanList<'a> {
    pub name: &'a str,
    pub banned: BTreeSet<&'a str>,
    pub max_big_agendas: Option<u32>,
}

#[derive(Deserialize, Serialize)]
pub struct Historical<'a> {
    #[serde(borrow)]
    pub cards: Vec<Card<'a>>,
    pub reboot_cards: Vec<Card<'a>>,
    pub original: Publication<'a>,
    pub reboot: Publication<'a>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card<'a> {
    pub id: &'a str,
    #[serde(borrow)]
    pub title: Cow<'a, str>,
    pub side: &'a str,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub faction: &'a str,
    pub set: &'a str,
    pub subtypes: Vec<&'a str>,
    pub collaboration: Option<Vec<&'a str>>,
    pub formats: Vec<&'a str>,
    pub copies: u8,
    pub points: Option<u32>,
    pub min_size: u32,
    pub limit: Option<u32>,
    pub influence: Option<u32>,
}

#[derive(Deserialize, Serialize)]
pub struct Template<'a> {
    pub identity: &'a str,
    pub cards: BTreeMap<&'a str, u8>,
}

#[derive(Deserialize, Serialize)]
pub struct Publication<'a> {
    #[serde(borrow)]
    pub sets: BTreeMap<&'a str, Vec<&'a str>>,
    pub pools: Vec<Pool<'a>>,
    #[serde(default)]
    pub lists: Vec<List<'a>>,
    #[serde(default)]
    pub base: BTreeMap<&'a str, &'a str>,
}

#[derive(Deserialize, Serialize)]
pub struct Pool<'a> {
    pub id: &'a str,
    pub family: &'a str,
    pub list: &'a str,
    pub sets: Vec<&'a str>,
    pub lists: Vec<&'a str>,
    #[serde(skip)]
    pub current: OnceLock<String>,
    #[serde(skip)]
    pub members: OnceLock<HashSet<&'a str>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct List<'a> {
    pub id: &'a str,
    pub family: &'a str,
    pub banned: BTreeSet<&'a str>,
    pub banned_subtypes: BTreeSet<&'a str>,
    pub restricted: BTreeSet<&'a str>,
    pub points: BTreeMap<&'a str, u32>,
    pub penalty: BTreeMap<&'a str, u32>,
    pub universal: BTreeMap<&'a str, u32>,
    pub copy_limits: BTreeMap<&'a str, u32>,
    pub point_limit: Option<u32>,
    pub max_big_agendas: Option<u32>,
}
