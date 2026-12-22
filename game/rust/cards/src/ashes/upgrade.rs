use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "la_costa_grid",
    &Definition {
        modifiers: &[Modifier::RemoteOnly],
        triggers: &[on(Event::TurnStarted, rule(CampaignEffect::AdvanceRoot))],
        ..Definition::EMPTY
    },
)];
