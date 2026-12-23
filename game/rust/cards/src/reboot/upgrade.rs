use crate::historical::upgrade::{EXPERIENTIAL_DATA, RUTHERFORD_GRID};
use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_phlegethon",
        &Definition {
            triggers: &[on(
                Event::RunStarted,
                Effect::Damage(crate::behavior::Damage::Net, 2),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_oaktown_grid",
        &Definition {
            timing: crate::historical::upgrade::THREATENED,
            modifiers: &[Modifier::RootTrashCostHere(4)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_experiential_data",
        &Definition {
            modifiers: &[Modifier::IceStrengthHere(2)],
            ..EXPERIENTIAL_DATA
        },
    ),
    (
        "reboot_rutherford_grid",
        &Definition {
            modifiers: &[Modifier::TraceStrengthHere(3)],
            ..RUTHERFORD_GRID
        },
    ),
];
