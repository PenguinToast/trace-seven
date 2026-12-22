//! Selections with physical targets and their captured locations.
use crate::{CorpEffect, Effect};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Debug)]
pub struct Swap {
    pub outgoing: &'static str,
    pub outgoing_hint: &'static str,
    pub incoming: &'static str,
    pub incoming_hint: &'static str,
    pub after: Option<FollowUp>,
}

impl crate::Definition {
    pub fn swap(&self) -> Option<&Swap> {
        match self.order_rule {
            Some(crate::orders::Rule::Swap(rule)) => Some(rule),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct FollowUp {
    pub prompt: &'static str,
    pub effect: fn(Slot) -> Effect,
}

/// A placement can open other decisions before its originating ability
/// resumes. Bind the location once, before either card leaves its zone.
pub struct Slot {
    pub site: Site,
    pub ice: bool,
    pub position: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Site {
    Hq,
    Rd,
    Archives,
    Remote(u16),
}

impl Site {
    pub fn id(self) -> Cow<'static, str> {
        match self {
            Self::Hq => "hq".into(),
            Self::Rd => "rd".into(),
            Self::Archives => "archives".into(),
            Self::Remote(n) => format!("remote{n}").into(),
        }
    }
}

impl FollowUp {
    pub fn bind(&self, server: &str, ice: bool, position: usize) -> Result<Effect, &'static str> {
        let site = match server {
            "hq" => Site::Hq,
            "rd" => Site::Rd,
            "archives" => Site::Archives,
            id => id
                .strip_prefix("remote")
                .and_then(|s| s.parse().ok())
                .map(Site::Remote)
                .ok_or("Unknown swap server")?,
        };
        Ok((self.effect)(Slot {
            site,
            ice,
            position,
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    InstallInOtherRemote(u32),
    Swap,
    SwapIn(u32),
    SwapApproached,
    JackOut {
        ice: bool,
        position: usize,
        site: Site,
    },
    TrashForNet(u8),
    AdvanceRoot,
    TopOfDeck,
}

pub(crate) const fn selection(effect: Selection) -> Effect {
    Effect::Corp(CorpEffect::SelectCards(effect))
}
