use crate::behavior::{Decision, when};
use crate::shared::prelude::*;
pub(crate) const CARDS: crate::Definitions = &[
    (
        "gamedragon_pro",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Runner,
                after_hq: false,
                filter: |p| {
                    p.faceup
                        && p.print
                            .is_some_and(|id| id.card().has_subtype("icebreaker"))
                },
                action: crate::selection::BoardAction::RehostNonAi { optional: true },
                prompt: "Give a non-AI icebreaker +1 strength and keep its boosts for the run?",
                unavailable: "No eligible card",
            }),
            modifiers: &[Modifier::HostRetainsBoost],
            modify_strength: Some(|p| i16::from(p.host)),
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::BoardTarget)),
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::BoardTarget),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "maglectric_rapid_748_mod",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Corp,
                filter: |p| p.rezzed,
                action: crate::selection::BoardAction::Derez,
                after_hq: false,
                prompt: "Derez a Corp card",
                unavailable: "No rezzed cards.",
            }),
            triggers: &[when(Event::SuccessfulHq, |_| {
                Decision::runner_confirm(Key("Trash this hardware to derez a Corp card?"), |g| {
                    g.queue(&[
                        Effect::TrashSourceAsCost,
                        Effect::Runner(RunnerEffect::BoardTarget),
                    ])
                })
            })],
            ..Definition::EMPTY
        },
    ),
];
