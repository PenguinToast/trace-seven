use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "ansel_1_0",
        &Definition {
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[
                    Subroutine::TrashInstalledRunner,
                    Subroutine::OptionalInstallFromHqOrArchives,
                    Subroutine::PreventStealTrash,
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "ballista",
        &Definition {
            ice: Some(ice(&[Subroutine::TrashProgramOrEndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "bran_1_0",
        &Definition {
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[
                    Subroutine::InstallIceInward,
                    Subroutine::EndRun,
                    Subroutine::EndRun,
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "diviner",
        &Definition {
            ice: Some(ice(&[Subroutine::NetDamageEndIfOdd(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "funhouse",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::EndUnlessTagged(1))],
            ice: Some(ice(&[Subroutine::TagUnlessPay {
                credits: 4,
                tags: 1,
            }])),
            ..Definition::EMPTY
        },
    ),
    (
        "karuna",
        &Definition {
            ice: Some(ice(&[
                Subroutine::NetDamageThenJackOut(2),
                Subroutine::NetDamage(2),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "palisade",
        &Definition {
            ice: Some(Ice {
                remote_strength: 2,
                ..ice(&[Subroutine::EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "pharos",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::StrengthWhenAdvanced {
                minimum: 3,
                bonus: 5,
            }],
            ice: Some(ice(&[
                Subroutine::Tag(1),
                Subroutine::EndRun,
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "ping",
        &Definition {
            triggers: &[on(Event::RezzedAgainstThisServer, Effect::Tag(1))],
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "tithe",
        &Definition {
            ice: Some(ice(&[Subroutine::NetDamage(1), Subroutine::Gain(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "whitespace",
        &Definition {
            ice: Some(ice(&[
                Subroutine::LoseCredits(3),
                Subroutine::EndIfCreditsAtMost(6),
            ])),
            ..Definition::EMPTY
        },
    ),
];
