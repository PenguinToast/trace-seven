use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "arruaceiras_crew",
        &Definition {
            abilities: &[
                action(Cost::TakeTags(1), &[Effect::WeakenIce(2)])
                    .once()
                    .mode("weaken", 0),
                action(
                    Cost::TrashAndPay(2),
                    &[Effect::Runner(RunnerEffect::TrashEncounteredIce {
                        maximum: 0,
                    })],
                )
                .mode("trash", 1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "friend_of_a_friend",
        &Definition {
            abilities: &[
                action(
                    Cost::ClickAndTrash(1),
                    &[
                        Effect::Gain(5),
                        Effect::Runner(RunnerEffect::Response(Response::RemoveTags(1))),
                    ],
                )
                .mode("remove-tag", 0),
                action(Cost::ClickAndTrash(1), &[Effect::Gain(9), Effect::Tag(1)])
                    .mode("take-tag", 1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "pretty_mary_da_silva",
        &Definition {
            triggers: &[on(
                Event::RdMultiAccess,
                Effect::Runner(RunnerEffect::ExtraMultiAccess),
            )],
            ..Definition::EMPTY
        },
    ),
];
