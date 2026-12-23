use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "sell_out",
        &Definition {
            requires: &[Condition::InstalledKind(trace7_catalog::Kind::Resource)],
            pay_extra: &[Effect::TrashAsCost(trace7_catalog::Kind::Resource)],
            play: &[Effect::Gain(4), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "tailgate",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                extra_access: AccessCount::Extra(2),
                ..Run::ANY
            })],
            modifiers: &[Modifier::HqIceDiscount(1)],
            ..Definition::EMPTY
        },
    ),
];
