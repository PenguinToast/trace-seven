use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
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
