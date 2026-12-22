use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "abaasy",
        &Definition {
            turn_limits: &[TurnLimit::new("Grip exchange", Usage::Source)],
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 2)),
            triggers: &[on(
                Event::FirstFullBreak,
                Effect::Runner(RunnerEffect::Response(Response::Exchange)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "begemot",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, u8::MAX, 0, 0)),
            triggers: &[on(
                Event::Installed,
                Effect::Damage(crate::behavior::Damage::Core, 1),
            )],
            strength: Some(|p| p.core()),
            ..Definition::EMPTY
        },
    ),
    (
        "hyperbaric",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| w.name == "response" && w.active == Side::Runner),
                ..crate::eligibility::Timing::DEFAULT
            },
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            triggers: &[on(Event::Installed, Effect::Runner(RunnerEffect::Power(1)))],
            strength: Some(|p| p.power()),
            abilities: &[action(
                Cost::Pay(2),
                &[Effect::Runner(RunnerEffect::Power(1))],
                |_| Offer {
                    quick: Some(Quick::Pay),
                    badge: Badge::Verb(Number("+{0} power", 1)),
                    ..Offer::new(Number("Place {0} power counter", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "nga",
        &Definition {
            turn_limits: &[TurnLimit::new("Sabotage", Usage::SuccessfulRun)],
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(
                    Event::FirstSuccessfulRun,
                    Effect::Runner(RunnerEffect::Response(Response::PowerSabotage(1))),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "num",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
];
