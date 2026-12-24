use super::super::puzzles;
use super::{ManualMatch, Match, Result, SIDES, Side, UNSUPPORTED};
pub(super) use crate::native::matches::heist::recorded::retired as retired_heist;
use serde_json::{Value, json};
use trace7_live::manual::{Pair, RegisteredDeck};

mod raid;

pub(super) fn is_room(m: &Match) -> bool {
    m.option("room").is_string()
}

/// An omitted pin has a historical meaning. An invalid pin must never
/// wrap to a different card pool or select the unversioned fallback.
pub(super) fn published_pool(pin: Option<&Value>) -> std::result::Result<Option<u8>, &'static str> {
    pin.map(|v| {
        v.as_u64()
            .and_then(|p| u8::try_from(p).ok())
            .filter(|p| (1..=trace7_live::manual::CURRENT_CARD_POOL).contains(p))
            .ok_or("pool")
    })
    .transpose()
}

pub(super) fn open(m: &Match, pool: u8) -> Result<ManualMatch> {
    if !(1..=trace7_live::manual::CURRENT_CARD_POOL).contains(&pool) {
        return Err(UNSUPPORTED.into());
    }
    if m.is_heist() {
        return raid::open(m, pool);
    }
    if !m.option("puzzle").is_null() {
        let mut definition = m.option("puzzleDefinition").clone();
        if puzzles::seed(m).map_err(|_| UNSUPPORTED)? != m.seed {
            return Err(UNSUPPORTED.into());
        }
        let decks = trace7_live::manual::puzzle::decks(&definition).map_err(|_| UNSUPPORTED)?;
        for side in SIDES {
            let seat = m.deck(side);
            let expected = &decks[side.name()];
            if (m.owner(side) == "AI") == (definition["side"] == side.name())
                || seat.format != "puzzle"
                || expected["identity"].as_str() != seat.identity.as_deref()
                || expected["cards"] != json!(seat.cards)
            {
                return Err(UNSUPPORTED.into());
            }
        }
        // A live puzzle uses the registration from the attempted game.
        // The author's solution pool only governs the separate demo.
        definition["solutionPool"] = pool.into();
        return ManualMatch::from_recorded_puzzle(&definition).map_err(|_| UNSUPPORTED.into());
    }
    let restore = |side| {
        let deck = m.deck(side);
        RegisteredDeck::from_recording(
            side,
            &deck.format,
            deck.identity.as_deref().ok_or(UNSUPPORTED)?,
            deck.cards.as_ref().ok_or(UNSUPPORTED)?,
        )
        .map_err(|_| UNSUPPORTED)
    };
    let pair = Pair::new(restore(Side::Corp)?, restore(Side::Runner)?).map_err(|_| UNSUPPORTED)?;
    let game = if is_room(m) {
        ManualMatch::from_room_at(&m.seed, pair, pool)
    } else if m.option("mission").is_string() && m.option("fullGame") == true {
        // Full-game story milestones use the ordinary deal and victory rules.
        ManualMatch::from_pair_at(&m.seed, pair, pool)
    } else {
        ManualMatch::scenario_at(
            &m.seed,
            pair,
            m.option("mission").as_str(),
            m.settings.get("setup"),
            pool,
        )
    };
    game.map_err(|_| UNSUPPORTED.into())
}

pub(super) fn restore_placement(m: &mut Match) -> Result<()> {
    raid::restore_placement(m)
}
