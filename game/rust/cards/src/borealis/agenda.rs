use crate::behavior::{Branch, Choice, Decision, Label, Prompt, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "midnight_3_arcology",
        &Definition {
            triggers: &[crate::behavior::when(Event::Scored, |_| {
                crate::behavior::Decision::Apply(|g| {
                    g.skip_discard_this_turn();
                    g.queue(&[Effect::Draw(3)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "blood_in_the_water",
        &Definition {
            requirement: Some(|stats| stats.grip as i16),
            ..Definition::EMPTY
        },
    ),
    (
        "post_truth_dividend",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Draw a card?")),
                    yes: Branch::new(Label::Purpose("draw"), |g| g.queue(&[Effect::Draw(1)])),
                    no: Branch::new(Label::Purpose("draw"), |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "regulatory_capture",
        &Definition {
            requirement: Some(|stats| -i16::from(stats.bad_pub.min(4))),
            ..Definition::EMPTY
        },
    ),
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
