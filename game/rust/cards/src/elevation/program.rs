use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "hantu",
        &Definition {
            breaker: Some(breaker(Class::Sentry, 0, Pump::Virus(2))),
            reactions: &[Reaction::fixed(Event::Installed)],
            triggers: &[on(Event::Installed, Effect::AddVirus(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "azimat",
        &Definition {
            modifiers: &[Modifier::TrashCredits(2)],
            triggers: &[on(Event::Installed, Effect::Load(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "devadatta_drone",
        &Definition {
            reactions: &[Reaction::when(Event::RdBreach, |g| g.power() > 0)],
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(2))),
                on(
                    Event::RdBreach,
                    Effect::Runner(RunnerEffect::ExtraAccessForPower(1)),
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
            strength: Some(|p| p.heap_subtype("fracter")),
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
