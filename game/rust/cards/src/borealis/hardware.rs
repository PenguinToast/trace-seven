use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "endurance",
        &Definition {
            turn_limits: &[TurnLimit::new("Power gain", Usage::SuccessfulRun)],
            reactions: &[Reaction::fixed(Event::FirstSuccessfulRun)],
            modifiers: &[Modifier::Memory(2)],
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(
                    Event::FirstSuccessfulRun,
                    Effect::Runner(RunnerEffect::Power(1)),
                ),
            ],
            abilities: &[encounter(
                Cost::Power(2),
                Encounter::Break {
                    count: 2,
                    host_only: false,
                },
                |_| Offer {
                    label: Label::Custom(Key(
                        "Spend 2 power counters to break up to 2 subroutines",
                    )),
                    cost: Some(Key("2 power")),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Break up to {0}", 2))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ghosttongue",
        &Definition {
            modifiers: &[Modifier::EventDiscount(1)],
            triggers: &[on(
                Event::Installed,
                Effect::Damage(crate::behavior::Damage::Core, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "marrow",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::MaxHand(3)],
            triggers: &[
                on(
                    Event::Installed,
                    Effect::Damage(crate::behavior::Damage::Core, 1),
                ),
                on(
                    Event::Scored,
                    Effect::Runner(RunnerEffect::Response(Response::Sabotage(1))),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
];
