use crate::ice::{AfterDamage, Hit, InstallFrom, Trash};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "ansel_1_0",
        &Definition {
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[
                    Subroutine::Trash(Trash::INSTALLED),
                    Subroutine::Install(InstallFrom::HqOrArchivesNamed),
                    Subroutine::Resolve(&[Effect::LockAccess]),
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "ballista",
        &Definition {
            ice: Some(ice(&[Subroutine::Trash(Trash {
                alternative: crate::ice::TrashChoice::Before {
                    other: crate::ice::Mode::EndRun,
                    trash_first: false,
                },
                ..Trash::PROGRAM
            })])),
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
            ice: Some(ice(&[Subroutine::Damage(Hit {
                after: AfterDamage::EndIf {
                    risk: "endOnOddCost",
                    test: |hit| {
                        hit.trashed
                            .first()
                            .and_then(|id| id.card().cost)
                            .is_some_and(|cost| cost % 2 != 0)
                    },
                },
                ..Hit::net(1)
            })])),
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
                Subroutine::Damage(Hit {
                    after: AfterDamage::OfferJackOut,
                    ..Hit::net(2)
                }),
                Subroutine::Damage(Hit::net(2)),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "palisade",
        &Definition {
            protection: Some(crate::ice::Protection::Remote(2)),
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "pharos",
        &Definition {
            advanceable: true,
            protection: Some(crate::ice::Protection::Advanced {
                threshold: 3,
                bonus: 5,
            }),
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
            ice: Some(ice(&[Subroutine::Damage(Hit::net(1)), Subroutine::Gain(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "whitespace",
        &Definition {
            triggers: &[on(
                Event::Subroutine,
                Effect::Corp(CorpEffect::LoseRunnerCredits(3)),
            )],
            ice: Some(ice(&[
                Subroutine::OnFire(crate::ice::Risk::Credits),
                Subroutine::EndIf(crate::ice::StopCondition::RunnerCreditsBelow(7)),
            ])),
            ..Definition::EMPTY
        },
    ),
];
