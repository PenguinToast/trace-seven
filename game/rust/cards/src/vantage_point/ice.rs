use crate::behavior::{Count, Decision, when};
use crate::ice::{Hit, Penalty, Risk, Subroutine::*, pay_end};
use crate::shared::prelude::*;

const VERTIGO_ACCESS_CLICKS: i16 = 1;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "ezam",
        &Definition {
            abilities: &[click(&[order(Orders::SwapInstalled)], |_| Offer {
                badge: crate::ability::Badge::Verb(Key("Swap")),
                cue: Some("move"),
                ..Offer::new(Key("Swap with another piece of ice"))
            })
            .requires(Requirement::AnotherIce)],
            ice: Some(ice(&[
                Resolve(&[order(Orders::OfferBottom { inspect: true })]),
                Strengthen(1),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "lethe",
        &Definition {
            triggers: &[
                on(Event::IceBypassed, Effect::Tag(1)),
                on(Event::FullBreak, Effect::Tag(1)),
            ],
            order_rule: Some(&crate::orders::Rule::Target(
                crate::selection::Target::RETURN_TO_GRIP,
            )),
            ice: Some(ice(&[
                Resolve(&[order(Orders::RecycleToRd)]),
                Resolve(&[selection(Selection::Installed { margin: 0 })]),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "event_horizon",
        &Definition {
            timing: crate::eligibility::Timing::END_RUN,
            abilities: &[crate::ice::TRASH_TO_END_LOCAL_RUN],
            ice: Some(ice(&[
                PayOr {
                    credits: 3,
                    penalty: Penalty::TrashProgram,
                },
                pay_end(3),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "knowledge_seeker",
        &Definition {
            order_rule: Some(&crate::orders::Rule::DeferredOrder),
            triggers: &[when(Event::EncounterEnded, |state| {
                if state.viruses >= 3 {
                    Decision::Apply(|g| {
                        g.queue(&[Effect::Corp(CorpEffect::Purge), Effect::DerezSelf])
                    })
                } else {
                    Decision::Done
                }
            })],
            ice: Some(ice(&[
                Resolve(&[Effect::AddVirus(1)]),
                Resolve(&[Effect::OrderRd {
                    side: Side::Corp,
                    count: 4,
                }]),
                EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "tocsin",
        &Definition {
            order_rule: Some(&crate::orders::Rule::SearchSubtypes(&["barrier", "sentry"])),
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[selection(Selection::SearchSubtype(0))],
                |_| Offer {
                    label: Label::Custom(Source("Expend {0} for 1 credit")),
                    badge: Badge::Hidden,
                    detail: Some(Key("Add those cards to HQ")),
                    ..Offer::new(Key(
                        "Search R&D for up to 1 barrier and up to 1 sentry and reveal them",
                    ))
                },
            )],
            ice: Some(ice(&[LoseCredits(2), EndRun, EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "ansel_2_0",
        &Definition {
            ice: Some(Ice {
                break_clicks: 2,
                break_count: 2,
                ..ice(&[
                    Trash(crate::ice::Trash::INSTALLED),
                    Resolve(&[Effect::IcePick(crate::ice::Pick::RemoveHeap {
                        announce: true,
                    })]),
                    Install(crate::ice::InstallFrom::HqOrArchives),
                    EndRun,
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "sleipnir",
        &Definition {
            ice: Some(ice(&[
                Resolve(&[Effect::OptionalDraw(1)]),
                Resolve(&[Effect::IcePick(crate::ice::Pick::ShuffleIntoDeck)]),
                EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "grubber",
        &Definition {
            triggers: &[when(Event::Rezzed, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::ProtectsCentral) > 0 {
                        g.queue(&[Effect::BadPublicity(1)])?;
                    }
                    Ok(())
                })
            })],
            ice: Some(ice(&[pay_end(3), pay_end(3)])),
            ..Definition::EMPTY
        },
    ),
    (
        "lionsmane",
        &Definition {
            ice: Some(ice(&[
                Damage(Hit::net(2)),
                PayOr {
                    credits: 3,
                    penalty: Penalty::NetDamage(2),
                },
                NetUnlessJackOut(2),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "vertigo",
        &Definition {
            timing: crate::eligibility::Timing {
                click_threat: Some(0),
                pass_access_clicks: VERTIGO_ACCESS_CLICKS,
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[when(Event::PassedIce, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::RunnerClicks) < VERTIGO_ACCESS_CLICKS {
                        g.queue(&[Effect::LockAccess])?;
                    }
                    Ok(())
                })
            })],
            ice: Some(ice(&[LoseClicks(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "vicsek",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    let amount = g.context().stats.effective_tags;
                    if amount > 0 {
                        g.queue(&[
                            Effect::Damage(crate::behavior::Damage::Net, amount),
                            Effect::Tag(amount),
                        ])?;
                    }
                    Ok(())
                })
            })],
            ice: Some(ice(&[
                OnFire(Risk::DamageAndTagsPerTag),
                Resolve(&[Effect::Tag(1), Effect::TrashSelf]),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "reverb",
        &Definition {
            ice: Some(Ice {
                rez_adjustment: Some(|p| -p.other_unrezzed_ice()),
                ..ice(&[EndRun; 2])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "paywall",
        &Definition {
            triggers: &[on(
                Event::Encountered,
                Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
            )],
            ice: Some(ice(&[pay_end(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "flywheel",
        &Definition {
            ice: Some(ice(
                &[Resolve(&[Effect::Gain(1), Effect::OptionalDraw(1)]); 2]
            )),
            ..Definition::EMPTY
        },
    ),
];
