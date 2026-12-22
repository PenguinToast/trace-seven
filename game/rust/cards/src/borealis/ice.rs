use crate::behavior::{Branch, Choice, Decision, Label, Prompt, when};
use crate::ice::Hit;
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "anemone",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                selection(Selection::TrashForNet(2)),
            )],
            ice: Some(ice(&[Subroutine::Damage(Hit::net(1))])),
            ..Definition::EMPTY
        },
    ),
    (
        "envelopment",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::ChangePower(4))),
                on(
                    Event::TurnStarted,
                    Effect::Corp(CorpEffect::ChangePower(-1)),
                ),
            ],
            ice: Some(Ice {
                extra: Some(crate::ice::ExtraRows {
                    label: "End the run.",
                    instruction: Subroutine::EndRun,
                    count: crate::ice::RowCount::Before(|power| power.max(0) as usize),
                }),
                ..ice(&[Subroutine::TrashThisIce])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "hakarl_1_0",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                Effect::Corp(CorpEffect::DerezToLockBioroids),
            )],
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[Subroutine::Damage(Hit::core(1)), Subroutine::EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "mestnichestvo",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::Encountered, |ice| {
                if ice.advancement == 0 {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Remove 1 advancement to drain 3 credits?")),
                    yes: Branch::new(Label::Optional, |game| {
                        game.spend_advancement(1)?;
                        game.queue(&[Effect::Corp(CorpEffect::LoseRunnerCredits(3))])
                    }),
                    no: Branch::new(Label::Optional, |_| Ok(())),
                })
            })],
            ice: Some(ice(&[Subroutine::LoseCredits(3), Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
];
