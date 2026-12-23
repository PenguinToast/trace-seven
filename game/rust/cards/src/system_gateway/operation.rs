use crate::behavior::Damage;
use crate::combat::{Amount, Facts, Hit, Instruction};
use crate::shared::prelude::*;

const NEUROSPIKE: Hit = Hit(Damage::Net, Amount::ScoredPoints);

pub(crate) const CARDS: crate::Definitions = &[
    (
        "government_subsidy",
        &Definition {
            ai: &[Hint::Refill],
            play: &[Effect::Gain(15)],
            ..Definition::EMPTY
        },
    ),
    (
        "hansei_review",
        &Definition {
            play: &[Effect::Gain(10), Effect::Corp(CorpEffect::TrashFromHand)],
            ..Definition::EMPTY
        },
    ),
    (
        "hedge_fund",
        &Definition {
            ai: &[Hint::Refill],
            play: &[Effect::Gain(9)],
            ..Definition::EMPTY
        },
    ),
    (
        "neurospike",
        &Definition {
            timing: crate::eligibility::Timing {
                damage_threat: Some(|p| {
                    p.can_draw
                        && p.grip
                            < NEUROSPIKE.amount(Facts {
                                scored: p.scored,
                                ..Default::default()
                            })
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            warning: Some(Warning::NoScoredPoints),
            triggers: &[Instruction::Deal(NEUROSPIKE).on(Event::Played)],
            ..Definition::EMPTY
        },
    ),
    (
        "predictive_planogram",
        &Definition {
            ai: &[Hint::FlexibleIncome],
            play: &[Effect::GainOrDraw {
                chooser: Side::Corp,
                credits: 3,
                cards: 3,
                both_if_tagged: true,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "public_trail",
        &Definition {
            requires: &[Condition::SuccessfulLastTurn],
            triggers: &[Instruction::TagUnlessPaid(crate::combat::TagOffer {
                credits: 8,
                tags: 1,
            })
            .on(Event::Played)],
            ..Definition::EMPTY
        },
    ),
    (
        "retribution",
        &Definition {
            requires: &[Condition::RunnerTagged],
            warning: Some(Warning::NoProgramOrHardware),
            play: &[Effect::TrashProgramOrHardware],
            ..Definition::EMPTY
        },
    ),
    (
        "seamless_launch",
        &Definition {
            warning: Some(Warning::NoPreviousInstall),
            play: &[Effect::AdvancePrevious(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "sprint",
        &Definition {
            play: &[
                Effect::Draw(3),
                Effect::Corp(CorpEffect::ShuffleFromHand(2)),
            ],
            ..Definition::EMPTY
        },
    ),
];
