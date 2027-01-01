use crate::ability::{PassCoverage, cash_out};
use crate::behavior::Immediate;
use crate::behavior::{
    Branch, Choice, Confirmation, Damage, Decision, Label, Prompt, paid_trigger, when,
};
use crate::bonuses::{Balance, Bonuses, Recurring, Spend};
use crate::eligibility::Timing;
use crate::shared::prelude::*;

const RASHIDA: &[Effect] = &[Effect::TrashSelf, Effect::Gain(3), Effect::Draw(3)];
const RESPONSE_DAMAGE: u16 = 2;
const UNION_DRAW: u8 = 3;
const BANKERS: i16 = 3;

pub(crate) const fn advancement_bank<const RATE: u8>() -> Definition {
    Definition {
        advanceable: true,
        abilities: const {
            &[cash_out(
                Cost::TrashAndAdvance(0),
                |p| Effect::Gain(p.advancement.saturating_mul(RATE as i16)),
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(i32::from(p.advancement) * i32::from(RATE))
                },
            )]
        },
        ..Definition::EMPTY
    }
}

fn transfer_warning(counters: i16, target: bool) -> Option<&'static str> {
    if counters == 0 {
        Some("No advancement counters")
    } else if !target {
        Some("No target")
    } else {
        None
    }
}

const fn earn<const CLICKS: u8, const AMOUNT: u8>() -> Definition {
    Definition {
        abilities: const {
            &[(if CLICKS == 1 {
                click(&[Effect::Gain(AMOUNT as i16)], |_| {
                    Offer::gain(AMOUNT.into())
                })
            } else {
                action(Cost::Click(CLICKS), &[Effect::Gain(AMOUNT as i16)], |_| {
                    Offer::gain(AMOUNT.into())
                })
            })
            .income()]
        },
        ..Definition::EMPTY
    }
}

