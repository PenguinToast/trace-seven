use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "botulus",
        &Definition {
            modifiers: &[Modifier::HostIce],
            triggers: &[
                on(Event::Installed, Effect::AddVirus(1)),
                on(Event::TurnStarted, Effect::AddVirus(1)),
            ],
            abilities: &[action(
                Cost::Virus(1),
                &[Effect::Runner(RunnerEffect::BreakHost(1))],
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "buzzsaw",
        &Definition {
            breaker: Some(Breaker {
                break_count: 2,
                ..breaker(Class::CodeGate, 3, Pump::Fixed(1))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "carmen",
        &Definition {
            breaker: Some(breaker(Class::Sentry, 2, Pump::Fixed(3))),
            modifiers: &[Modifier::SuccessfulRunDiscount(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "cleaver",
        &Definition {
            breaker: Some(Breaker {
                break_count: 2,
                ..breaker(Class::Barrier, 2, Pump::Fixed(1))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "conduit",
        &Definition {
            triggers: &[on(Event::SuccessfulRdEnded, Effect::OptionalVirus(1))],
            abilities: &[click(&[Effect::StartRun(Run {
                target: Target::Rd,
                extra_access: AccessCount::Virus,
                ..Run::ANY
            })])],
            ..Definition::EMPTY
        },
    ),
    (
        "echelon",
        &Definition {
            breaker: Some(breaker(Class::Sentry, 3, Pump::Fixed(2))),
            modifiers: &[Modifier::IcebreakerStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "fermenter",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::AddVirus(1)),
                on(Event::TurnStarted, Effect::AddVirus(1)),
            ],
            abilities: &[click(&[Effect::Runner(RunnerEffect::CashInVirus(2))])],
            ..Definition::EMPTY
        },
    ),
    (
        "leech",
        &Definition {
            triggers: &[on(Event::SuccessfulCentral, Effect::AddVirus(1))],
            abilities: &[action(Cost::Virus(1), &[Effect::WeakenIce(1)])],
            ..Definition::EMPTY
        },
    ),
    (
        "marjanah",
        &Definition {
            breaker: Some(Breaker {
                break_cost: 2,
                ..breaker(Class::Barrier, 1, Pump::Fixed(1))
            }),
            modifiers: &[Modifier::SuccessfulBreakDiscount(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "mayfly",
        &Definition {
            breaker: Some(Breaker {
                trash_after_run: true,
                ..breaker(Class::Any, 1, Pump::Fixed(1))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "tranquilizer",
        &Definition {
            modifiers: &[Modifier::HostIce],
            triggers: &[
                on(Event::Installed, Effect::AddVirus(1)),
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::DerezHostAt(3)),
                ),
                on(Event::TurnStarted, Effect::AddVirus(1)),
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::DerezHostAt(3)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "unity",
        &Definition {
            breaker: Some(breaker(Class::CodeGate, 1, Pump::Icebreakers)),
            ..Definition::EMPTY
        },
    ),
];
