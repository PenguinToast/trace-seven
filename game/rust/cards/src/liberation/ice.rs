use crate::behavior::{Branch, Immediate};
use crate::ice::{Alternative, Hit, Trash, TrashTarget};
use crate::shared::prelude::*;

const fn trash_installed(kind: trace7_catalog::Kind) -> Subroutine {
    Subroutine::Trash(Trash {
        target: TrashTarget::OneInstalledKind(kind),
        ..Trash::INSTALLED
    })
}

const HQ_TRASH: Subroutine = Subroutine::Resolve(&[selection(Selection::TrashFromHq)]);
const KNIGHT_ROWS: crate::ice::EncounterRows = crate::ice::EncounterRows::PerTag { threat: 4 };

pub(crate) const CARDS: crate::Definitions = &[
    (
        "tatu_bola",
        &Definition {
            triggers: &[on(Event::PassedIce, order(Orders::ExchangeSelfIce(4)))],
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "tributary",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Move ice",
                crate::limits::Usage::RunStarted,
            )],
            triggers: &[on(Event::FirstRunStarted, order(Orders::OfferOutermost))],
            ice: Some(ice(&[
                Subroutine::Resolve(&[
                    Effect::OptionalDraw(1),
                    Effect::InstallIce(crate::ice::InstallFrom::FreeProtectOther),
                ]),
                Subroutine::Strengthen(2),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "lycian_multi_munition",
        &Definition {
            triggers: &[
                on(
                    Event::Rezzed,
                    order(Orders::GainIceTypes { multiple: true }),
                ),
                on(Event::TurnEnded, Effect::DerezSelf),
            ],
            ice: Some(ice(&[
                Subroutine::IfSubtype(
                    "code gate",
                    crate::ice::Risk::CreditLoss(1),
                    &[
                        Effect::LoseClicks(Side::Runner, 1),
                        Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
                    ],
                ),
                Subroutine::IfSubtype(
                    "sentry",
                    crate::ice::Risk::Trash,
                    &[order(Orders::TrashInstalled(TrashTarget::Program))],
                ),
                Subroutine::IfSubtype(
                    "barrier",
                    crate::ice::Risk::ConditionalEndAndCredits,
                    &[Effect::Gain(1), Effect::Corp(CorpEffect::EndRun)],
                ),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "seraph",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::EncounterOffer)],
            ice: Some(Ice {
                alternatives: &[
                    Alternative::LoseCredits(3),
                    Alternative::PayNet(2),
                    Alternative::PayTags(1),
                ],
                ..ice(&[
                    Subroutine::LoseCredits(3),
                    Subroutine::Damage(Hit::net(2)),
                    Subroutine::Tag(1),
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "cloud_eater",
        &Definition {
            triggers: &[
                crate::behavior::when(Event::Rezzed, |_| {
                    crate::behavior::Decision::Apply(|g| g.mark_used())
                }),
                on(Event::EncounterEnded, Effect::EncounterOffer),
            ],
            reactions: &[Reaction::when(Event::EncounterEnded, |source| {
                source.used()
            })],
            ice: Some(Ice {
                alternatives: &[
                    Alternative::CorpTrashesInstalled,
                    Alternative::PayTags(2),
                    Alternative::PayNet(3),
                ],
                ..ice(&[
                    Subroutine::Trash(Trash::INSTALLED),
                    Subroutine::Tag(2),
                    Subroutine::Damage(Hit::net(3)),
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "descent",
        &Definition {
            triggers: &[crate::Trigger::preview(
                Event::TurnStarted,
                crate::TurnQuestion::ReturnToHand,
                |_| {
                    crate::campaigns::public_question(
                        Source("Add {0} to HQ?"),
                        Branch::immediate(crate::behavior::Label::Answer, Immediate::ReturnToHand),
                    )
                },
            )],
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[
                    Effect::Draw(1),
                    selection(Selection::RecycleAgendas { limit: 2, moved: 0 }),
                ],
                |_| Offer {
                    label: Label::Custom(Source("Expend {0} for 1 credit")),
                    badge: Badge::Hidden,
                    cue: Some("draw"),
                    detail: Some(Key(
                        "Reveal up to 2 agendas in HQ and/or Archives and shuffle them into R&D",
                    )),
                    ..Offer::new(Key("Draw 1 card"))
                },
            )],
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "ablative_barrier",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                prompt: "Install a non-agenda card",
                destination: Some("Choose another server"),
                filter: crate::orders::Filter::NonAgenda,
                except_attacked: true,
                quote: true,
                ..crate::orders::Install::DEFAULT
            })),
            triggers: &[crate::behavior::when(
                Event::RezzedAgainstThisServer,
                |ctx| {
                    if ctx.stats.threat < 3 {
                        return crate::behavior::Decision::Done;
                    }
                    crate::behavior::Decision::Apply(|g| {
                        g.queue(&[crate::orders::order(crate::orders::Orders::InstallFrom(
                            crate::Origin::HandOrArchives,
                        ))])
                    })
                },
            )],
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "m_i_c",
        &Definition {
            timing: crate::eligibility::Timing {
                click_threat: Some(0),
                smart_stop: Some(|w| {
                    w.at_server && (w.paid == PaidWindow::ApproachServer || w.broken_subroutine)
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            abilities: &[action(
                Cost::TrashAndAdvance(0),
                &[Effect::SpendOr {
                    clicks: 1,
                    penalty: crate::ice::Penalty::EndRun,
                }],
                |_| Offer {
                    detail: Some(crate::ability::Text::Nested(
                        "The Runner may spend {0} to continue.",
                        "{0}[click]",
                        Some(1),
                    )),
                    ..Offer::new(Key("End the run"))
                },
            )
            .requires(Requirement::DuringLocalRun)],
            ice: Some(ice(&[
                Subroutine::LoseClicks(1),
                Subroutine::LoseClicks(1),
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "boto",
        &Definition {
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                optional: true,
                prompt: crate::ability::Text::Key("Trash a card from HQ to end the run"),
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
                Subroutine::end_if(|s| s.hq > s.grip),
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
                Subroutine::end_if(|s| s.corp_credits > s.runner_credits),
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
            reactions: &[Reaction::when(Event::Encountered, |g| g.threat() >= 4)],
            triggers: &[on(
                Event::Encountered,
                Effect::SpendOr {
                    clicks: 1,
                    penalty: crate::ice::Penalty::Tag,
                },
            )],
            ice: Some(ice(&[
                Subroutine::Tag(1),
                Subroutine::Damage(crate::ice::Hit {
                    requires: Some(crate::ice::TagRequirement::Tagged),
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
            modifiers: &[Modifier::SingleRigTrashPerEncounter],
            ice: Some(ice(&[
                trash_installed(trace7_catalog::Kind::Resource),
                trash_installed(trace7_catalog::Kind::Hardware),
                trash_installed(trace7_catalog::Kind::Program),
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
                    g.gain(
                        Side::Corp,
                        crate::tag_amount(g.context().stats.effective_tags),
                    )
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
            reactions: &[Reaction::when(Event::Encountered, |g| {
                KNIGHT_ROWS.active(g.threat())
            })],
            triggers: &[KNIGHT_ROWS.trigger()],
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key("End the run.")),
                instruction: Subroutine::EndRun,
            }),
            ice: Some(ice(&[Subroutine::Tag(1), Subroutine::Tag(1)])),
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
