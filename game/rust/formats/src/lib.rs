//! Deck admission shared by the server and the standalone controller.
//! Historical lists are loaded only for an edition or Unlimited submission.
#[cfg(test)]
#[macro_use]
#[path = "../../rulings.rs"]
mod rulings;
#[cfg(test)]
mod construction;
mod data;
mod deck;
mod history;
mod printed;

use data::{Card, Current, Template};
pub use deck::{Deck, Quantities, Registration, Rejection};
use history::{Charges, Edition};
use std::{
    collections::{BTreeMap, HashMap},
    sync::LazyLock,
};

impl Card<'_> {
    fn copy_limit(&self, rules: printed::Identity) -> u8 {
        if rules.singleton {
            self.copies.min(1)
        } else if self.kind == "agenda" && self.points == Some(2) {
            self.copies
                .min(rules.two_point_limit.unwrap_or(self.copies))
        } else {
            self.copies
        }
    }

    fn belongs_to(&self, faction: &str) -> bool {
        self.collaboration
            .as_ref()
            .map_or(self.faction == faction, |pair| pair.contains(&faction))
    }

    fn can_import(&self, identity: &Card<'_>, rules: printed::Identity) -> bool {
        !rules
            .excluded_faction
            .is_some_and(|name| self.belongs_to(name))
            && (!self.outside(identity.faction)
                || self.influence.is_some()
                || (rules.faction_agendas.is_some() && self.kind == "agenda"))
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
    bans: BTreeMap<&'static str, data::BanList<'static>>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let data: Current =
        postcard::from_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/current.bin")))
            .expect("compiled card catalog");
    Catalog {
        cards: data.cards.into_iter().map(|p| (p.id, p)).collect(),
        templates: data.templates,
        bans: data.bans,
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
        use printed::Discount::*;
        match printed::alliance(card.id) {
            AtMost(kind, cap) => total(&|p| p.kind == kind) <= cap,
            AtLeast(kind, min) => total(&|p| p.kind == kind) >= min,
            Size(min) => total(&|_| true) >= min,
            Copies(id, min) => deck.cards.get(id).is_some_and(|&n| n >= min),
            NonAllianceInFaction(min) => {
                total(&|p| p.faction == card.faction && !p.subtypes.contains(&"alliance")) >= min
            }
        }
    }

    fn import_cost(
        &self,
        deck: &Deck<'_>,
        card: &Card<'_>,
        copies: u32,
        home: &Card<'static>,
        rules: printed::Identity,
    ) -> Option<u32> {
        if !card.can_import(home, rules) {
            return None;
        }
        self.influence(deck, card, copies, home, rules)
    }

    // Influence is still meaningful in a draft containing an excluded faction.
    fn influence(
        &self,
        deck: &Deck<'_>,
        card: &Card<'_>,
        copies: u32,
        home: &Card<'static>,
        rules: printed::Identity,
    ) -> Option<u32> {
        if !card.outside(home.faction) {
            return Some(0);
        }
        match card.influence {
            Some(cost) if cost > 0 && !self.discounted(deck, card) => {
                let free = u32::from(rules.free_first_program && card.kind == "program");
                Some(cost * copies.saturating_sub(free))
            }
            Some(_) => Some(0),
            None if rules.faction_agendas.is_some() && card.kind == "agenda" => Some(0),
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
        let rules = printed::identity(identity.id, original);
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
                || copies > card.copy_limit(rules)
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
            let Some(cost) = self.import_cost(deck, card, n, identity, rules) else {
                return false;
            };
            influence += cost;
            if let Some(maximum) = rules.faction_agendas
                && agenda
                && !card.faction.starts_with("neutral_")
            {
                let count = factions.entry(card.faction).or_default();
                *count += 1;
                if *count > maximum {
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
            .bans
            .get(self.format)
            .and_then(|list| list.max_big_agendas)
            .or_else(|| list.and_then(|list| list.max_big_agendas));
        if cap.is_some_and(|limit| big > limit) {
            return false;
        }
        let required = required_agenda_points(size);
        (required..=required + 1).contains(&points)
    }
}

/// Construction constraints for a current singleton identity. Candidate
/// lists must still pass full registration, including format-specific bans.
pub struct Singleton {
    home: &'static Card<'static>,
    rules: printed::Identity,
}

impl Singleton {
    pub fn for_identity(id: &str) -> Option<Self> {
        let home = CATALOG.cards.get(id)?;
        let rules = printed::identity(home.id, home.id);
        rules.singleton.then_some(Self { home, rules })
    }

    pub fn accepts_faction(&self, card: &str) -> bool {
        CATALOG
            .cards
            .get(card)
            .is_some_and(|c| c.can_import(self.home, self.rules))
    }

    pub fn agendas_per_faction(&self) -> Option<u8> {
        self.rules.faction_agendas
    }

    pub fn required_points(&self) -> u32 {
        if self.home.side == "corp" {
            required_agenda_points(self.home.min_size)
        } else {
            0
        }
    }
}

fn required_agenda_points(size: u32) -> u32 {
    2 * (size.max(40) / 5) + 2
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
