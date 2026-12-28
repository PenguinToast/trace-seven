use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "haas_bioroid_precision_design",
        &Definition {
            modifiers: &[Modifier::MaxHand(1)],
            triggers: &[on(Event::Scored, Effect::Corp(CorpEffect::OptionalRecover))],
            reactions: &[Reaction::new(Event::Scored, |_| Some(OrderHint::CHOICE))
                .available_if(|g| !g.archives_empty())
                .quoted(|_| {
                    crate::reactions::Quote::text("May return 1 card from Archives to HQ.")
                })],
            ..Definition::EMPTY
        },
    ),
    (
        "jinteki_restoring_humanity",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnEnded).only_if(|g| g.facedown_archive())],
            triggers: &[on(Event::TurnEnded, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "nbn_reality_plus",
        &Definition {
            prompt_alias: Some("Reality Plus"),
            turn_limits: &[TurnLimit::new("Tag bonus", Usage::Tag)],
            reactions: &[Reaction::new(Event::FirstTag, |_| Some(OrderHint::CHOICE))],
            triggers: &[on(
                Event::FirstTag,
                Effect::GainOrDraw {
                    chooser: Side::Corp,
                    credits: 2,
                    cards: 2,
                    both_if_tagged: false,
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "rene_loup_arcemont_party_animal",
        &Definition {
            turn_limits: &[TurnLimit::new("Access trash bonus", Usage::AccessTrash)],
            reactions: &[Reaction::new(Event::FirstAccessTrash, |g| {
                OrderHint::draw(g, Side::Runner, 1)
            })],
            triggers: &[
                on(Event::FirstAccessTrash, Effect::Gain(1)),
                on(Event::FirstAccessTrash, Effect::Draw(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "tao_salonga_telepresence_magician",
        &Definition {
            ice_exchange: Some(&crate::selection::IceExchange {
                terms: crate::selection::ExchangeTerms {
                    first: crate::selection::IceScope::Installed,
                    viruses: 0,
                    once_per_turn: false,
                },
                prompt: "Swap two pieces of ice?",
                partner: crate::selection::PartnerPrompt::Simple("Choose another piece of ice"),
                hint: None,
                verb: None,
                decline: None,
            }),
            triggers: &[
                on(Event::Scored, Effect::Runner(RunnerEffect::SwapIce)),
                on(Event::Stolen, Effect::Runner(RunnerEffect::SwapIce)),
            ],
            ..Definition::EMPTY
        },
    ),
    ("the_catalyst_convention_breaker", &Definition::EMPTY),
    ("the_syndicate_profit_over_principle", &Definition::EMPTY),
    (
        "weyland_consortium_built_to_last",
        &Definition {
            triggers: &[crate::Trigger::ordered(
                &Reaction::fixed(Event::AdvancedFromZero),
                Effect::Gain(2),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "zahya_sadeghi_versatile_smuggler",
        &Definition {
            turn_limits: &[TurnLimit::new("Access credits", Usage::Source)],
            prompt_alias: Some("Zahya"),
            triggers: &[on(
                Event::CentralAccessEnded,
                Effect::Runner(RunnerEffect::OptionalAccessCredits),
            )],
            ..Definition::EMPTY
        },
    ),
];
