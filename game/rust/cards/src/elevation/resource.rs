use crate::shared::prelude::*;

const SIDE_HUSTLE_TARGET: i16 = 6;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "rent_rioters",
        &Definition {
            abilities: &[action(Cost::ClickAndTrash(3), &[Effect::Gain(9)], |_| {
                Offer {
                    cue: Some("credits"),
                    badge: Badge::Hidden,
                    dynamic: Some("resource-action"),
                    ..Offer::gain(9)
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "side_hustle",
        &Definition {
            reactions: &[Reaction::new(Event::RunStarted, |g| {
                (g.credits() < SIDE_HUSTLE_TARGET - 1).then_some(OrderHint::FIXED)
            })],
            ai: &[Hint::DeferredIncome],
            triggers: &[
                on(Event::Installed, Effect::Load(1)),
                on(Event::RunStarted, Effect::Load(1)),
                on(
                    Event::RunStarted,
                    Effect::Runner(RunnerEffect::TakeAndTrashAt {
                        minimum: SIDE_HUSTLE_TARGET,
                        draw: 1,
                    }),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
];
