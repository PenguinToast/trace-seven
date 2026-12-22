use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "mindscaping",
        &Definition {
            play: &[rule(CampaignEffect::ChooseIncomeOrDamage {
                gain: 4,
                draw: 2,
                cap: 3,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "oppo_research",
        &Definition {
            requires: &[Condition::InterferenceLastTurn],
            play: &[
                Effect::Tag(2),
                Effect::Corp(CorpEffect::OptionalTagForCredits {
                    minimum: 3,
                    credits: 5,
                    tags: 2,
                }),
                Effect::EndActionPhase,
            ],
            ..Definition::EMPTY
        },
    ),
];
