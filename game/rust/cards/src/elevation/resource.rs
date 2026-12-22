use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "side_hustle",
    &Definition {
        ai: &[Hint::DeferredIncome],
        triggers: &[
            on(Event::Installed, Effect::Load(1)),
            on(Event::RunStarted, Effect::Load(1)),
            on(
                Event::RunStarted,
                Effect::Runner(RunnerEffect::TakeAndTrashAt {
                    minimum: 6,
                    draw: 1,
                }),
            ),
        ],
        ..Definition::EMPTY
    },
)];
