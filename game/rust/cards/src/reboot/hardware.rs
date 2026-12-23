use crate::behavior::Damage;
use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_muresh_bodysuit",
        &crate::historical::hardware::first_meat_prevention::<2>(),
    ),
    (
        "reboot_brain_cage",
        &Definition {
            modifiers: &[Modifier::MaxHand(4)],
            triggers: &[on(Event::Installed, Effect::Damage(Damage::Core, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_desperado",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
];
