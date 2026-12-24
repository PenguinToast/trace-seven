use crate::bonuses::{Bonuses, Spend};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "chromatophores",
        &Definition {
            timing: crate::eligibility::Timing {
                before_encounter: true,
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[
                Modifier::HostIce,
                Modifier::HostGrantsSubtype(Class::Barrier),
                Modifier::HostGrantsSubtype(Class::CodeGate),
                Modifier::HostGrantsSubtype(Class::Sentry),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "hantu",
        &Definition {
            breaker: Some(breaker(Class::Sentry, 0, Pump::Virus(2))),
            triggers: &[crate::shared::fixed_install(Effect::AddVirus(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "azimat",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Trash,
            bonuses: Bonuses::recurring(2, |spend| matches!(spend, Spend::Trash { .. })),
            ..Definition::EMPTY
        },
    ),
    (
        "devadatta_drone",
        &Definition {
            timing: crate::eligibility::Timing {
                access_for_power: Some((crate::Central::Rd, 1)),
                ..crate::eligibility::Timing::DEFAULT
            },
            reactions: &[Reaction::when(Event::RdBreach, |g| g.power() > 0)],
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(2))),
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
            ai: &[crate::ai::Hint::TrashPayoff],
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
