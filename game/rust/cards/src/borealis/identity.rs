use crate::behavior::{Branch, Choice, Damage, Label, Price, Prompt};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const THULE_PRICE: Price = Price {
    credits: 2,
    clicks: 1,
    power: 0,
};
const THULE_CORE: u8 = 1;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "ob_superheavy_logistics_extract_export_excel",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                filter: crate::orders::Filter::NonAgenda,
                price: crate::orders::InstallPrice::Free,
                after: Some(|_| {
                    Some(crate::orders::Benefit::WaiveRezCredits {
                        waiver: crate::orders::RezWaiver::CreditCosts,
                        reveal_if_unrezzed: true,
                    })
                }),
                ..crate::orders::Install::DEFAULT
            })),
            turn_limits: &[TurnLimit::new("Install and rez", Usage::Source)],
            reactions: &[Reaction::when(Event::TrashedOwnRezzed, |g| !g.used())],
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
                purpose: crate::selection::PickPurpose::Advance,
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
            triggers: &[crate::Trigger::optional(Event::FirstCore, || {
                Choice::runner_steps(
                    Key("Draw 1 card and sabotage 2?"),
                    &[
                        Effect::Draw(1),
                        Effect::Runner(RunnerEffect::Response(Response::Sabotage(2))),
                    ],
                )
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "thule_subsea_safety_below",
        &Definition {
            triggers: &[crate::Trigger::optional(Event::Stolen, thule)],
            ..Definition::EMPTY
        },
    ),
];

fn thule() -> Choice {
    Choice {
        side: Side::Runner,
        prompt: Prompt::Message(Key("Spend 1 click and 2 credits to avoid 1 core damage?")),
        yes: Branch::new(Label::Answer, |_| Ok(()))
            .paying(THULE_PRICE)
            .avoiding_damage(Damage::Core, THULE_CORE),
        no: Branch::impact(
            Label::Answer,
            crate::combat::Impact::Damage(Damage::Core, usize::from(THULE_CORE)),
        ),
    }
}
