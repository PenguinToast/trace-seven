use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "amaze_amusements",
        &Definition {
            persistent_events: &[Event::RunEndedWithSteal],
            triggers: &[on(Event::RunEndedWithSteal, Effect::Tag(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "anoetic_void",
        &Definition {
            ai: &[Hint::TrashPriority],
            triggers: &[on(
                Event::ApproachServer,
                Effect::EndForCreditsAndTrash {
                    credits: 2,
                    cards: 2,
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "malapert_data_vault",
        &Definition {
            reactions: &[Reaction::new(Event::ScoredFromServer, |_| {
                Some(OrderHint::CHOICE)
            })],
            triggers: &[on(
                Event::ScoredFromServer,
                Effect::Corp(CorpEffect::OptionalSearchNonAgenda),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "manegarm_skunkworks",
        &Definition {
            ai: &[Hint::TrashPriority],
            timing: crate::eligibility::Timing {
                click_threat: Some(0),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[on(
                Event::ApproachServer,
                Effect::EndUnlessPay {
                    credits: 5,
                    clicks: 2,
                },
            )],
            ..Definition::EMPTY
        },
    ),
];
