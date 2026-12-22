use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "aurora",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "battering_ram",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 1, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "corroder",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "force_of_nature",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 2, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "garrote",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "gordian_blade",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "inti",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "leviathan",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 3, 3, 3, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "magnum_opus",
        &Definition {
            ai: &[Hint::EconomyAction {
                mode: None,
                payout: Payout::Fixed(2),
            }],
            abilities: &[click(&[Effect::Gain(2)], |_| Offer::gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "mimic",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "morning_star",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, u8::MAX, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "ninja",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "peacock",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "pipeline",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "torch",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "yog_0",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 0, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
];
