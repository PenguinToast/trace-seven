use crate::behavior::{Branch, Choice, Context, Damage, Decision, Label, Price, Prompt, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "captain_padma_isbister_intrepid_explorer",
        &Definition {
            triggers: &[on(
                Event::FirstRdRun,
                Effect::Runner(RunnerEffect::Charge { optional: true }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "esa_afontov_eco_insurrectionist",
        &Definition {
            triggers: &[on(
                Event::FirstCore,
                Effect::Runner(RunnerEffect::Response(Response::DrawSabotage {
                    draw: 1,
                    sabotage: 2,
                })),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "thule_subsea_safety_below",
        &Definition {
            triggers: &[when(Event::Stolen, thule)],
            ..Definition::EMPTY
        },
    ),
];

fn thule(_: &Context) -> Decision {
    Decision::Choose(Choice {
        side: Side::Runner,
        prompt: Prompt::Text("Spend 1 click and 2 credits to avoid 1 core damage?"),
        yes: Branch::new(Label::Answer, |_| Ok(())).paying(Price {
            clicks: 1,
            credits: 2,
        }),
        no: Branch::new(Label::Answer, |game| game.damage(1, Damage::Core)),
    })
}
