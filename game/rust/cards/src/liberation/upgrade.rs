use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "the_holo_man",
    &Definition {
        triggers: &[on(Event::TurnStarted, order(Orders::Move))],
        abilities: &[action(
            Cost::ClickCredits(4),
            &[order(Orders::AdvanceLocal { base: 2, bonus: 1 })],
        )
        .once()],
        ..Definition::EMPTY
    },
)];