/// Executives become agendas only when trashed as part of an access.
/// This applies to central cards too, even when never installed or rezzed.
pub(crate) const fn executive<const POINTS: i16>(modifiers: &'static [Modifier]) -> Definition {
    Definition {
        ai: const { &[crate::ai::Hint::TrashPoints(POINTS)] },
        modifiers,
        triggers: const {
            &[when(Event::TrashedDuringAccess, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Runner, POINTS))
            })]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn subcontract<const CREDITS: i16>() -> Definition {
    Definition {
        abilities: const {
            &[action(
                Cost::Click(1),
                const { &[selection(Selection::Installed { margin: 0 })] },
                |_| Offer {
                    cost: Some(crate::ability::Text::Nested("Trash {0}", "Ice", None)),
                    ..Offer::new(Number("Gain {0}₡", CREDITS as i32))
                },
            )
            .requires(Requirement::InstalledTarget("No eligible ice"))]
        },
        order_rule: const {
            Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Choose ice",
                owner: Some(Side::Corp),
                destination: crate::selection::Destination::TrashFor(CREDITS),
                ..crate::selection::Target::trash(|q| {
                    q.card.kind == trace7_catalog::Kind::Ice && q.rezzed
                })
            }))
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn department<const ONCE: bool>() -> Definition {
    Definition {
        abilities: const {
            &[
                action(
                    Cost::Click(1),
                    &[Effect::Corp(CorpEffect::ChangePower(1))],
                    |_| Offer {
                        badge: Badge::Verb(Key("Add 1 power counter")),
                        ..Offer::new(Key("Add 1 power counter"))
                    },
                )
                .ordered(0)
                .identified(0),
                {
                    let boost = action(
                        Cost::SelectPayment,
                        const {
                            &[selection(Selection::BoostIce {
                                local: false,
                                power: 1,
                            })]
                        },
                        |_| Offer {
                            badge: Badge::Verb(Key("Ice boost")),
                            cost: Some(Number("{0} power", 1)),
                            ..Offer::new(Key("Ice boost"))
                        },
                    )
                    .requires(Requirement::BoostableIce {
                        local: false,
                        power: 1,
                    })
                    .mode("boost", 1);
                    if ONCE { boost.once() } else { boost }
                }
                .identified(1),
            ]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "c_i_fund",
        &Definition {
            abilities: &[crate::ability::cash_out(
                Cost::TrashAndPay(2),
                |p| Effect::Gain(p.credits),
                |_| Offer {
                    cost: Some(crate::ability::Text::Join(
                        &Number("Pay {0}₡", 2),
                        &Key("Trash this card"),
                    )),
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(crate::ability::Text::Opaque("Take {0}₡", "X"))
                },
            )],
            ..crate::shared::credit_fund()
        },
    ),
    (
        "zaibatsu_loyalty",
        &Definition {
            modifiers: &[Modifier::PreventExposure(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "reconstruction_contract",
        &Definition {
            triggers: &[when(Event::MeatDamageSuffered, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Place 1 advancement counter")),
                    yes: Branch::immediate(Label::Answer, Immediate::Advance(1)),
                    no: Branch::pass(Label::Answer),
                })
            })],
            abilities: &[cash_out(
                Cost::TrashAndAdvance(0),
                |p| {
                    selection(Selection::PreserveAdvancement {
                        counters: p.advancement,
                        target: None,
                    })
                },
                |_| Offer {
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Verb(Key("Advance")),
                    ..Offer::new(Key("Place advancement counters"))
                },
            )
            .warn_when(|g| transfer_warning(g.advancement(), g.other_advanceable()))],
            ..Definition::EMPTY
        },
    ),
    (
        "toshiyuki_sakai",
        &Definition {
            advanceable: true,
            triggers: &[on(
                Event::AccessedInstalled,
                selection(Selection::SwapOnAccess),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ibrahim_salem",
        &Definition {
            rez_cost: Some(crate::rez::Cost::FORFEIT),
            triggers: &[on(
                Event::TurnStarted,
                Effect::Inspect(crate::selection::Inspection::Name(
                    crate::selection::GripMatch::InspectToTrash,
                )),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "quarantine_system",
        &Definition {
            abilities: &[action(
                Cost::SelectPayment,
                &[selection(Selection::ForfeitForRez {
                    count: 3,
                    per_point: 2,
                })],
                |_| Offer {
                    cost: Some(Key("Forfeit an agenda")),
                    badge: Badge::Verb(Key("Rez")),
                    ..Offer::new(Key("Rez"))
                },
            )
            .requires(Requirement::ForfeitableAgenda)],
            ..Definition::EMPTY
        },
    ),
    (
        "mumbad_city_hall",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                reveal: true,
                ..crate::orders::Install::DEFAULT
            })),
            abilities: &[action(
                Cost::Click(1),
                &[selection(Selection::Alliance)],
                |_| Offer {
                    badge: Badge::Verb(Key("Search R&D?")),
                    ..Offer::new(Key("Search R&D?"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "broadcast_square",
        &Definition {
            triggers: &[on(Event::BeforeBadPublicity, Effect::TraceForPrevention)],
            trace: Some(&crate::trace::Trace::new(
                3,
                Key("Prevent"),
                &[Effect::PreventBadPublicity],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "allele_repression",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::TrashAndAdvance(0),
                |p| {
                    Effect::Corp(CorpEffect::Batch(crate::orders::Batch::ExchangeHand(
                        p.advancement.max(0) as u16,
                    )))
                },
                |_| Offer {
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Verb(Key("Swap")),
                    ..Offer::new(Key("Swap"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "neurostasis",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::Accessed, |g| {
                if g.advancement == 0 {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Number("Pay {0}₡", 3)),
                    yes: Branch::resolved_steps(
                        Label::Answer,
                        [Effect::Corp(CorpEffect::Batch(
                            crate::orders::Batch::ShuffleRig(g.advancement as u16),
                        ))],
                    )
                    .paying_ability(3),
                    no: Branch::pass(Label::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    ("it_department", &department::<false>()),
    (
        "aggressive_secretary",
        &Definition {
            advanceable: true,
            timing: Timing::ADVANCED_AMBUSH,
            triggers: &[when(Event::AccessedInstalled, |g| {
                paid_trigger(
                    Side::Corp,
                    2,
                    Branch::resolved_steps(
                        Confirmation::Optional,
                        [Effect::Corp(CorpEffect::Batch(
                            crate::orders::Batch::TrashInstalledKind {
                                kind: trace7_catalog::Kind::Program,
                                max: g.advancement as u16,
                            },
                        ))],
                    ),
                )
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "shattered_remains",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::AccessedInstalled, |g| {
                if g.advancement == 0 {
                    Decision::Done
                } else {
                    paid_trigger(
                        Side::Corp,
                        1,
                        Branch::resolved_steps(
                            Confirmation::Optional,
                            [Effect::Corp(CorpEffect::Batch(
                                crate::orders::Batch::TrashInstalledKind {
                                    kind: trace7_catalog::Kind::Hardware,
                                    max: g.advancement as u16,
                                },
                            ))],
                        ),
                    )
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "worlds_plaza",
        &Definition {
            modifiers: &[Modifier::HostAssets {
                limit: 3,
                allow_restricted: true,
                allow_agendas: false,
                discount: 0,
            }],
            abilities: &[action(
                Cost::Click(1),
                &[selection(Selection::HostAndRez(2))],
                |_| Offer {
                    badge: Badge::Verb(Key("Install")),
                    ..Offer::new(Key("Install and rez"))
                },
            )
            .requires(Requirement::CanHostAndRez(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "franchise_city",
        &Definition {
            modifiers: &[Modifier::RevealAccessKind(trace7_catalog::Kind::Agenda)],
            triggers: &[
                crate::combat::Instruction::AddToScore(Side::Corp, 1).on(Event::AgendaAccessed)
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "expose",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::TrashAndAdvance(0),
                |p| Effect::RemoveBadPublicity(p.advancement.clamp(0, i16::from(u8::MAX)) as u8),
                |p| Offer {
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(Number("Remove {0} bad publicity", i32::from(p.advancement)))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "long_term_investment",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::Load(2))],
            abilities: &[action(
                Cost::Click(1),
                &[order(Orders::TransferCredits(
                    crate::orders::Transfer::Withdraw {
                        trash: false,
                        reserve: true,
                    },
                ))],
                |_| Offer {
                    badge: Badge::Verb(Key("Take credits")),
                    ..Offer::new(Key("Take credits"))
                },
            )
            .requires(Requirement::HeldCredits(8))],
            ..Definition::EMPTY
        },
    ),
    (
        "sealed_vault",
        &Definition {
            abilities: &[
                action(
                    Cost::Pay(1),
                    &[order(Orders::TransferCredits(
                        crate::orders::Transfer::Deposit,
                    ))],
                    |_| Offer {
                        cost: Some(Number("Pay {0}₡", 1)),
                        badge: Badge::Verb(crate::ability::Text::Opaque("Place {0}₡", "X")),
                        ..Offer::new(crate::ability::Text::Opaque("Place {0}₡", "X"))
                    },
                )
                .ordered(0)
                .identified(0),
                action(
                    Cost::Click(1),
                    &[order(Orders::TransferCredits(
                        crate::orders::Transfer::Withdraw {
                            trash: false,
                            reserve: false,
                        },
                    ))],
                    |_| Offer {
                        badge: Badge::Verb(crate::ability::Text::Opaque("Take {0}₡", "X")),
                        ..Offer::new(crate::ability::Text::Opaque("Take {0}₡", "X"))
                    },
                )
                .mode("withdraw", 1)
                .identified(1),
                action(
                    Cost::TrashAfterSelection,
                    &[order(Orders::TransferCredits(
                        crate::orders::Transfer::Withdraw {
                            trash: true,
                            reserve: false,
                        },
                    ))],
                    |_| Offer {
                        cost: Some(Key("Trash this card")),
                        badge: Badge::Verb(crate::ability::Text::Opaque("Take {0}₡", "X")),
                        ..Offer::new(crate::ability::Text::Opaque("Take {0}₡", "X"))
                    },
                )
                .mode("cash-out", 2)
                .identified(2),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "tenma_line",
        &Definition {
            abilities: &[action(
                Cost::Click(1),
                &[selection(Selection::ExchangeIce(None))],
                |_| Offer {
                    badge: Badge::Verb(Key("Swap")),
                    ..Offer::new(Key("Swap two pieces of ice?"))
                },
            )
            .requires(Requirement::MinimumInstalledIce(
                2,
                "Install at least 2 pieces of ice.",
            ))],
            ..Definition::EMPTY
        },
    ),
    (
        "student_loans",
        &Definition {
            modifiers: &[Modifier::RepeatEventTax(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "plan_b",
        &Definition {
            advanceable: true,
            triggers: &[on(
                Event::Accessed,
                selection(Selection::ScoreByAdvancement),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "elizabeth_mills",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::RemoveBadPublicity(1))],
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[
                    selection(Selection::Installed { margin: 0 }),
                    Effect::BadPublicity(1),
                ],
                |_| Offer {
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(Key("Trash a resource"))
                },
            )],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Trash a resource",
                ..crate::selection::Target::trash(|c| {
                    c.faceup
                        && c.card.kind == trace7_catalog::Kind::Resource
                        && c.card.has_subtype("location")
                })
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "brain_taping_warehouse",
        &Definition {
            ai: &[Hint::UtilityAsset],
            modifiers: &[Modifier::IceDiscountPerClick("bioroid")],
            ..Definition::EMPTY
        },
    ),
    (
        "team_sponsorship",
        &Definition {
            triggers: &[on(
                Event::AgendaScored,
                order(Orders::InstallFrom(Origin::HandOrArchives)),
            )],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                quote: true,
                price: crate::orders::InstallPrice::WaiveCredits,
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "early_premiere",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                selection(Selection::OfferPaidRootAdvancement(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "isabel_mcguire",
        &Definition {
            abilities: &[action(
                Cost::Click(1),
                &[selection(Selection::ReturnInstalled)],
                |_| Offer {
                    badge: Badge::Verb(Key("To HQ")),
                    ..Offer::new(Key("Return a card to HQ"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "levy_university",
        &Definition {
            abilities: &[action(
                Cost::ClickAndPay(1),
                &[selection(Selection::SearchToHq)],
                |_| Offer {
                    badge: Badge::Verb(Key("Search R&D for ice")),
                    cost: Some(Number("Pay {0}₡", 1)),
                    ..Offer::new(Key("Reveal ice and add it to HQ"))
                },
            )],
            order_rule: Some(&crate::orders::Rule::FindAndReveal {
                prompt: "Reveal ice and add it to HQ",
                eligible: |c| c.kind == trace7_catalog::Kind::Ice,
                shuffle_only: true,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "political_dealings",
        &Definition {
            triggers: &[crate::on_printed_subject(
                Event::CorpCardDrawn,
                |uid, id| {
                    (id.card().kind == trace7_catalog::Kind::Agenda)
                        .then_some(selection(Selection::InstallDrawn(uid)))
                },
            )],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                reveal: true,
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "bioroid_work_crew",
        &Definition {
            abilities: &[action(
                Cost::TrashAndAdvance(0),
                &[order(Orders::InstallFrom(Origin::Hand))],
                |_| Offer {
                    badge: Badge::Verb(Key("Install")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::new(Key("Choose a card to install"))
                },
            )
            .requires(Requirement::All(&[
                Requirement::AfterOperation,
                Requirement::InstallFromHq,
            ]))],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                optional: false,
                purpose: false,
                allows_empty_activation: true,
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "raman_rai",
        &Definition {
            triggers: &[crate::on_subject(Event::CorpCardDrawn, |uid| {
                selection(Selection::SwapDrawn(uid))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "alexa_belsky",
        &Definition {
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[order(Orders::ChooseAmount)],
                |_| Offer {
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(Key("Shuffle"))
                },
            )],
            order_rule: Some(&crate::orders::Rule::AmountHint(
                crate::orders::AmountHint::ProtectHq { per_card: 2 },
            )),
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: true,
                numeric: true,
                prompt: |_| Some(Key("spend how many credits?")),
                purpose: crate::selection::PickPurpose::Unspecified,
                limit: |b| b.runner_funds,
                preferred: |_, _| 0,
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: None,
                    remove_tags: 0,
                    then: smallvec::smallvec![selection(Selection::ShuffleExcept {
                        spend: n,
                        per_card: 2
                    })],
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "shi_kyu",
        &Definition {
            triggers: &[on(Event::Accessed, selection(Selection::OutsideRdAmount))],
            order_rule: Some(&crate::orders::Rule::AmountHint(
                crate::orders::AmountHint::DamageOrPoints,
            )),
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: true,
                numeric: true,
                prompt: |_| Some(Key("spend how many credits?")),
                purpose: crate::selection::PickPurpose::Unspecified,
                limit: |b| b.credits,
                preferred: |_, _| 0,
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: Some(n),
                    remove_tags: 0,
                    then: smallvec::smallvec![selection(Selection::DamageOrPoints {
                        damage: n,
                        points: -1
                    })],
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "full_immersion_recstudio",
        &Definition {
            modifiers: &[
                Modifier::HostAssets {
                    limit: 2,
                    allow_restricted: true,
                    allow_agendas: true,
                    discount: 0,
                },
                Modifier::TrashPerHosted(3),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "nasx",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(1)),
                on(Event::OtherCardIncome, order(Orders::ChooseAmount)),
            ],
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: true,
                numeric: true,
                prompt: |_| Some(Key("spend how many credits?")),
                purpose: crate::selection::PickPurpose::Unspecified,
                limit: |b| b.credits.min(2),
                preferred: |_, _| 0,
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: None,
                    remove_tags: 0,
                    then: smallvec::smallvec![
                        Effect::Gain(-n),
                        Effect::Corp(CorpEffect::ChangePower(n))
                    ],
                },
            }),
            abilities: &[cash_out(
                Cost::ClickAndTrash(1),
                |p| Effect::Gain(p.power.saturating_mul(2)),
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(i32::from(p.power) * 2)
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sundew",
        &Definition {
            modifiers: &[Modifier::FirstClickIncome(2)],
            reactions: &[Reaction::when(Event::RunStarted, |g| {
                g.earned_this_action()
            })],
            triggers: &[on(Event::RunStarted, Effect::RepayIncome(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "malia_z0l0k4",
        &Definition {
            modifiers: &[Modifier::BlankMarked],
            triggers: &[on(
                Event::Rezzed,
                selection(Selection::Installed { margin: 0 }),
            )],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Resource",
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: crate::selection::Destination::MarkWhileRezzed { ice_subtype: None },
                ..crate::selection::Target::trash(|c| {
                    c.faceup
                        && c.card.kind == trace7_catalog::Kind::Resource
                        && !c.card.has_subtype("virtual")
                })
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "anson_rose",
        &Definition {
            reactions: &[Reaction::when(Event::IceRezzed, |f| f.advancement() > 0)],
            triggers: &[
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| g.advance_source(1))
                }),
                crate::on_subject(Event::IceRezzed, |uid| {
                    selection(Selection::MoveToRezzedIce(uid))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "kuwinda_k4h1u3",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Trace")),
                    yes: Branch::steps(Label::Answer, &[Effect::Trace(crate::trace::Bid::ABILITY)]),
                    no: Branch::pass(Label::Answer),
                })
            })],
            trace: Some(&crate::trace::Trace {
                ice_base: Some(|source| source.power()),
                failure: &[Effect::Corp(CorpEffect::ChangePower(1))],
                ..crate::trace::Trace::new(
                    0,
                    Key("Do 1 core damage"),
                    &[Effect::Damage(Damage::Core, 1), Effect::TrashSelf],
                )
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "amani_senai",
        &Definition {
            triggers: &[
                crate::on_subject(Event::AgendaScored, |uid| {
                    selection(Selection::TraceForRequirement(uid))
                }),
                crate::on_subject(Event::AgendaStolen, |uid| {
                    selection(Selection::TraceForRequirement(uid))
                }),
            ],
            trace: Some(&crate::trace::Trace::new(
                0,
                Key("Return an installed card to the grip"),
                &[selection(Selection::Installed { margin: 0 })],
            )),
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Return an installed card to the grip",
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: crate::selection::Destination::Grip,
                ..crate::selection::Target::trash(|_| true)
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "executive_boot_camp",
        &Definition {
            triggers: &[on(Event::TurnStarted, selection(Selection::ChooseRez(1)))],
            abilities: &[action(
                Cost::TrashAndPay(1),
                &[selection(Selection::SearchMatching)],
                |_| Offer {
                    badge: Badge::Verb(Key("Search R&D?")),
                    cost: Some(crate::ability::Text::Join(
                        &Number("Pay {0}₡", 1),
                        &Key("Trash this card"),
                    )),
                    ..Offer::new(Key("Search for a card to reveal"))
                },
            )],
            order_rule: Some(&crate::orders::Rule::FindAndReveal {
                prompt: "Add a card to HQ",
                eligible: |c| c.kind == trace7_catalog::Kind::Asset,
                shuffle_only: true,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "synth_dna_modification",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Net damage",
                crate::limits::Usage::Source,
            )],
            reactions: &[Reaction::when(Event::Break, |g| {
                !g.used() && g.encountering_subtype("ap")
            })],
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| {
                    g.mark_used()?;
                    g.damage(1, Damage::Net)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mumbad_construction_co",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| g.advance_source(1))
            })],
            abilities: &[action(
                Cost::Pay(2),
                &[selection(Selection::Installed { margin: 0 })],
                |_| Offer {
                    badge: Badge::Verb(Key("Advance")),
                    cost: Some(Number("Pay {0}₡", 2)),
                    ..Offer::new(Key("Move 1 advancement counter"))
                },
            )
            .warn_when(|g| transfer_warning(g.advancement(), g.has_target()))],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Move 1 advancement counter",
                purpose: crate::selection::PickPurpose::Unspecified,
                owner: None,
                destination: crate::selection::Destination::MoveAdvancement(1),
                ..crate::selection::Target::trash(|c| !c.source && (c.faceup || c.rezzed))
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "warden_fatuma",
        &Definition {
            modifiers: &[Modifier::PrefixOnIce("bioroid")],
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key("The Runner loses [click].")),
                instruction: crate::ice::Subroutine::Resolve(&[Effect::LoseClicks(
                    Side::Runner,
                    1,
                )]),
            }),
            ..Definition::EMPTY
        },
    ),
    ("the_board", &executive::<2>(&[Modifier::RunnerPointTax(1)])),
    (
        "lakshmi_smartfabrics",
        &Definition {
            reactions: &[Reaction::fixed(Event::CardRezzed)],
            timing: Timing {
                smart_rez: Some(|w| w.at_server && w.paid == PaidWindow::ApproachServer),
                ..Timing::DEFAULT
            },
            triggers: &[on(
                Event::CardRezzed,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[action(
                Cost::SelectPayment,
                &[selection(Selection::RevealAndProtect)],
                |_| Offer {
                    cost: Some(Key("Power counters")),
                    badge: Badge::Verb(Key("Reveal")),
                    ..Offer::new(Key("Choose an agenda"))
                },
            )
            .requires(Requirement::AffordableAgenda)],
            ..Definition::EMPTY
        },
    ),
    (
        "mark_yale",
        &Definition {
            modifiers: &[Modifier::AgendaCounterIncome(1)],
            abilities: &[
                action(Cost::TrashAndAdvance(0), &[Effect::Gain(2)], |_| Offer {
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(2)
                })
                .ordered(0)
                .identified(0),
                action(
                    Cost::SelectPayment,
                    &[selection(Selection::SpendAgenda), Effect::Gain(2)],
                    |_| Offer {
                        cost: Some(Key("Spend 1 agenda counter")),
                        badge: Badge::Verb(Number("Gain {0}₡", 2)),
                        ..Offer::new(Number("Gain {0}₡", 2))
                    },
                )
                .requires(Requirement::SpendableAgenda)
                .mode("spend-counter", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "drudge_work",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::Corp(CorpEffect::ChangePower(3)))],
            abilities: &[action(
                Cost::ClickPower(1),
                &[selection(Selection::RecycleAgendaForPoints)],
                |_| Offer {
                    badge: Badge::Verb(Key("Reveal")),
                    ..Offer::new(Key("Reveal"))
                },
            )
            .requires(Requirement::RecoverableAgenda)],
            ..Definition::EMPTY
        },
    ),
    (
        "daily_business_show",
        &Definition {
            modifiers: &[Modifier::ExtraFirstCorpDraw],
            triggers: &[on(Event::FirstCorpDraw, selection(Selection::BottomDrawn))],
            ..Definition::EMPTY
        },
    ),
    (
        "constellation_protocol",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                selection(Selection::Transfer {
                    from: None,
                    to: None,
                }),
            )],
            order_rule: Some(&crate::orders::Rule::Transfer {
                ice_only: true,
                amount_limit: None,
                purposes: false,
                origin: "Move 1 advancement counter",
                destination: "Place advancement counters",
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "kala_ghoda_real_tv",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Top of stack")),
                    yes: Branch::steps(
                        Confirmation::Optional,
                        &[Effect::LookTop {
                            public_count: false,
                            revealed: false,
                            pile: Side::Runner,
                            count: 1,
                        }],
                    ),
                    no: Branch::pass(Confirmation::Optional),
                })
            })],
            abilities: &[action(
                Cost::TrashAndAdvance(0),
                &[Effect::TrashStack {
                    by: Side::Runner,
                    count: 1,
                }],
                |_| Offer {
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(Key("Top of stack"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "advanced_assembly_lines",
        &Definition {
            reactions: &[Reaction::fixed(Event::Rezzed)],
            triggers: &[on(Event::Rezzed, Effect::Gain(3))],
            abilities: &[action(
                Cost::TrashAndAdvance(0),
                &[order(Orders::InstallFrom(Origin::Hand))],
                |_| Offer {
                    badge: Badge::Verb(Key("Install")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::new(Key("Install"))
                },
            )
            .requires(Requirement::All(&[
                Requirement::OutsideRun,
                Requirement::InstallFromHq,
            ]))],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                filter: crate::orders::Filter::NonAgenda,
                optional: false,
                purpose: false,
                allows_empty_activation: true,
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "shannon_claire",
        &Definition {
            abilities: &[
                action(Cost::Click(1), &[Effect::DrawBottom], |_| Offer {
                    badge: Badge::Verb(Key("Draw 1")),
                    ..Offer::new(crate::ability::Text::Join(
                        &Key("Draw 1 card"),
                        &Key("Bottom of R&D"),
                    ))
                })
                .ordered(0)
                .identified(0),
                action(
                    Cost::TrashAndAdvance(0),
                    &[Effect::Resolve(Event::Activated)],
                    |_| Offer {
                        cost: Some(Key("Trash this card")),
                        badge: Badge::Verb(Key("Trash")),
                        ..Offer::new(Key("Bottom of R&D"))
                    },
                )
                .mode("search", 1)
                .identified(1),
            ],
            triggers: &[when(Event::Activated, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Choose an agenda")),
                    yes: Branch::steps(
                        Label::Choice(Key("R&D")),
                        const { &[selection(Selection::BottomAgenda { archives: false })] },
                    ),
                    no: Branch::steps(
                        Label::Choice(Key("Archives")),
                        const { &[selection(Selection::BottomAgenda { archives: true })] },
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "museum_of_history",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                Effect::Corp(CorpEffect::RecycleIfChosen(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "lady_liberty",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[action(
                Cost::Click(3),
                &[selection(Selection::ScoreMatchingPower)],
                |_| Offer {
                    badge: Badge::Verb(Key("Score")),
                    ..Offer::new(Key("Score"))
                },
            )
            .requires(Requirement::MatchingAgenda)],
            ..Definition::EMPTY
        },
    ),
    (
        "contract_killer",
        &Definition {
            advanceable: true,
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::new(Key("Choose one effect"))
                },
            )
            .requires(Requirement::Advancement(2))],
            triggers: &[when(Event::Activated, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Choose one effect")),
                    yes: Branch::impact(
                        Label::Choice(Number("{0} meat damage", 2)),
                        crate::combat::Impact::Damage(Damage::Meat, 2),
                    ),
                    no: Branch::steps(
                        Label::Choice(Key("Trash a connection")),
                        const { &[selection(Selection::Installed { margin: 0 })] },
                    ),
                })
            })],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Trash a connection",
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: crate::selection::Destination::Trash { review: false },
                ..crate::selection::Target::trash(|c| c.faceup && c.card.has_subtype("connection"))
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "test_ground",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::TrashAndAdvance(0),
                |p| selection(Selection::DerezCopies(p.advancement.max(0) as u16)),
                |_| Offer {
                    badge: Badge::Verb(Key("Derez")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::new(Key("Derez a card"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "lily_lockwell",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::Draw(3))],
            abilities: &[action(
                Cost::ClickRemoveTag,
                &[selection(Selection::SearchToTop)],
                |_| Offer {
                    cost: Some(Key("Remove 1 tag")),
                    badge: Badge::Verb(Key("Search R&D?")),
                    ..Offer::new(Key("Top of R&D"))
                },
            )],
            order_rule: Some(&crate::orders::Rule::FindAndReveal {
                prompt: "Top of R&D",
                eligible: |c| c.kind == trace7_catalog::Kind::Operation,
                shuffle_only: true,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "sensie_actors_union",
        &Definition {
            ai: &[crate::ai::Hint::UnprotectedStart {
                credits: 0,
                draw: UNION_DRAW,
            }],
            triggers: &[when(Event::TurnStarted, |f| {
                if !f.unprotected_root {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Number("Draw {0} cards?", UNION_DRAW.into())),
                    yes: Branch::steps(
                        Confirmation::Draw,
                        const { &[Effect::Draw(UNION_DRAW), selection(Selection::BottomHq)] },
                    ),
                    no: Branch::pass(Confirmation::Draw),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mca_austerity_policy",
        &Definition {
            triggers: &[crate::behavior::runner_start_loss::<1>(Event::Activated)],
            abilities: &[
                action(
                    Cost::Click(1),
                    &[
                        Effect::Corp(CorpEffect::ChangePower(1)),
                        Effect::Resolve(Event::Activated),
                    ],
                    |_| Offer {
                        badge: Badge::Verb(Key("Power counters")),
                        ..Offer::new(Key("Power counters"))
                    },
                )
                .once()
                .ordered(0)
                .identified(0),
                action(
                    Cost::ClickPowerAndTrash(3),
                    &[Effect::GainClicks(4)],
                    |_| Offer {
                        cost: Some(crate::ability::Text::Join(
                            &Key("Trash this card"),
                            &crate::ability::Text::Count("{n} power counters", 3),
                        )),
                        badge: Badge::Verb(Key("Trash")),
                        ..Offer::new(Number("Gain {0} clicks", 4))
                    },
                )
                .mode("gain-clicks", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "indian_union_stock_exchange",
        &Definition {
            reactions: &[Reaction::fixed(Event::ForeignCorpCard)],
            triggers: &[on(Event::ForeignCorpCard, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_town",
        &Definition {
            rez_cost: Some(crate::rez::Cost::Forfeit {
                discount: None,
                prompt: "Forfeit an agenda",
                verb: false,
            }),
            triggers: &[on(
                Event::TurnStarted,
                selection(Selection::Installed { margin: 0 }),
            )],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Trash a resource",
                optional: true,
                destination: crate::selection::Destination::TrashAsCost,
                ..crate::selection::Target::trash(|c| {
                    c.card.kind == trace7_catalog::Kind::Resource && c.faceup
                })
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "tech_startup",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Source("Trash {0}")),
                    yes: Branch::steps(
                        Confirmation::Optional,
                        const {
                            &[
                                Effect::TrashSourceAsCost,
                                order(Orders::InstallFrom(Origin::Deck)),
                            ]
                        },
                    ),
                    no: Branch::pass(Confirmation::Optional),
                })
            })],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                filter: crate::orders::Filter::Asset,
                reveal: true,
                purpose: false,
                decline: Some("Shuffle only"),
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "blacklist",
        &Definition {
            modifiers: &[Modifier::LockHeap],
            ..Definition::EMPTY
        },
    ),
    (
        "hyoubu_research_facility",
        &Definition {
            triggers: &[crate::Trigger::secret_bid(|bids| {
                bids.first_this_turn
                    .then_some(Effect::Gain(i16::from(bids.corp)))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "chief_slee",
        &Definition {
            triggers: &[when(Event::EncounterFinished, |_| {
                Decision::Apply(|g| {
                    let n = g.context().stats.unbroken_rows.min(i16::MAX as usize) as i16;
                    g.queue(&[Effect::Corp(CorpEffect::ChangePower(n))])
                })
            })],
            abilities: &[action(
                Cost::ClickPower(5),
                &[Effect::Damage(Damage::Meat, 5)],
                |_| Offer {
                    cost: Some(Number("{0} power counters", 5)),
                    ..Offer::new(Number("{0} meat damage", 5))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "jeeves_model_bioroids",
        &Definition {
            modifiers: &[Modifier::RepeatActionRefund {
                threshold: 3,
                clicks: 1,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "clyde_van_rite",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Number("Pay {0}₡", 1)),
                    yes: Branch::pass(Confirmation::Optional)
                        .paying(crate::behavior::Price::credits(1)),
                    no: Branch::steps(
                        Confirmation::Optional,
                        &[Effect::TrashStack {
                            by: Side::Runner,
                            count: 1,
                        }],
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "marilyn_campaign",
        &Definition {
            ai: &[Hint::DeferredIncome],
            reactions: &[
                Reaction::fixed(Event::Rezzed),
                crate::shared::campaign_order::<2, 0>(),
            ],
            triggers: &[
                on(Event::Rezzed, Effect::Load(8)),
                on(Event::TurnStarted, Effect::Take(2)),
                on(Event::Emptied, Effect::TrashSelf),
                crate::Trigger::optional(Event::TrashedRezzed, || Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Shuffle into R&D")),
                    yes: Branch::steps(Confirmation::Optional, &[Effect::RecycleSelfFromArchives]),
                    no: Branch::steps(Confirmation::Optional, &[]),
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "open_forum",
        &Definition {
            triggers: &[
                on(Event::AfterMandatoryDraw, Effect::RevealRdTopToHq),
                on(Event::AfterMandatoryDraw, selection(Selection::ReturnTop)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "estelle_moon",
        &Definition {
            triggers: &[on(
                Event::RemoteRootInstalled,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[cash_out(
                Cost::TrashAndAdvance(0),
                |p| Effect::gain_and_draw(p.power.saturating_mul(2), p.power.max(0) as u16),
                |_| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::new(Key("Draw cards"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "whampoa_reclamation",
        &Definition {
            abilities: &[action(Cost::TrashGrip, &[], |_| Offer {
                cost: Some(Key("Trash 1 card from HQ")),
                ..Offer::new(Key("Bottom of R&D"))
            })
            .once()],
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                optional: false,
                prompt: crate::ability::Text::Key("Trash"),
                effects: &[Effect::Corp(CorpEffect::BottomFromArchives {
                    count: 1,
                    optional: false,
                })],
            }),
            ..Definition::EMPTY
        },
    ),
    ("security_subcontract", &subcontract::<4>()),
    (
        "api_s_keeper_isobel",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                selection(Selection::Installed { margin: 0 }),
            )],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Gain {0} credits",
                purpose: crate::selection::PickPurpose::Unspecified,
                owner: Some(Side::Corp),
                optional: true,
                destination: crate::selection::Destination::SpendAdvancementFor(3),
                ..crate::selection::Target::trash(|q| q.advancement > 0)
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "pad_factory",
        &Definition {
            abilities: &[action(
                Cost::Click(1),
                &[selection(Selection::Installed { margin: 0 })],
                |_| Offer {
                    badge: Badge::Verb(Key("Advance")),
                    ..Offer::new(Key("Place 1 advancement counter"))
                },
            )],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Place {0} advancement counters",
                purpose: crate::selection::PickPurpose::Unspecified,
                owner: None,
                destination: crate::selection::Destination::AdvanceAndLock(1),
                ..crate::selection::Target::trash(|_| true)
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "space_camp",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(
                Event::Accessed,
                selection(Selection::Installed { margin: 0 }),
            )],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Place advancement counters",
                purpose: crate::selection::PickPurpose::Unspecified,
                optional: true,
                owner: Some(Side::Corp),
                destination: crate::selection::Destination::Advance(|_| 1),
                ..crate::selection::Target::trash(|q| q.advanceable)
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "executive_search_firm",
        &Definition {
            abilities: &[action(
                Cost::Click(1),
                &[selection(Selection::SearchMatching)],
                |_| Offer::new(Key("Search R&D?")),
            )],
            order_rule: Some(&crate::orders::Rule::FindAndReveal {
                shuffle_only: true,
                prompt: "Search R&D?",
                eligible: |c| {
                    ["executive", "sysop", "character"]
                        .iter()
                        .any(|s| c.has_subtype(s))
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "clone_suffrage_movement",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    if g.in_unprotected_root() {
                        g.queue(&[Effect::Corp(CorpEffect::ToHq(
                            crate::orders::Search::RecoverOperation,
                        ))])?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "docklands_crackdown",
        &Definition {
            modifiers: &[Modifier::FirstInstallPerPower(1)],
            abilities: &[action(
                Cost::Click(2),
                &[Effect::Corp(CorpEffect::ChangePower(1))],
                |_| Offer {
                    badge: Badge::Verb(Key("Add 1 power counter")),
                    ..Offer::new(Key("Add 1 power counter"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "the_news_now_hour",
        &Definition {
            modifiers: &[Modifier::BlockRunnerCurrent],
            ..Definition::EMPTY
        },
    ),
    (
        "genetics_pavilion",
        &Definition {
            modifiers: &[Modifier::RunnerDrawLimit(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "psychic_field",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::NetPerGrip,
                Key("No effect"),
                crate::ability::Text::Opaque("{0} net damage", "X"),
                &[],
                &[Effect::NetPerGrip],
            )),
            triggers: &[
                on(Event::AccessedInstalled, Effect::Psi(None)),
                on(Event::Exposed, Effect::Psi(None)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "technoco",
        &Definition {
            modifiers: &[Modifier::TechnologyInstallTax(1)],
            triggers: &[when(
                Event::TechnologyInstalled,
                crate::shared::offer_corp_credit,
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "personalized_portal",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::DrawFor(Side::Runner, 1)),
                when(Event::TurnStarted, |ctx| {
                    let amount = (ctx.stats.grip / 2) as i32;
                    if amount == 0 {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Number("Gain {0} credits", amount)),
                        yes: Branch::immediate(
                            Label::Answer,
                            Immediate::Gain(Side::Corp, amount as i16),
                        ),
                        no: Branch::pass(Label::Answer),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "siu",
        &Definition {
            trace: Some(&crate::trace::Trace::new(
                3,
                Key("Give 1 tag"),
                &[Effect::Tag(1)],
            )),
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::steps(
                        Label::AnswerTerms {
                            cost: &Key("Trash this card"),
                            effect: &Key("Trace"),
                        },
                        &[Effect::TrashSelf, Effect::Trace(crate::trace::Bid::ABILITY)],
                    ),
                    no: Branch::pass(Label::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    ("director_haas", &executive::<2>(&[Modifier::CorpClicks(1)])),
    (
        "victoria_jenkins",
        &executive::<2>(&[Modifier::RunnerClicks(-1)]),
    ),
    (
        "chairman_hiro",
        &executive::<2>(&[Modifier::MaxRunnerHand(-2)]),
    ),
    (
        "watchdog",
        &Definition {
            modifiers: &[Modifier::FirstIceDiscountPerTag(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "sandburg",
        &Definition {
            modifiers: &[Modifier::IceStrengthPerCredits {
                minimum: 10,
                step: 5,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "fumiko_yamamori",
        &Definition {
            triggers: &[crate::Trigger::secret_bid(|bids| {
                (bids.corp != bids.runner).then_some(Effect::Damage(Damage::Meat, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "dedicated_server",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::RezIce,
            bonuses: Bonuses::recurring(
                2,
                |cost| matches!(cost, Spend::Rez { card, .. } if card.card().kind == trace7_catalog::Kind::Ice),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "mumba_temple",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Rez,
            bonuses: Bonuses::recurring(2, |cost| matches!(cost, Spend::Rez { .. })),
            ..Definition::EMPTY
        },
    ),
    (
        "net_police",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Trace,
            bonuses: Bonuses {
                recurring: Some(Recurring {
                    amount: Balance::RunnerLink,
                    accepts: |cost| matches!(cost, Spend::Trace),
                }),
                ..Bonuses::NONE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "primary_transmission_dish",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Trace,
            bonuses: Bonuses::recurring(3, |cost| matches!(cost, Spend::Trace)),
            ..Definition::EMPTY
        },
    ),
    (
        "the_root",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Build,
            bonuses: Bonuses::recurring(3, |cost| {
                matches!(
                    cost,
                    Spend::Advance { .. } | Spend::CorpInstall { .. } | Spend::Rez { .. }
                )
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "zealous_judge",
        &Definition {
            rez_restriction: Some(|s| (!s.tagged).then_some("The Runner must be tagged.")),
            abilities: &[action(Cost::ClickAndPay(1), &[Effect::Tag(1)], |_| {
                Offer::new(Number("Give {0} tag", 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "elizas_toybox",
        &Definition {
            abilities: &[action(Cost::Click(3), &[Effect::RezFree], |_| Offer {
                badge: Badge::Verb(Key("Rez")),
                ..Offer::new(Key("Rez for free"))
            })
            .requires(Requirement::UnrezzedCard)],
            ..Definition::EMPTY
        },
    ),
    (
        "net_analytics",
        &Definition {
            triggers: &[
                crate::campaigns::may_draw(Event::TagAvoided),
                crate::campaigns::may_draw(Event::RunnerRemovedTag),
            ],
            reactions: &[
                crate::campaigns::optional_draw_order(Event::TagAvoided),
                crate::campaigns::optional_draw_order(Event::RunnerRemovedTag),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dedicated_response_team",
        &Definition {
            ai: &[Hint::TaggedAfterSuccess(RESPONSE_DAMAGE)],
            timing: Timing {
                smart_rez: Some(|window| window.paid == PaidWindow::ApproachServer),
                ..Timing::DEFAULT
            },
            triggers: &[on(
                Event::SuccessfulRunEnded,
                Effect::Damage(Damage::Meat, RESPONSE_DAMAGE),
            )],
            reactions: &[Reaction::new(Event::SuccessfulRunEnded, |_| None).only_if(|g| g.tagged())],
            ..Definition::EMPTY
        },
    ),
    (
        "hostile_infrastructure",
        &Definition {
            triggers: &[on(
                Event::CorpCardTrashedByRunner,
                Effect::Damage(Damage::Net, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ronald_five",
        &Definition {
            triggers: &[on(
                Event::CorpCardTrashedByRunner,
                Effect::LoseClicks(Side::Runner, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "rex_campaign",
        &crate::campaigns::remove_publicity_campaign::<5>(),
    ),
    (
        "public_support",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::LoadPower(3))),
                on(Event::TurnStarted, Effect::Countdown),
                when(Event::Emptied, |_| {
                    Decision::Apply(|g| g.add_to_score(Side::Corp, 1))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "urban_renewal",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::ChangePower(3))),
                on(Event::TurnStarted, Effect::Countdown),
                on(Event::Emptied, Effect::TrashSelf),
                on(Event::Emptied, Effect::Damage(Damage::Meat, 4)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "city_surveillance",
        &Definition {
            triggers: &[
                crate::combat::Instruction::TagUnlessPaid(crate::combat::TagOffer {
                    credits: 1,
                    tags: 1,
                })
                .on(Event::OpponentTurnStarted),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "breached_dome",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[
                on(Event::Accessed, Effect::Damage(Damage::Meat, 1)),
                on(
                    Event::Accessed,
                    Effect::TrashStack {
                        by: Side::Corp,
                        count: 1,
                    },
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "ghost_branch",
        &Definition {
            advanceable: true,
            timing: Timing::ADVANCED_AMBUSH,
            triggers: &[when(Event::AccessedInstalled, |g| {
                let yes = match u16::try_from(g.advancement) {
                    Ok(tags) => {
                        Branch::impact(Confirmation::Optional, crate::combat::Impact::Tags(tags))
                    }
                    Err(_) => Branch::overflow(Confirmation::Optional, "Tag limit"),
                };
                paid_trigger(Side::Corp, 0, yes)
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "project_junebug",
        &Definition {
            advanceable: true,
            timing: Timing::ADVANCED_AMBUSH,
            triggers: &[crate::combat::Access::Damage {
                credits: 1,
                hit: crate::combat::ScaledDamage::advanced(Damage::Net, 0, 2),
            }
            .on(Event::AccessedInstalled)],
            ..Definition::EMPTY
        },
    ),
    (
        "news_team",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Choose one effect")),
                    yes: Branch::impact(
                        Label::Choice(Key("Take 2 tags")),
                        crate::combat::Impact::Tags(2),
                    ),
                    no: Branch::impact(
                        Label::Choice(crate::ability::Text::Count("{n} agenda point", -1)),
                        crate::combat::Impact::AddToScore(Side::Runner, -1),
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "snare",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[crate::combat::Access::Paid {
                credits: 4,
                steps: &[Effect::TagThenNet { tags: 1, net: 3 }],
            }
            .on(Event::AccessedOutsideArchives)],
            ..Definition::EMPTY
        },
    ),
    (
        "aryabhata_tech",
        &Definition {
            triggers: &[
                on(Event::SuccessfulTrace, Effect::Gain(1)),
                on(
                    Event::SuccessfulTrace,
                    Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "cybernetics_court",
        &Definition {
            modifiers: &[Modifier::MaxHand(4)],
            ..Definition::EMPTY
        },
    ),
    (
        "echo_chamber",
        &Definition {
            abilities: &[action(
                Cost::Click(3),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer::new(Key("Score")),
            )],
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Corp, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "edge_of_world",
        &Definition {
            triggers: &[when(Event::AccessedInstalled, |_| {
                paid_trigger(
                    Side::Corp,
                    3,
                    Branch::immediate(
                        Confirmation::Optional,
                        Immediate::DamagePerProtectingIce(Damage::Core),
                    ),
                )
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "encryption_protocol",
        &Definition {
            modifiers: &[Modifier::InstalledTrashCost(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "false_flag",
        &Definition {
            advanceable: true,
            abilities: &[action(
                Cost::ClickAdvance(7),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer::new(Key("Score")),
            )],
            triggers: &[
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.add_to_score(Side::Corp, 3))
                }),
                when(Event::Accessed, |_| {
                    Decision::Apply(|g| {
                        let count = u16::try_from(g.context().advancement / 2)
                            .map_err(|_| "Too many tags")?;
                        g.tag(count)
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "gene_splicer",
        &Definition {
            advanceable: true,
            abilities: &[action(
                Cost::ClickAdvance(3),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer::new(Key("Score")),
            )],
            triggers: &[
                crate::combat::Instruction::AddToScore(Side::Corp, 1).on(Event::Activated),
                crate::combat::Access::Damage {
                    credits: 0,
                    hit: crate::combat::ScaledDamage::advanced(Damage::Net, 0, 1),
                }
                .on(Event::Accessed),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "haas_arcology_ai",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::AdvanceUnrezzedOnly],
            abilities: &[
                action(Cost::ClickAdvance(1), &[Effect::GainClicks(2)], |_| Offer {
                    cost: Some(Number("Spend {0} advancement counters", 1)),
                    ..Offer::new(Key("Gain 2 clicks"))
                })
                .once(),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mr_stone",
        &Definition {
            triggers: &[on(Event::RunnerTagged, Effect::Damage(Damage::Meat, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "server_diagnostics",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(2)),
                on(Event::IceInstalled, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    ("adonis_campaign", &crate::shared::campaign::<12, 3, 0>()),
    (
        "alix_t4lb07",
        &Definition {
            triggers: &[crate::Trigger::ordered(
                &Reaction::fixed(Event::CorpInstalled),
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[cash_out(
                Cost::ClickAndTrash(1),
                |p| Effect::Gain(p.power.saturating_mul(2)),
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(i32::from(p.power) * 2)
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "bio_ethics_association",
        &Definition {
            timing: Timing {
                threatens_start: Some(|w| w.unprotected_root),
                ..Timing::DEFAULT
            },
            triggers: &[
                crate::combat::Instruction::UnprotectedRoot(Damage::Net, 1).on(Event::TurnStarted)
            ],
            ..Definition::EMPTY
        },
    ),
    ("capital_investors", &earn::<1, 2>()),
    (
        "commercial_bankers_group",
        &Definition {
            ai: &[crate::ai::Hint::UnprotectedStart {
                credits: BANKERS,
                draw: 0,
            }],
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    if g.in_unprotected_root() {
                        g.gain(Side::Corp, BANKERS)?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    ("eve_campaign", &crate::shared::campaign::<16, 2, 0>()),
    (
        "grndl_refinery",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::ClickAndTrash(1),
                |p| Effect::Gain(p.advancement.saturating_mul(4)),
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(i32::from(p.advancement) * 4)
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "cpc_generator",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Income",
                crate::limits::Usage::Source,
            )],
            reactions: &[Reaction::when(Event::RunnerCreditAction, |g| !g.used())],
            triggers: &[when(Event::RunnerCreditAction, |_| {
                Decision::Apply(|g| {
                    g.mark_used()?;
                    g.gain(Side::Corp, 1)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "honeyfarm",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(
                Event::Accessed,
                Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "illegal_arms_factory",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(1)),
                on(Event::TurnStarted, Effect::Draw(1)),
                on(Event::TrashedRezzedByRunner, Effect::BadPublicity(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "jackson_howard",
        &Definition {
            timing: Timing::ARCHIVE_RECOVERY,
            abilities: &[
                action(Cost::Click(1), &[Effect::Draw(2)], |_| Offer {
                    badge: Badge::Verb(Number("Draw {0}", 2)),
                    ..Offer::new(Number("Draw {0} cards", 2))
                })
                .ordered(0)
                .identified(0),
                action(
                    Cost::RemoveSelf,
                    &[Effect::Corp(CorpEffect::Recycle(3))],
                    |_| Offer {
                        badge: Badge::Verb(Key("Shuffle")),
                        ..Offer::new(Number("Shuffle up to {0} from Archives into R&D", 3))
                    },
                )
                .mode("shuffle", 1)
                .keep_pass(PassCoverage::Counters)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    ("launch_campaign", &crate::shared::campaign::<6, 2, 0>()),
    (
        "marked_accounts",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::Take(1))],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            abilities: &[click(&[Effect::Load(3)], |_| Offer {
                stores: Some("credit"),
                ..Offer::new(Number("Place {0}₡", 3))
            })],
            ..Definition::EMPTY
        },
    ),
    ("melange_mining_corp", &earn::<3, 7>()),
    (
        "mental_health_clinic",
        &Definition {
            modifiers: &[Modifier::MaxRunnerHand(1)],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[on(Event::TurnStarted, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "ngo_front",
        &Definition {
            advanceable: true,
            abilities: &[
                action(Cost::TrashAndAdvance(1), &[Effect::Gain(5)], |_| {
                    Offer::new(Number("Gain {0} credits", 5))
                })
                .ordered(0)
                .identified(0),
                action(Cost::TrashAndAdvance(2), &[Effect::Gain(8)], |_| {
                    Offer::new(Number("Gain {0} credits", 8))
                })
                .mode("two-counters", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "pad_campaign",
        &Definition {
            ai: &[Hint::DeferredIncome],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[on(Event::TurnStarted, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "palana_agroplex",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::DrawTogether(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "private_contracts",
        &Definition {
            reactions: &[Reaction::fixed(Event::Rezzed)],
            triggers: &[
                on(Event::Rezzed, Effect::Load(14)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<2>()],
            ..Definition::EMPTY
        },
    ),
    (
        "rashida_jaheem",
        &Definition {
            ai: &[Hint::StartRefill(RASHIDA)],
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::steps(Label::Answer, RASHIDA),
                    no: Branch::pass(Label::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reality_threedee",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::BadPublicity(1)),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| {
                        g.gain(Side::Corp, if g.context().stats.tagged { 2 } else { 1 })
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reversed_accounts",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::ClickAndTrash(1),
                |p| {
                    Effect::Corp(CorpEffect::LoseRunnerCredits(
                        p.advancement.saturating_mul(4),
                    ))
                },
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(crate::ability::Text::Credits(
                        "Runner loses {credits}",
                        p.runner_credits.min(p.advancement.saturating_mul(4)),
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ronin",
        &Definition {
            advanceable: true,
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[Effect::Damage(Damage::Net, 3)],
                |_| Offer {
                    badge: Badge::Verb(Key("Net damage")),
                    ..Offer::new(Number("Deal {0} net damage", 3))
                },
            )
            .requires(Requirement::Advancement(4))],
            ..Definition::EMPTY
        },
    ),
    (
        "shock",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(Event::Accessed, Effect::Damage(Damage::Net, 1))],
            ..Definition::EMPTY
        },
    ),
    ("thomas_haas", &advancement_bank::<2>()),
    (
        "turtlebacks",
        &Definition {
            triggers: &[on(Event::RemoteCreated, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
];
