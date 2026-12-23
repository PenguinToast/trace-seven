//! Deck admission shared by the server and the standalone controller.
//! Historical lists are loaded only for an edition or Unlimited submission.
#[cfg(test)]
mod construction;
mod data;
mod deck;
mod history;

use data::{Card, Current, Template};
pub use deck::{Deck, Quantities, Registration};
use history::{Charges, Edition};
use std::{
    collections::{BTreeMap, HashMap},
    sync::LazyLock,
};

impl Card<'_> {
    fn copy_limit(&self, original: &str, print: &str) -> u8 {
        match (original, print) {
            ("ampere_cybernetics_for_anyone" | "nova_initiumia_catalyst_impetus", _) => {
                self.copies.min(1)
            }
            (_, "reboot_gandiva_therapeutics_tailored_security")
                if self.kind == "agenda" && self.points == Some(2) =>
            {
                self.copies.min(2)
            }
            _ => self.copies,
        }
    }

    fn outside(&self, faction: &str) -> bool {
        match &self.collaboration {
            Some(pair) => !pair.contains(&faction),
            None => self.faction != faction || self.faction.starts_with("neutral_"),
        }
    }
}

struct Catalog {
    cards: HashMap<&'static str, Card<'static>>,
    templates: BTreeMap<&'static str, Template<'static>>,
    limits: BTreeMap<&'static str, u32>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let data: Current =
        postcard::from_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/current.bin")))
            .expect("compiled card catalog");
    Catalog {
        cards: data.cards.into_iter().map(|p| (p.id, p)).collect(),
        templates: data.templates,
        limits: data.limits,
    }
});

/// Profiles may contain unfinished drafts. Validate named cards and editions
/// against the server's catalog without enforcing game admission rules.
pub fn profile_card(id: &str) -> Option<(&'static str, &'static str)> {
    let card = CATALOG.cards.get(id).or_else(|| history::additional(id))?;
    Some((card.side, card.kind))
}

/// Archives may include retired identities. Resolve display names from the
/// same catalog as deck admission, including archived and Reboot editions.
pub fn identity_title(id: &str) -> Option<&'static str> {
    let card = CATALOG.cards.get(id).or_else(|| history::additional(id))?;
    (card.kind == "identity").then(|| card.title.as_ref())
}

pub fn known_format(id: &str) -> bool {
    matches!(
        id,
        "starter"
            | "boosted"
            | "system_gateway"
            | "core"
            | "startup"
            | "standard"
            | "open"
            | "unlimited"
    ) || Edition::open(id).is_some()
}

pub fn fixed_list(format: &str) -> bool {
    matches!(format, "starter" | "boosted")
}

/// Like lists.ts canPair, given two admitted decks on opposing sides.
/// A room separately requires both decks to use the pinned edition.
pub fn can_pair_formats(left: &str, right: &str) -> bool {
    left == right || !fixed_list(left) && !fixed_list(right)
}

pub use history::current_format;

/// The public print pool uses the same pinned sets, design exclusions and
/// banned subtypes as deck admission. No decklist is needed to query it.
pub struct PublicEdition(Edition);

impl PublicEdition {
    pub fn open(format: &str) -> Option<Self> {
        Edition::open(format).map(Self)
    }

    pub fn includes(&self, name: &str) -> bool {
        CATALOG
            .cards
            .get(name)
            .or_else(|| history::additional(name))
            .is_some_and(|print| self.0.eligible(print))
    }
}

struct Rules<'a> {
    catalog: &'a Catalog,
    format: &'a str,
    edition: Option<Edition>,
}

