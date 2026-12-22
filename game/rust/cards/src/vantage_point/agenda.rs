use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "melies_city_luxury_line",
    &Definition {
        steal_clicks: 1,
        triggers: &[on(Event::Scored, Effect::GainClicks(1))],
        reactions: &[Reaction::fixed(Event::Scored)],
        ..Definition::EMPTY
    },
)];
