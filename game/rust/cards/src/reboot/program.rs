use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_aurora",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_collective_consciousness",
        &Definition {
            triggers: &[on(Event::IceRezzed, Effect::Draw(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_gingerbread",
        &Definition {
            breaker: Some(fixed(Class::Tracer, 1, 1, 1, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_leviathan",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 3, 3, 1, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_ninja",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_pipeline",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 2)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
];
