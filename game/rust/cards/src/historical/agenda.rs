use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "hostile_takeover",
    &Definition {
        triggers: &[
            on(Event::Scored, Effect::Gain(7)),
            on(Event::Scored, Effect::BadPublicity(1)),
        ],
        ..Definition::EMPTY
    },
)];
