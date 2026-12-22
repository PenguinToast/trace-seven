use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "afterimage",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 2, 0, 0)),
            modifiers: &[Modifier::StealthPump(2), Modifier::OptionalBypassSentry(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "gauss",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 2)),
            modifiers: &[Modifier::StrengthOnInstall(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "mantle",
        &Definition {
            modifiers: &[Modifier::AbilityCredits(1)],
            triggers: &[
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::RefreshCredits(1)),
                ),
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::RefreshCredits(1)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "self_modifying_code",
        &Definition {
            paid: Some(|_, g| g.has_stack()),
            abilities: &[action(
                Cost::TrashAndPay(2),
                &[Effect::Runner(RunnerEffect::SearchProgram)],
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "stargate",
        &Definition {
            abilities: &[click(&[Effect::StartRun(Run {
                target: Target::Rd,
                ..Run::ANY
            })])
            .once()],
            modifiers: &[Modifier::ReplaceRevealTrash(3)],
            ..Definition::EMPTY
        },
    ),
];
