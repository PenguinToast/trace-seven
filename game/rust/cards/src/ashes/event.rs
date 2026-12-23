use crate::shared::prelude::*;

use crate::selection::RunnerPile;
pub(crate) const CARDS: crate::Definitions = &[
    (
        "blueberry_diesel",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::Look(2)), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "harmony_ar_therapy",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::RecycleDifferent(5))],
            ..Definition::EMPTY
        },
    ),
    (
        "bravado",
        &Definition {
            ai: &[Hint::RunIncome {
                after: 6,
                per_ice: 1,
            }],
            play: &[Effect::StartRun(Run {
                target: Target::Protected,
                gain_after: 6,
                gain_after_per_passed: 1,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "rejig",
        &Definition {
            requires: &[Condition::HardwareOrProgramInstalled],
            play: &[Effect::Runner(RunnerEffect::ReturnForDiscount)],
            ..Definition::EMPTY
        },
    ),
];
