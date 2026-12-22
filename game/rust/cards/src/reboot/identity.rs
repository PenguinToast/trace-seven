use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_chaos_theory_wunderkind",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_nbn_the_world_is_yours",
        &Definition {
            modifiers: &[Modifier::MaxHand(3)],
            ..Definition::EMPTY
        },
    ),
];
