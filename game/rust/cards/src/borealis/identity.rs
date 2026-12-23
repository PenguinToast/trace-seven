use crate::behavior::{Branch, Choice, Context, Damage, Decision, Label, Price, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "ob_superheavy_logistics_extract_export_excel",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                filter: crate::orders::Filter::NonAgenda,
                price: crate::orders::InstallPrice::Free,
                after: Some(|_| Some(crate::orders::Benefit::WaiveRezCredits)),
                ..crate::orders::Install::DEFAULT
            })),
            turn_limits: &[TurnLimit::new("Install and rez", Usage::Source)],
            triggers: &[crate::on_print(Event::TrashedOwnRezzed, |print| {
                Some(Effect::Corp(CorpEffect::Build(
                    crate::orders::Build::OfferSearch(print.card().cost.unwrap_or(0) - 1),
                )))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "issuaq_adaptics_sustaining_diversity",
        &Definition {
            modifiers: &[Modifier::GoalPerPower(-1)],
            triggers: &[on(
                Event::ScoredWithoutInstallOrAdvance,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "nyusha_sable_sintashta_symphonic_prodigy",
        &Definition {
            turn_limits: &[TurnLimit::new("Extra click on mark", Usage::SuccessfulMark)],
            reactions: &[
                Reaction::identify_mark(),
                Reaction::fixed(Event::FirstMarkSuccess),
            ],
            triggers: &[
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::IdentifyMark),
                ),
                on(Event::FirstMarkSuccess, Effect::GainClicks(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "pravdivost_consulting_political_solutions",
        &Definition {
            turn_limits: &[TurnLimit::new("Free advancement", Usage::SuccessfulRun)],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Place 1 advancement?",
                detail: None,
                purpose: "advance",
                focus: true,
                owner: Some(Side::Corp),
                optional: true,
                remote_root: false,
                runner_first: false,
                eligible: |c| c.advanceable,
                destination: crate::selection::Destination::Advance(|_| 1),
            })),
            triggers: &[on(
                Event::FirstSuccessfulRun,
                selection(Selection::Installed { margin: 0 }),
            )],
            ..Definition::EMPTY
        },
    ),
    // Singleton restrictions are enforced at registration.
    ("ampere_cybernetics_for_anyone", &Definition::EMPTY),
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
        yes: Branch::new(Label::Answer, |_| Ok(()))
            .paying(Price {
                clicks: 1,
                credits: 2,
            })
            .avoiding_damage(Damage::Core, 1),
        no: Branch::new(Label::Answer, |game| game.damage(1, Damage::Core)),
    })
}