impl Rules<'_> {
    fn card(&self, id: &str) -> Option<&Card<'static>> {
        self.catalog
            .cards
            .get(id)
            .or_else(|| self.edition.as_ref().and_then(|_| history::additional(id)))
    }

    fn eligible(&self, card: &Card<'_>) -> bool {
        match &self.edition {
            Some(edition) => edition.eligible(card),
            None => card.formats.contains(&self.format),
        }
    }

    // Alliance looks at the complete decklist, independent of card order.
    fn discounted(&self, deck: &Deck<'_>, card: &Card<'_>) -> bool {
        if !card.subtypes.contains(&"alliance") {
            return false;
        }
        let total = |matches: &dyn Fn(&Card<'_>) -> bool| -> u32 {
            deck.cards
                .iter()
                .filter(|(id, _)| self.card(id).is_some_and(matches))
                .map(|(_, &n)| u32::from(n))
                .sum()
        };
        match card.id {
            "mumba_temple" => total(&|p| p.kind == "ice") <= 15,
            "museum_of_history" => total(&|_| true) >= 50,
            "pad_factory" => deck.cards.get("pad_campaign").is_some_and(|&n| n >= 3),
            "mumbad_virtual_tour" => total(&|p| p.kind == "asset") >= 7,
            _ => total(&|p| p.faction == card.faction && !p.subtypes.contains(&"alliance")) >= 6,
        }
    }

    fn influence(
        &self,
        deck: &Deck<'_>,
        card: &Card<'_>,
        copies: u32,
        home: &Card<'static>,
        original: &str,
    ) -> Option<u32> {
        if !card.outside(home.faction) {
            return Some(0);
        }
        match card.influence {
            Some(cost) if cost > 0 && !self.discounted(deck, card) => {
                let free = u32::from(
                    original == "the_professor_keeper_of_knowledge" && card.kind == "program",
                );
                Some(cost * copies.saturating_sub(free))
            }
            Some(_) => Some(0),
            None if original == "ampere_cybernetics_for_anyone" && card.kind == "agenda" => Some(0),
            None => None,
        }
    }

    fn constructed(&self, deck: &Deck<'_>, identity: &Card<'static>) -> bool {
        if !self.eligible(identity) {
            return false;
        }
        let list = self.edition.as_ref().and_then(|edition| edition.list);
        let mut charges = Charges::default();
        if let Some(list) = list
            && !charges.include(list, identity.id, 1)
        {
            return false;
        }
        let original = self
            .edition
            .as_ref()
            .map_or(identity.id, |edition| edition.original(identity.id));
        let ampere = original == "ampere_cybernetics_for_anyone";
        let biotics = original == "custom_biotics_engineered_for_success";
        let mut factions = HashMap::<&str, u8>::new();
        let (mut size, mut influence, mut points, mut big) = (0u32, 0u32, 0u32, 0u32);
        for (design, &copies) in &deck.cards {
            let Some(card) = self.card(design) else {
                return false;
            };
            let agenda = card.kind == "agenda";
            if card.side != identity.side
                || card.kind == "identity"
                || !self.eligible(card)
                || copies == 0
                || copies > card.copy_limit(original, identity.id)
                || (biotics
                    && card
                        .collaboration
                        .as_ref()
                        .map_or(card.faction == "jinteki", |pair| pair.contains(&"jinteki")))
            {
                return false;
            }
            let n = u32::from(copies);
            if let Some(list) = list
                && (!list.within_limit(card.id, n) || !charges.include(list, card.id, n))
            {
                return false;
            }
            size += n;
            points += card.points.unwrap_or(0) * n;
            if agenda && card.points.is_some_and(|value| value >= 3) {
                big += n
            }
            let Some(cost) = self.influence(deck, card, n, identity, original) else {
                return false;
            };
            influence += cost;
            if ampere && agenda && !card.faction.starts_with("neutral_") {
                let count = factions.entry(card.faction).or_default();
                *count += 1;
                if *count > 2 {
                    return false;
                }
            }
        }
        if size < identity.min_size || !charges.within_limit(identity.limit, influence) {
            return false;
        }
        if identity.side == "runner" {
            return true;
        }
        let cap = self
            .catalog
            .limits
            .get(self.format)
            .copied()
            .or_else(|| list.and_then(|list| list.max_big_agendas));
        if cap.is_some_and(|limit| big > limit) {
            return false;
        }
        let required = 2 * (size.max(40) / 5) + 2;
        (required..=required + 1).contains(&points)
    }
}

impl Catalog {
    fn accepts(&self, deck: &Deck<'_>) -> bool {
        let (format, side) = (deck.format.as_ref(), deck.side.as_ref());
        let edition = match format {
            _ if fixed_list(format) => {
                return self
                    .templates
                    .get(format!("{format}-{side}").as_str())
                    .is_some_and(|list| {
                        list.identity == deck.identity.as_ref()
                            && list.cards.len() == deck.cards.len()
                            && list
                                .cards
                                .iter()
                                .all(|(&id, copies)| deck.cards.get(id) == Some(copies))
                    });
            }
            "system_gateway" | "core" | "startup" | "standard" | "open" => None,
            _ => {
                let Some(edition) = Edition::open(format) else {
                    return false;
                };
                Some(edition)
            }
        };
        let rules = Rules {
            catalog: self,
            format,
            edition,
        };
        let Some(identity) = rules.card(&deck.identity) else {
            return false;
        };
        identity.kind == "identity" && identity.side == side && rules.constructed(deck, identity)
    }
}
