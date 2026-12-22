use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "haas_bioroid_precision_design",
        &Definition {
            modifiers: &[Modifier::MaxHand(1)],
            triggers: &[on(Event::Scored, Effect::Corp(CorpEffect::OptionalRecover))],
            ..Definition::EMPTY
        },
    ),
    (
        "jinteki_restoring_humanity",
        &Definition {
            triggers: &[on(Event::EndWithFacedownArchives, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "nbn_reality_plus",
        &Definition {
            turn_limits: &[TurnLimit::new("Tag bonus", Usage::Tag)],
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
            turn_limits: &[TurnLimit::new("Access trash bonus", Usage::Source)],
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
            triggers: &[on(Event::AdvancedFromZero, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "zahya_sadeghi_versatile_smuggler",
        &Definition {
            turn_limits: &[TurnLimit::new("Access credits", Usage::Source)],
            run_notes: crate::RunNotes {
                credit_alias: Some("Zahya"),
                ..crate::RunNotes::STANDARD
            },
            triggers: &[on(
                Event::CentralAccessEnded,
                Effect::Runner(RunnerEffect::OptionalAccessCredits),
            )],
            ..Definition::EMPTY
        },
    ),
];
