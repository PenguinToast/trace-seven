use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "azimat",
        &Definition {
            modifiers: &[Modifier::TrashCredits(2)],
            triggers: &[
                on(Event::Installed, Effect::Load(2)),
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::RefreshCredits(2)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "devadatta_drone",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(2))),
                on(
                    Event::RdBreach,
                    Effect::Runner(RunnerEffect::ExtraAccessForPower),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "gourmand",
        &Definition {
            modifiers: &[Modifier::TrashToAccessTrashDraw(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "principia",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 2)),
            modifiers: &[Modifier::IcebreakerDiscount(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "rising_tide",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            modifiers: &[Modifier::HeapFracterStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "sang_kancil",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 3, 2)),
            modifiers: &[Modifier::RunEventPumpDiscount(2)],
            ..Definition::EMPTY
        },
    ),
];
