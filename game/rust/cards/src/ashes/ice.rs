use crate::ice::{Hit, Trash};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "akhet",
        &Definition {
            advanceable: true,
            strength: Some(|p| if p.advancement() >= 3 { 3 } else { 0 }),
            modifiers: &[Modifier::LimitPrintedBreaks {
                limit: 1,
                advancement: 3,
            }],
            ice: Some(ice(&[
                Subroutine::Resolve(&[Effect::Gain(1), Effect::IcePick(crate::ice::Pick::Advance)]),
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "gold_farmer",
        &Definition {
            triggers: &[on(
                Event::EachPrintedBreak,
                Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
            )],
            ice: Some(ice(&[crate::ice::pay_end(3), crate::ice::pay_end(3)])),
            ..Definition::EMPTY
        },
    ),
    (
        "drafter",
        &Definition {
            ice: Some(ice(&[
                Subroutine::Resolve(&[Effect::Corp(CorpEffect::ToHq(
                    crate::orders::Search::OptionalArchives,
                ))]),
                Subroutine::Install(crate::ice::InstallFrom::FreeFromHqOrArchives),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "hagen",
        &Definition {
            strength: Some(|p| -p.icebreakers()),
            ice: Some(ice(&[
                Subroutine::Trash(Trash {
                    target: crate::ice::TrashTarget::NonSpecialistProgram,
                    ..Trash::INSTALLED
                }),
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "congratulations",
        &Definition {
            triggers: &[
                on(Event::PassedIce, Effect::Gain(1)),
                crate::behavior::when(Event::Subroutine, |_| {
                    crate::behavior::Decision::Apply(|g| {
                        g.gain(Side::Corp, 2)?;
                        g.gain(Side::Runner, 1)
                    })
                }),
            ],
            ice: Some(ice(&[Subroutine::OnFire(crate::ice::Risk::Credits)])),
            ..Definition::EMPTY
        },
    ),
    (
        "afshar",
        &Definition {
            modifiers: &[Modifier::LimitHqBreaks(1)],
            ice: Some(ice(&[Subroutine::LoseCredits(2), Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "sandstone",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::AddVirus(1))],
            strength: Some(|p| -p.viruses()),
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "tyr",
        &Definition {
            modifiers: &[Modifier::NextClickOnClickBreak(1)],
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[
                    Subroutine::Damage(Hit::core(2)),
                    Subroutine::Trash(Trash {
                        gain: 3,
                        ..Trash::INSTALLED
                    }),
                    Subroutine::EndRun,
                ])
            }),
            ..Definition::EMPTY
        },
    ),
];
