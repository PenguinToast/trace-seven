use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "chaos_theory_wunderkind",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "gabriel_santiago_consummate_professional",
        &Definition {
            reactions: &[Reaction::fixed(Event::FirstHqSuccess)],
            triggers: &[on(Event::FirstHqSuccess, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "kate_mac_mccaffrey_digital_tinker",
        &Definition {
            modifiers: &[Modifier::FirstHardwareOrProgramDiscount(1)],
            ..Definition::EMPTY
        },
    ),
];
