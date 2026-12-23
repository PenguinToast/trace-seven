use crate::behavior::{Damage, Decision, when};
use crate::shared::prelude::*;

const AVOID_TAG: i16 = 8;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "government_subsidy",
        &Definition {
            ai: &[Hint::credits(15)],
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
            ai: &[Hint::credits(9)],
            play: &[Effect::Gain(9)],
            ..Definition::EMPTY
        },
    ),
    (
        "neurospike",
        &Definition {
            timing: crate::eligibility::Timing {
                damage_threat: Some(|p| p.can_draw && p.grip < p.scored.max(0) as usize),
                ..crate::eligibility::Timing::DEFAULT
            },
            ai: &[Hint::DamagePerPointScored],
            warning: Some(Warning::NoScoredPoints),
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|game| {
                    let points = game.context().stats.scored_this_turn.max(0);
                    game.damage(points as usize, Damage::Net)
                })
            })],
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
            ai: &[Hint::TagUnlessPay(AVOID_TAG)],
            requires: &[Condition::SuccessfulLastTurn],
            triggers: &[when(
                Event::Played,
                crate::shared::tag_unless_paid::<AVOID_TAG>,
            )],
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
