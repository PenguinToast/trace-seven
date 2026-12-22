use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "lat_ethical_freelancer",
    &Definition {
        triggers: &[on(Event::TurnEndsWithEqualHands, Effect::OptionalDraw(1))],
        ..Definition::EMPTY
    },
)];
