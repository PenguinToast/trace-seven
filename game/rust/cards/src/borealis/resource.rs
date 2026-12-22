use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "stoneship_chart_room",
    &Definition {
        paid: Some(|i, g| i == 0 || g.can_charge()),
        abilities: &[
            action(Cost::TrashAndPay(0), &[Effect::Draw(2)]).mode("draw", 0),
            action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::Charge { optional: false })],
            )
            .mode("charge", 1),
        ],
        ..Definition::EMPTY
    },
)];
