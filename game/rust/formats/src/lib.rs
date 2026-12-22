//! Deck admission shared by the server and the standalone controller.
//! Historical lists are loaded only for an edition or Unlimited submission.
mod deck;
mod history;

pub use deck::{Deck, Quantities};
use history::{Charges, Edition};
use serde::Deserialize;
use std::{borrow::Cow, collections::HashMap, sync::LazyLock};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card<'a> {
    id: &'a str,
    #[serde(borrow)]
    title: Cow<'a, str>,
    side: &'a str,
    #[serde(rename = "type")]
    kind: &'a str,
    faction: &'a str,
    set: &'a str,
    subtypes: Vec<&'a str>,
    collaboration: Option<Vec<&'a str>>,
    formats: Vec<&'a str>,
    copies: u8,
    points: Option<u32>,
    min_size: u32,
    limit: Option<u32>,
    influence: Option<u32>,
}

impl Card<'_> {
    fn outside(&self, faction: &str) -> bool {
        match &self.collaboration {
            Some(pair) => !pair.contains(&faction),
            None => self.faction != faction || self.faction.starts_with("neutral_"),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BanList<'a> {
    #[serde(borrow)]
    banned: Vec<&'a str>,
    max_big_agendas: Option<u32>,
}

struct Catalog {
    cards: HashMap<&'static str, Card<'static>>,
    templates: HashMap<&'static str, Deck<'static>>,
    limits: HashMap<&'static str, BanList<'static>>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let source: Vec<Card> =
        serde_json::from_slice(include_bytes!("../../../data/cards.json")).expect("card catalog");
    let templates = serde_json::from_slice(include_bytes!("../../../data/decks.json"))
        .expect("starter decklists");
    let limits: HashMap<&str, BanList> =
        serde_json::from_slice(include_bytes!("../../../data/banLists.json"))
            .expect("current balance lists");
    let mut cards: HashMap<_, _> = source.into_iter().map(|card| (card.id, card)).collect();
    // The source flags describe the pool before bans. Remove a banned
    // design only from the affected format, including identity bans.
    for (format, list) in &limits {
        for design in &list.banned {
            if let Some(card) = cards.get_mut(design) {
                card.formats.retain(|name| name != format);
            }
        }
    }
    Catalog {
        cards,
        templates,
        limits,
    }
});

/// Accept exactly one submitted Deck. Unsupported formats, ambiguous input
/// and malformed lists cannot grant admission.
pub fn valid(bytes: &[u8]) -> bool {
    manual_deck(bytes).is_some()
}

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

/// Interpret a registration once, including the exact format and list.
/// The live game separately requires an executable definition for every print.
pub fn manual_deck(bytes: &[u8]) -> Option<Deck<'_>> {
    deck::decode(bytes).filter(|deck| deck.named() && CATALOG.accepts(deck))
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
        let singleton = ampere || original == "nova_initiumia_catalyst_impetus";
        let professor = original == "the_professor_keeper_of_knowledge";
        let biotics = original == "custom_biotics_engineered_for_success";
        let gandiva = identity.id == "reboot_gandiva_therapeutics_tailored_security";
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
                || copies > card.copies
                || (singleton && copies > 1)
                || (gandiva && agenda && card.points == Some(2) && copies > 2)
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
            if card.outside(identity.faction) {
                match card.influence {
                    Some(cost) if cost > 0 && !self.discounted(deck, card) => {
                        let free = u32::from(professor && card.kind == "program");
                        influence += cost * (n - free);
                    }
                    Some(_) => {}
                    None if ampere && agenda => {}
                    None => return false,
                }
            }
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
            .and_then(|list| list.max_big_agendas)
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
                        list.identity == deck.identity && list.cards == deck.cards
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
