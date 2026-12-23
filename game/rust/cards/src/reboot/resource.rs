use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_tallie_perrault",
        &crate::historical::resource::report::<2>(),
    ),
    (
        "reboot_armitage_codebusting",
        &Definition {
            ai: &[Hint::collect(2)],
            triggers: &[
                on(Event::Installed, Effect::Load(16)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<2>()],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_borrowed_satellite",
        &Definition {
            modifiers: &[Modifier::Link(1), Modifier::MaxHand(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_synthetic_blood",
        &Definition {
            triggers: &[on(Event::GeneticsDamage, Effect::Draw(2))],
            ..Definition::EMPTY
        },
    ),
];
