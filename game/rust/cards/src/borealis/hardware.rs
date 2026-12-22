use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "endurance",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(
                    Event::FirstSuccessfulRun,
                    Effect::Runner(RunnerEffect::Power(1)),
                ),
            ],
            abilities: &[action(
                Cost::Power(2),
                &[Effect::Runner(RunnerEffect::BreakAny(2))],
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
                    Effect::Runner(RunnerEffect::Response(Response::Core(1))),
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
