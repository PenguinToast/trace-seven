use crate::behavior::Damage;
use crate::ice::Subroutine::{EndRun, Resolve, RunnerGain};
use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_data_mine",
        &Definition {
            ice: Some(ice(&[Resolve(&[
                Effect::Damage(Damage::Net, 2),
                Effect::TrashSelf,
            ])])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_little_engine",
        &Definition {
            ice: Some(ice(&[EndRun, EndRun, RunnerGain(4)])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_snickerdoodle",
        &Definition {
            ice: Some(ice(&[
                Resolve(&[Effect::Gain(3), Effect::OptionalDraw(1)]),
                Resolve(&[Effect::Tag(1), Effect::TrashSelf]),
            ])),
            ..Definition::EMPTY
        },
    ),
];
