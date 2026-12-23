use crate::ice::{Hit, InstallFrom, Trash};
use crate::shared::prelude::*;

const fn trash_or_end(target: Trash) -> Subroutine {
    Subroutine::Trash(Trash {
        alternative: crate::ice::TrashChoice::WithTargets {
            otherwise: crate::ice::OnDecline::EndRun,
            as_cost: false,
            allow_empty: true,
            prompt: crate::ice::TrashPrompt::NameTarget,
        },
        ..target
    })
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "mycoweb",
        &Definition {
            ice: Some(ice(&[
                Subroutine::Install(InstallFrom::FreeIceFromArchives),
                Subroutine::Resolve(&[order(Orders::DiscountIceRez(2))]),
                Subroutine::Copy(crate::ice::CopyScope::Class {
                    class: Class::Sentry,
                    other: false,
                }),
                Subroutine::Copy(crate::ice::CopyScope::Class {
                    class: Class::CodeGate,
                    other: true,
                }),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "lamplighter",
        &Definition {
            triggers: &[
                on(Event::ScoredFromServer, Effect::TrashSelf),
                on(Event::StolenFromServer, Effect::TrashSelf),
            ],
            ice: Some(ice(&[
                Subroutine::PayOr {
                    credits: 3,
                    penalty: crate::ice::Penalty::Tag,
                },
                Subroutine::end_if(|stats| stats.tagged),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "biawak",
        &Definition {
            rez_cost: Some(crate::rez::Cost::Forfeit {
                discount: Some(crate::rez::Discount::Reduce(10)),
                prompt: "Forfeit an agenda to reduce the rez cost by 10",
                verb: true,
            }),
            ice: Some(ice(&[
                trash_or_end(Trash::PROGRAM),
                trash_or_end(Trash::RESOURCE),
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "empiricist",
        &Definition {
            ice: Some(ice(&[
                Subroutine::Resolve(&[
                    Effect::Draw(1),
                    Effect::IcePick(crate::ice::Pick::ReturnToDeck),
                ]),
                Subroutine::Resolve(&[
                    Effect::Damage(crate::behavior::Damage::Net, 1),
                    Effect::Tag(1),
                ]),
                Subroutine::Damage(Hit::net(2)),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "bumi_1_0",
        &Definition {
            triggers: &[on(
                Event::RezzedAgainstThisServer,
                Effect::Corp(CorpEffect::OptionalTrashTrojan),
            )],
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[
                    Subroutine::Trash(Trash::PROGRAM),
                    Subroutine::Damage(Hit::core(1)),
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "doomscroll",
        &Definition {
            ice: Some(ice(&[
                Subroutine::Tag(1),
                Subroutine::Damage(Hit::net(1)),
                Subroutine::Damage(Hit {
                    requires: Some(crate::ice::TagRequirement::AtLeast(2)),
                    ..Hit::net(2)
                }),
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
                Subroutine::end_if(|g| g.threat >= 2),
                Subroutine::end_if(|g| g.threat >= 4),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "scatter_field",
        &Definition {
            strength: Some(|p| if p.only_ice() { 4 } else { 0 }),
            ice: Some(Ice {
                server_label: Some(|amount| {
                    if amount == 0 {
                        "Other ice on {0}"
                    } else {
                        "Only ice on {0}"
                    }
                }),
                ..ice(&[Subroutine::Install(InstallFrom::Hq), Subroutine::EndRun])
            }),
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
                Subroutine::Resolve(&[Effect::Corp(CorpEffect::OptionalAdvance { minimum: 0 })]),
                Subroutine::LoseCredits(2),
                Subroutine::Damage(Hit::net(1)),
            ])),
            ..Definition::EMPTY
        },
    ),
];
