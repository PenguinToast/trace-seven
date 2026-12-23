use crate::shared::prelude::*;

use crate::selection::RunnerPile;
pub(crate) const CARDS: crate::Definitions = &[
    (
        "moshing",
        &Definition {
            requires: &[Condition::OtherCardsInGrip(
                3,
                "Requires 3 other cards in your grip.",
            )],
            pay_extra: &[Effect::RunnerPile(RunnerPile::TrashGrip(3))],
            play: &[Effect::Gain(3), Effect::Draw(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "blueberry_diesel",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::Look(2)), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "isolation",
        &Definition {
            requires: &[Condition::InstalledKind(trace7_catalog::Kind::Resource)],
            pay_extra: &[Effect::TrashAsCost(trace7_catalog::Kind::Resource)],
            play: &[Effect::Gain(7)],
            ..Definition::EMPTY
        },
    ),
    (
        "spec_work",
        &Definition {
            requires: &[Condition::InstalledKind(trace7_catalog::Kind::Program)],
            pay_extra: &[Effect::TrashAsCost(trace7_catalog::Kind::Program)],
            play: &[Effect::Gain(4), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "harmony_ar_therapy",
        &Definition {
            remove_after_play: true,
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
