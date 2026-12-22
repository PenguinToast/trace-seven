use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "la_costa_grid",
    &Definition {
        modifiers: &[Modifier::RemoteOnly],
        triggers: &[on(Event::TurnStarted, selection(Selection::AdvanceRoot))],
        ..Definition::EMPTY
    },
)];
