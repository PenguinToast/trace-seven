use crate::behavior::{Branch, Choice, Decision, Label as Answer, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "amanuensis",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ai: &[Hint::ExtraDraw],
            reactions: &[
                Reaction::fixed(Event::DiscardEnded).only_if(|g| g.tagged()),
                Reaction::new(Event::RunnerRemovedTag, |_| Some(OrderHint::CHOICE))
                    .only_if(|g| g.power() > 0),
            ],
            triggers: &[
                on(Event::DiscardEnded, Effect::Runner(RunnerEffect::Power(1))),
                when(Event::RunnerRemovedTag, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(crate::ability::Text::Numbers(
                            "Remove {0} power counter to draw {1}?",
                            1,
                            2,
                        )),
                        yes: Branch::new(Answer::Answer, |g| {
                            g.queue(&[Effect::Runner(RunnerEffect::Power(-1)), Effect::Draw(2)])
                        }),
                        no: Branch::new(Answer::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "lilypad",
        &Definition {
            ai: &[Hint::ExtraDraw],
            turn_limits: &[TurnLimit::new(
                "Draw on program install",
                Usage::ProgramInstall,
            )],
            modifiers: &[Modifier::Memory(2)],
            reactions: &[Reaction::new(Event::FirstProgramInstalled, |_| {
                Some(OrderHint::CHOICE)
            })],
            triggers: &[on(Event::FirstProgramInstalled, Effect::OptionalDraw(1))],
            ..Definition::EMPTY
        },
    ),
];
