use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "the_holo_man",
    &Definition {
        turn_limits: &[TurnLimit::new("Place advancement counters", Usage::Source)],
        triggers: &[on(Event::TurnStarted, order(Orders::Move))],
        abilities: &[action(
            Cost::ClickCredits(4),
            &[order(Orders::AdvanceLocal { base: 2, bonus: 1 })],
            |p| Offer {
                detail: Some(Key("Choose a card in this server’s root or protecting it.")),
                ..Offer::new(Number(
                    "Place {0} advancement counters",
                    if p.installed_hq { 2 } else { 3 },
                ))
            },
        )
        .once()],
        ..Definition::EMPTY
    },
)];
