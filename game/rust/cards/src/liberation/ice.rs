use crate::ice::{Trash, TrashTarget};
use crate::shared::prelude::*;

const fn trash_once(target: Trash) -> Subroutine {
    Subroutine::Trash(Trash {
        once: true,
        ..target
    })
}

const HQ_TRASH: Subroutine = Subroutine::Resolve(&[selection(Selection::TrashFromHq)]);

pub(crate) const CARDS: crate::Definitions = &[
    (
        "boto",
        &Definition {
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                optional: true,
                prompt: "Trash a card from HQ to end the run",
                effects: &[Effect::Corp(CorpEffect::EndRun)],
            }),
            strength: Some(|p| if p.threat() >= 4 { 2 } else { 0 }),
            ice: Some(ice(&[
                Subroutine::Damage(crate::ice::Hit::net(2)),
                HQ_TRASH,
                HQ_TRASH,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "piranhas",
        &Definition {
            rez_cost: Some(crate::rez::Cost::BadPublicityOrTag),
            ice: Some(ice(&[
                Subroutine::Resolve(&[Effect::OptionalDraw(1)]),
                Subroutine::Damage(crate::ice::Hit::net(1)),
                Subroutine::EndIf(|s| s.hq > s.grip),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "valentao",
        &Definition {
            rez_cost: Some(crate::rez::Cost::BadPublicityOrTag),
            ice: Some(ice(&[
                Subroutine::Gain(2),
                Subroutine::LoseCredits(2),
                Subroutine::EndIf(|s| s.corp_credits > s.runner_credits),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "attini",
        &Definition {
            modifiers: &[Modifier::BlocksSubSpending { threat: 3 }],
            ice: Some(ice(&[Subroutine::PayOr {
                credits: 2,
                penalty: crate::ice::Penalty::NetDamage(1),
            }; 3])),
            ..Definition::EMPTY
        },
    ),
    (
        "jaguarundi",
        &Definition {
            timing: crate::eligibility::Timing {
                click_threat: Some(4),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[crate::behavior::when(Event::Encountered, |ctx| {
                use crate::behavior::Decision;
                if ctx.stats.threat < 4 {
                    return Decision::Done;
                }
                Decision::Apply(|g| {
                    g.queue(&[Effect::SpendOr {
                        clicks: 1,
                        penalty: crate::ice::Penalty::Tag,
                    }])
                })
            })],
            ice: Some(ice(&[
                Subroutine::Tag(1),
                Subroutine::Damage(crate::ice::Hit {
                    minimum_tags: 1,
                    ..crate::ice::Hit::core(1)
                }),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "hammer",
        &Definition {
            modifiers: &[Modifier::LimitExceptSubtype {
                limit: 1,
                subtype: "killer",
            }],
            ice: Some(ice(&[
                Subroutine::Tag(1),
                Subroutine::Trash(Trash {
                    target: TrashTarget::ResourceOrHardware,
                    ..Trash::INSTALLED
                }),
                Subroutine::Trash(Trash {
                    target: TrashTarget::NonSpecialistProgram,
                    ..Trash::INSTALLED
                }),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "sorocaban_blade",
        &Definition {
            ice: Some(ice(&[
                trash_once(Trash::RESOURCE),
                trash_once(Trash::HARDWARE),
                trash_once(Trash::PROGRAM),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "logjam",
        &Definition {
            advanceable: true,
            strength: Some(|p| p.advancement()),
            triggers: &[crate::behavior::when(Event::Rezzed, |_| {
                crate::behavior::Decision::Apply(|g| {
                    let count = g.count(crate::behavior::Count::FaceupArchiveTypes) as u8;
                    g.queue(&[Effect::AddAdvancement(1 + count)])
                })
            })],
            ice: Some(ice(&[
                Subroutine::Resolve(&[Effect::Gain(2), Effect::Corp(CorpEffect::EndRun)]),
                Subroutine::EndRun,
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "phoneutria",
        &Definition {
            triggers: &[crate::behavior::when(Event::PassedIce, |ctx| {
                use crate::behavior::Decision;
                if ctx.stats.grip >= 4 {
                    Decision::Apply(|game| game.tag(1))
                } else {
                    Decision::Done
                }
            })],
            ice: Some(ice(&[Subroutine::Damage(crate::ice::Hit::net(1)); 2])),
            ..Definition::EMPTY
        },
    ),
    (
        "capacitor",
        &Definition {
            strength: Some(|p| if p.tagged() { 2 } else { 0 }),
            triggers: &[crate::behavior::when(Event::Subroutine, |_| {
                crate::behavior::Decision::Apply(|g| {
                    g.gain(Side::Corp, i16::from(g.context().stats.tags))
                })
            })],
            ice: Some(ice(&[
                Subroutine::OnFire(crate::ice::Risk::Credits),
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "starlit_knight",
        &Definition {
            ice: Some(Ice {
                extra: Some(crate::ice::ExtraRows {
                    label: Key("End the run."),
                    instruction: Subroutine::EndRun,
                    count: crate::ice::RowCount::OnEncounter(|g| {
                        if g.threat >= 4 {
                            usize::from(g.tags)
                        } else {
                            0
                        }
                    }),
                }),
                ..ice(&[Subroutine::Tag(1), Subroutine::Tag(1)])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "tree_line",
        &Definition {
            advanceable: true,
            strength: Some(|p| p.advancement()),
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[Effect::Corp(CorpEffect::AdvanceIce(3))],
                |_| Offer {
                    label: Label::Custom(Source("Expend {0} for 1 credit")),
                    badge: Badge::Hidden,
                    ..Offer::new(Key(
                        "Place 3 advancement counters on 1 installed piece of ice",
                    ))
                },
            )],
            ice: Some(ice(&[Subroutine::Resolve(&[
                Effect::Gain(1),
                Effect::Corp(CorpEffect::EndRun),
            ])])),
            ..Definition::EMPTY
        },
    ),
    (
        "virtual_service_agent",
        &Definition {
            triggers: &[on(Event::PassedWithoutDecoder, Effect::Tag(1))],
            ice: Some(ice(&[Subroutine::LoseCredits(1)])),
            ..Definition::EMPTY
        },
    ),
];
