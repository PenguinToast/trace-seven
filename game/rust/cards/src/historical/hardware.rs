use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "akamatsu_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "box_e",
        &Definition {
            modifiers: &[Modifier::Memory(2), Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "brain_chip",
        &Definition {
            modifiers: &[Modifier::MemoryPerPoint, Modifier::HandPerPoint],
            ..Definition::EMPTY
        },
    ),
    (
        "cybersolutions_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "desperado",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "dyson_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "hq_interface",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Hq, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "llds_memory_diamond",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1), Modifier::MaxHand(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "r_d_interface",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Rd, 1)],
            ..Definition::EMPTY
        },
    ),
];
