//! Validate seats, deck legality and executable card definitions at admission.
use super::{Deck, Side, Value, card, definition, id};
use serde::Deserialize;
use serde_json::value::RawValue;
use trace7_formats::Registration;

/// Check the whole registration before it can be selected or dealt. An
/// absent definition is distinct from an intentionally blank identity.
pub fn registration(raw: &RawValue, side: Side) -> Result<Deck, String> {
    let deck: Registration = serde_json::from_str(raw.get())
        .map_err(|_| "Choose a legal deck for this side and format.")?;
    register(deck.into_deck(), side)
}

fn register(deck: trace7_formats::Deck<'_>, side: Side) -> Result<Deck, String> {
    if deck.side != side.name() {
        return Err("Wrong seat".into());
    }
    let supported = |name: &str| {
        let print = id(name)?;
        if definition(print).is_none() {
            return Err(format!(
                "{} is unavailable in this version.",
                card(print).title
            ));
        }
        Ok(print)
    };
    let identity = supported(&deck.identity)?;
    let size = deck.cards.values().map(|&n| usize::from(n)).sum::<usize>();
    if !(5..=1024).contains(&size) {
        return Err("Invalid registration size".into());
    }
    // Report a stable missing print even when several cards lack definitions.
    let mut entries = deck.cards.into_iter().collect::<Vec<_>>();
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let mut copies = Vec::with_capacity(size);
    for (name, count) in entries {
        copies.extend(std::iter::repeat_n(supported(&name)?, count.into()));
    }
    Ok(Deck {
        identity,
        copies,
        format: deck.format.into_owned(),
    })
}

/// A room can only hand off a deck through this checked constructor.
pub struct RegisteredDeck(Deck);

impl RegisteredDeck {
    /// Restore a server-owned registration without applying today's deck
    /// construction rules. Game::inventory still checks size, identity,
    /// ownership and definitions before issuing physical copies.
    #[cfg(feature = "checkpoint")]
    pub fn from_recording(
        side: Side,
        format: &str,
        identity: &str,
        cards: &std::collections::BTreeMap<String, u32>,
    ) -> Result<Self, String> {
        let identity = id(identity)?;
        if identity.card().side != side {
            return Err("Wrong seat".into());
        }
        // deckCopies in the TypeScript engine sorts the print names.
        let mut copies = Vec::new();
        for (name, count) in cards {
            if *count as usize > 1024 - copies.len() {
                return Err("Invalid registration size".into());
            }
            copies.extend(std::iter::repeat_n(id(name)?, *count as usize));
        }
        Ok(Self(Deck {
            identity,
            copies,
            format: format.to_owned(),
        }))
    }

    pub fn checked(value: &Value, side: Side) -> Result<Self, String> {
        // serde also accepts struct fields as a positional sequence.
        // A network registration must always be an explicit object.
        if !value.is_object() {
            return Err(trace7_formats::Rejection::Invalid.to_string());
        }
        let list = trace7_formats::Deck::deserialize(value)
            .map_err(|_| trace7_formats::Rejection::Invalid.to_string())?;
        let deck = Registration::check(list).map_err(|e| e.to_string())?;
        register(deck.into_deck(), side).map(Self)
    }

    pub fn size(&self) -> usize {
        self.0.copies.len()
    }
}

pub struct Pair(pub(super) [Deck; 2]);

impl Pair {
    pub fn new(first: RegisteredDeck, second: RegisteredDeck) -> Result<Self, String> {
        let [corp, runner] = if first.0.identity.card().side == Side::Corp {
            [first.0, second.0]
        } else {
            [second.0, first.0]
        };
        if corp.identity.card().side != Side::Corp || runner.identity.card().side != Side::Runner {
            return Err("Wrong seat".into());
        }
        if !trace7_formats::can_pair_formats(&corp.format, &runner.format) {
            return Err("Pick matching introductory or constructed decks".into());
        }
        Ok(Self([corp, runner]))
    }

    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        let [left, right]: [&RawValue; 2] =
            serde_json::from_slice(bytes).map_err(|_| "Expected [corp, runner]")?;
        Self::new(
            RegisteredDeck(registration(left, Side::Corp)?),
            RegisteredDeck(registration(right, Side::Runner)?),
        )
    }
}
