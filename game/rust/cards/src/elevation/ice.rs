use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "bumi_1_0",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                Effect::Corp(CorpEffect::OptionalTrashTrojan),
            )],
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[Subroutine::TrashProgram, Subroutine::CoreDamage(1)])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "doomscroll",
        &Definition {
            ice: Some(ice(&[
                Subroutine::Tag(1),
                Subroutine::NetDamage(1),
                Subroutine::NetDamageIfTagged {
                    minimum: 2,
                    amount: 2,
                },
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "flyswatter",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                Effect::Corp(CorpEffect::Purge),
            )],
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "kessleroid",
        &Definition {
            modifiers: &[Modifier::CannotRunnerTrash],
            ice: Some(ice(&[Subroutine::EndRun, Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "n_pot",
        &Definition {
            modifiers: &[Modifier::BreakWithCredits(3)],
            ice: Some(ice(&[
                Subroutine::EndRun,
                Subroutine::EndAtThreat(2),
                Subroutine::EndAtThreat(4),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "scatter_field",
        &Definition {
            modifiers: &[Modifier::StrengthWhenAlone(4)],
            ice: Some(ice(&[
                Subroutine::OptionalInstallFromHq,
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "semak_samun",
        &Definition {
            modifiers: &[Modifier::OnlyFracter],
            ice: Some(ice(&[Subroutine::EndUnlessNetDamage(3)])),
            ..Definition::EMPTY
        },
    ),
    (
        "syailendra",
        &Definition {
            advanceable: true,
            triggers: &[on(
                Event::Encountered,
                Effect::Corp(CorpEffect::OptionalAdvance { minimum: 3 }),
            )],
            ice: Some(ice(&[
                Subroutine::OptionalAdvance,
                Subroutine::LoseCredits(2),
                Subroutine::NetDamage(1),
            ])),
            ..Definition::EMPTY
        },
    ),
];
