//! Published editions pin a pool and a compatible list independently.
//! Never replace their set membership with the latest printing index.
use crate::{
    CATALOG, Card,
    data::{Historical, List, Publication},
};
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

type Designs<'a> = HashSet<&'a str>;

#[derive(Default)]
pub(super) struct Charges {
    restricted: u32,
    points: u32,
    penalty: u32,
    universal: u32,
}

impl List<'_> {
    fn eligible(&self, card: &Card<'_>) -> bool {
        !self.banned.contains(card.id)
            && !card
                .subtypes
                .iter()
                .any(|kind| self.banned_subtypes.contains(kind))
    }

    pub fn within_limit(&self, id: &str, copies: u32) -> bool {
        self.copy_limits
            .get(id)
            .is_none_or(|&limit| limit == 0 || copies <= limit)
    }
}

impl Charges {
    /// Identity and distinct designs consume one restricted slot and pay
    /// points once each. The two influence systems count individual copies.
    pub fn include(&mut self, list: &List<'_>, id: &str, copies: u32) -> bool {
        self.restricted += u32::from(list.restricted.contains(id));
        self.points += list.points.get(id).copied().unwrap_or(0);
        self.penalty += list.penalty.get(id).copied().unwrap_or(0) * copies;
        self.universal += list.universal.get(id).copied().unwrap_or(0) * copies;
        self.restricted <= 1 && list.point_limit.is_none_or(|limit| self.points <= limit)
    }

    pub fn within_limit(&self, printed: Option<u32>, spent: u32) -> bool {
        printed.is_none_or(|limit| {
            let available = if self.penalty == 0 {
                limit
            } else {
                limit.saturating_sub(self.penalty).max(1)
            };
            spent + self.universal <= available
        })
    }
}

struct History {
    cards: HashMap<&'static str, Card<'static>>,
    unlimited: Designs<'static>,
    original: Publication<'static>,
    reboot: Publication<'static>,
}

static HISTORY: LazyLock<History> = LazyLock::new(|| {
    let Historical {
        cards: source,
        reboot_cards,
        original,
        reboot,
    } = postcard::from_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/history.bin")))
        .expect("compiled edition catalog");
    let mut cards = HashMap::with_capacity(source.len() + reboot_cards.len());
    let mut unlimited: Designs = CATALOG
        .cards
        .values()
        .filter(|p| p.formats.contains(&"open"))
        .map(|p| p.id)
        .collect();
    for card in source {
        if !matches!(
            card.set,
            "terminal_directive_campaign" | "draft" | "napd_multiplayer"
        ) {
            unlimited.insert(card.id);
        }
        cards.insert(card.id, card);
    }
    cards.extend(reboot_cards.into_iter().map(|p| (p.id, p)));
    History {
        cards,
        unlimited,
        original,
        reboot,
    }
});

pub(super) struct Edition {
    members: &'static Designs<'static>,
    pub list: Option<&'static List<'static>>,
}

#[cfg(test)]
pub(super) fn unlimited() -> impl Iterator<Item = &'static str> {
    HISTORY.unlimited.iter().copied()
}

pub(super) fn additional(id: &str) -> Option<&'static Card<'static>> {
    HISTORY.cards.get(id)
}

fn legacy_id(pool: &str, list: &str) -> Option<&'static str> {
    match (pool, list) {
        ("standard-vantage_point", "standard_balance_update_26_08") => Some("standard"),
        ("standard-vantage_point", "") => Some("open"),
        ("startup-vantage_point", "startup_balance_update_26_09") => Some("startup"),
        ("eternal-vantage_point", "") => Some("unlimited"),
        _ => None,
    }
}

/// Publications are newest first. Resolve the moving preference only when
/// creating a table, preserving short IDs already stored by older clients.
pub fn current_format(family: &str) -> Option<&'static str> {
    let pool = HISTORY
        .original
        .pools
        .iter()
        .chain(&HISTORY.reboot.pools)
        .find(|pool| pool.family == family)?;
    Some(legacy_id(pool.id, pool.list).unwrap_or_else(|| {
        pool.current
            .get_or_init(|| format!("history:{}:{}", pool.id, pool.list))
    }))
}

impl Edition {
    pub fn open(format: &str) -> Option<Self> {
        if format == "unlimited" {
            return Some(Self {
                members: &HISTORY.unlimited,
                list: None,
            });
        }
        let (pool, id) = format.strip_prefix("history:")?.split_once(':')?;
        // These combinations have only the existing short format IDs.
        if legacy_id(pool, id).is_some() {
            return None;
        }
        for publication in [&HISTORY.original, &HISTORY.reboot] {
            let Some(edition) = publication.pools.iter().find(|p| p.id == pool) else {
                continue;
            };
            let list = if id.is_empty() {
                None
            } else {
                if !edition.lists.contains(&id) {
                    return None;
                }
                Some(
                    publication
                        .lists
                        .iter()
                        .find(|l| l.id == id && l.family == edition.family)?,
                )
            };
            // Store a single membership set across every list for this pool.
            let members = edition.members.get_or_init(|| {
                edition
                    .sets
                    .iter()
                    .flat_map(|set| publication.sets[set].iter().copied())
                    .collect()
            });
            return Some(Self { members, list });
        }
        None
    }

    pub fn eligible(&self, card: &Card<'_>) -> bool {
        self.members.contains(card.id) && self.list.is_none_or(|list| list.eligible(card))
    }

    pub fn original(&self, id: &'static str) -> &'static str {
        HISTORY.reboot.base.get(id).copied().unwrap_or(id)
    }
}

#[cfg(test)]
mod tests;
