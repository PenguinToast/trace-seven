use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "artificial_cryptocrash",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::LoseRunnerCredits(7)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "elivagar_bifurcation",
        &Definition {
            triggers: &[on(Event::Scored, Effect::Corp(CorpEffect::OptionalDerez))],
            ..Definition::EMPTY
        },
    ),
    (
        "freedom_of_information",
        &Definition {
            requirement: Some(|stats| -i16::from(stats.tags)),
            ..Definition::EMPTY
        },
    ),
    (
        "ontological_dependence",
        &Definition {
            requirement: Some(|stats| -i16::from(stats.core)),
            ..Definition::EMPTY
        },
    ),
];
