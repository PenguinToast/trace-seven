use crate::behavior::{Branch, Choice, Context, Damage, Decision, Label, Price, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    // Singleton restrictions are enforced at registration.
    ("nova_initiumia_catalyst_impetus", &Definition::EMPTY),
    (
        "captain_padma_isbister_intrepid_explorer",
        &Definition {
            reactions: &[Reaction::optional(Event::FirstRdRun, |g| g.can_charge())],
            turn_limits: &[TurnLimit::new("Charge", Usage::Run("rd"))],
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
            turn_limits: &[TurnLimit::new("Draw and sabotage", Usage::CoreDamage)],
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
        prompt: Prompt::Message(Key("Spend 1 click and 2 credits to avoid 1 core damage?")),
        yes: Branch::new(Label::Answer, |_| Ok(())).paying(Price {
            clicks: 1,
            credits: 2,
        }),
        no: Branch::new(Label::Answer, |game| game.damage(1, Damage::Core)),
    })
}
