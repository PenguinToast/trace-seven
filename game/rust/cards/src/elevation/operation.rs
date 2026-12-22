use crate::behavior::{Branch, Choice, Damage, Decision, Label, Price, Prompt, when};
use crate::orders::{Benefit, Rule};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "bigger_picture",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[order(Orders::ChooseTagOrTake(5))],
            ..Definition::EMPTY
        },
    ),
    (
        "ip_enforcement",
        &Definition {
            order_rule: Some(&Rule::Install {
                prompt: "Install a stolen agenda",
                free: false,
                after: Some(|state| (state.tags > 0).then_some(Benefit::Advance(1))),
            }),
            play: &[order(Orders::PayForRecovery)],
            ..Definition::EMPTY
        },
    ),
    (
        "measured_response",
        &Definition {
            requires: &[Condition::Threat(4), Condition::SuccessfulLastTurn],
            triggers: &[when(Event::Played, |ctx| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Number(
                        "Prevent 4 meat damage? You have {0} in grip.",
                        ctx.stats.grip as i64,
                    ),
                    yes: Branch::new(Label::Prevent(Damage::Meat, 4), |_| Ok(()))
                        .paying(Price::credits(8)),
                    no: Branch::new(Label::Prevent(Damage::Meat, 4), |game| {
                        game.damage(4, Damage::Meat)
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "nanomanagement",
        &Definition {
            play: &[Effect::Corp(CorpEffect::GainClicks(2))],
            ..Definition::EMPTY
        },
    ),
];
