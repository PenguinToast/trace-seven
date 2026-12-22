use crate::behavior::{Branch, Choice, Decision, Label, Prompt, when};
use crate::eligibility::Timing;
use crate::orders::Rule;
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "mitra_aman",
    &Definition {
        timing: Timing {
            before_approach: true,
            smart_rez: Some(|w| {
                matches!(w.name, "initiation" | "inward") && w.at_server && w.has_ice_ahead
            }),
            ..Timing::DEFAULT
        },
        triggers: &[when(Event::ApproachIce, |_| {
            Decision::Choose(Choice {
                side: Side::Corp,
                prompt: Prompt::Message(Source("Trash {0} for 3 credits and a possible swap?")),
                yes: Branch::new(Label::Preview("Trash"), |g| {
                    g.queue(&[
                        Effect::TrashSelf,
                        Effect::Gain(3),
                        selection(Selection::SwapApproached),
                    ])
                }),
                no: Branch::new(Label::Preview("Keep upgrade"), |_| Ok(())),
            })
        })],
        order_rule: Some(&Rule::ReplaceIce {
            archives: true,
            prompt: "Replace {0}?",
            hint: "The old ice goes to HQ or Archives, wherever the new ice came from. You keep the 3 credits either way.",
            verb: "Swap in",
            decline: "Keep current ice",
        }),
        ..Definition::EMPTY
    },
)];
