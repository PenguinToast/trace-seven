use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "anthill_excavation_contract",
        &Definition {
            ai: &[Hint::DeferredIncome],
            triggers: &[
                on(Event::Rezzed, Effect::Load(8)),
                on(Event::TurnStarted, Effect::Take(4)),
                on(Event::TurnStarted, Effect::Draw(1)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "public_access_plaza",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(1)),
                on(Event::TrashedRezzedByRunner, order(Orders::ThreatTag(2))),
            ],
            ..Definition::EMPTY
        },
    ),
];
