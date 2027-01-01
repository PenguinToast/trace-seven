use crate::ability::Text;
use crate::behavior::Damage;
use crate::behavior::Immediate;
use crate::behavior::{Decision, RevealBy, when};
use crate::bonuses::{Bonuses, Changes, Spend, TrashReason};
use crate::limits::{TurnLimit, Usage};
use crate::prevention::{Cost as PreventionCost, Offer as Prevention, TrashPart};
use crate::selection::trade::{Area, Payment, Trade};
use crate::selection::{RunnerPile, SelectedCard, StorageArea, StorageChoice, StorageStep};
use crate::shared::prelude::*;

const fn trash_if_tagged(event: Event) -> crate::Trigger {
    crate::Trigger::if_tagged(event, |g| g.trash_source())
}

fn release_equipment(card: &mut dyn SelectedCard) -> crate::behavior::Result {
    if card.can_install_free() {
        card.install_free()
    } else {
        card.trash()
    }
}

const WORKSHOP_HOST: Effect = Effect::RunnerPile(RunnerPile::Storage(StorageStep::Host));
const WORKSHOP_SPEND: Effect = Effect::RunnerPile(RunnerPile::Storage(StorageStep::SpendPower));

pub(crate) const fn gang_member<const N: u8>() -> Definition {
    Definition {
        triggers: const {
            &[
                on(
                    Event::Installed,
                    Effect::RunnerPile(crate::selection::RunnerPile::CorpDerez),
                ),
                on(
                    Event::Uninstalled,
                    Effect::RunnerPile(crate::selection::RunnerPile::CorpRez),
                ),
            ]
        },
        abilities: const {
            &[action(Cost::TrashAndPay(0), &[Effect::Draw(N)], |_| {
                Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(if N == 1 {
                        Key("Draw 1 card")
                    } else {
                        Number("Draw {0} cards", i32::from(N))
                    })
                }
            })]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn report<const N: u8>() -> Definition {
    Definition {
        triggers: const {
            &[
                crate::on_print(Event::DiscardedOperation, |id| {
                    let printed = id.card();
                    (printed.has_subtype("gray ops") || printed.has_subtype("black ops"))
                        .then_some(Effect::Resolve(Event::ReportOperation))
                }),
                when(Event::ReportOperation, |_| {
                    use crate::behavior::{Branch, Choice, Label, Prompt};
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Source,
                        yes: Branch::steps(
                            Label::AnswerWith(Text::Join(
                                &Number("{0} bad publicity", 1),
                                &Key("Take 1 tag"),
                            )),
                            &[Effect::BadPublicity(1), Effect::Tag(1)],
                        ),
                        no: Branch::pass(Label::Answer),
                    })
                }),
            ]
        },
        abilities: const {
            &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::DrawForBadPublicity(N))],
                |c| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number(
                        "Draw {0} cards",
                        i32::from(c.bad_pub) * i32::from(N),
                    ))
                },
            )]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn power_arena<const RATE: u8>() -> Definition {
    const {
        Definition {
            modifiers: const {
                &[Modifier::BuyPower {
                    per_credit: RATE,
                    prefer_draw: false,
                }]
            },
            triggers: const { &[on(Event::Installed, Effect::TrashIfNoPower)] },
            abilities: const {
                &[action(
                    Cost::Power(1),
                    &[Effect::TrashIfNoPower, Effect::RevealAndOfferBottom],
                    |_| Offer {
                        badge: Badge::Hidden,
                        cost: Some(Text::Count("{n} power counter", 1)),
                        ..Offer::new(Key("Top of stack"))
                    },
                )]
            },
            ..Definition::EMPTY
        }
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "salvaged_vanadis_armory",
        &Definition {
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Resolve(Event::Activated)],
                |c| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Trash {0} from R&D", i32::from(c.damage_points)))
                },
            )
            .requires(Requirement::AfterDamage)],
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| g.trash_top(Side::Corp, Side::Corp, g.damage_taken()))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "counter_surveillance",
        &Definition {
            run_notes: crate::RunNotes {
                server_menu: true,
                deferred_target: true,
                instead: Some(crate::selection::Instead::PayForTagAccess),
                ..crate::RunNotes::CHOOSE
            },
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[Effect::StartRun(Run::ANY)],
                |_| Offer {
                    quick: Some(Quick::Trash),
                    badge: Badge::Verb(Key("Run")),
                    ..Offer::new(Key("Make a run"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "charlatan",
        &Definition {
            run_notes: crate::RunNotes {
                deferred_target: true,
                ..crate::RunNotes::CHOOSE
            },
            ai: &[crate::ai::Hint::Optional(crate::ai::Optional::PayToBypass)],
            abilities: &[action(
                Cost::Click(2),
                &[Effect::StartRun(Run::ANY)],
                |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Make a run"))
                },
            )],
            reactions: &[Reaction::when(Event::ApproachRezzedIce, |g| {
                g.own_run() && g.unused_in_run()
            })],
            triggers: &[when(Event::ApproachRezzedIce, |g| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                let Some((_, id)) = g.encountered else {
                    return Decision::Done;
                };
                let Some(cost) = g.approach_bypass_cost else {
                    return Decision::Apply(|g| {
                        g.queue(&[Effect::Runner(RunnerEffect::ApproachBypass(false))])
                    });
                };
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Card("{0}", id)),
                    yes: Branch::steps(
                        Label::AnswerEffect(Key("Bypass")),
                        &[Effect::Runner(RunnerEffect::ApproachBypass(true))],
                    )
                    .paying_ability(cost),
                    no: Branch::steps(
                        Label::Answer,
                        &[Effect::Runner(RunnerEffect::ApproachBypass(false))],
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "dj_fenris",
        &Definition {
            modifiers: &[Modifier::HostsIdentity],
            triggers: &[when(Event::Installed, |_| Decision::Identity {
                prompt: "Identity",
                sort: true,
                eligible: |current, guest| {
                    guest.card().has_subtype("g mod")
                        && guest.card().faction != current.card().faction
                },
                then: |g, guest| match guest {
                    Some(id) => g.queue(&[Effect::Runner(RunnerEffect::HostIdentity(id))]),
                    None => Ok(()),
                },
            })],
            ..Definition::EMPTY
        },
    ),
    ("angel_arena", &power_arena::<1>()),
    (
        "bug_out_bag",
        &Definition {
            modifiers: &[Modifier::BuyPower {
                per_credit: 1,
                prefer_draw: true,
            }],
            reactions: &[Reaction::when(Event::DiscardEnded, |g| g.grip_size() == 0)],
            triggers: &[
                on(Event::DiscardEnded, Effect::DrawPerPower),
                on(Event::DiscardEnded, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "salsette_slums",
        &Definition {
            modifiers: &[Modifier::RemoveForTrashPrice],
            ..Definition::EMPTY
        },
    ),
    (
        "liberated_chela",
        &Definition {
            after_forfeit: |outcome| match outcome.request.actor() {
                Side::Runner => outcome
                    .complete()
                    .then_some(Effect::Forfeit(crate::Forfeit::Optional(Side::Corp))),
                Side::Corp if outcome.complete() => Some(Effect::RemoveFromRig),
                Side::Corp => Some(Effect::Resolve(Event::Activated)),
            },
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| {
                    if g.in_rig() {
                        g.add_to_score(Side::Runner, 2)?;
                    }
                    Ok(())
                })
            })],
            abilities: &[action(
                Cost::Click(5),
                &[Effect::Forfeit(crate::Forfeit::Committed(Side::Runner))],
                |_| Offer {
                    cost: Some(Key("Forfeit an agenda")),
                    badge: Badge::Hidden,
                    ..Offer::new(Key("2 agenda points"))
                },
            )
            .requires(Requirement::RunnerScoredCard)],
            ..Definition::EMPTY
        },
    ),
    (
        "pad_tap",
        &Definition {
            triggers: &[when(Event::FirstCorpIncome, |_| {
                Decision::runner_offer(
                    Number("Gain {0} credits", 1),
                    crate::behavior::Branch::immediate(
                        crate::behavior::Label::Answer,
                        Immediate::Gain(Side::Runner, 1),
                    ),
                )
            })],
            abilities: &[
                action(Cost::ClickAndPay(3), &[Effect::TrashSelf], |_| Offer {
                    cost: Some(Number("Pay {0}₡", 3)),
                    ..Offer::new(Key("Trash this card"))
                })
                .usable_by(crate::ability::Activator::Corp),
            ],
            ..Definition::EMPTY
        },
    ),
    ("muertos_gang_member", &gang_member::<1>()),
    (
        "councilman",
        &Definition {
            triggers: &[crate::on_subject(Event::RootRezzed, Effect::OfferDerezLock)],
            ..Definition::EMPTY
        },
    ),
    (
        "no_one_home",
        &Definition {
            reactions: &[
                Reaction::when(Event::BeforeTag, |g| g.first_of_tag_or_net()),
                Reaction::when(Event::BeforeNetDamage, |g| g.first_of_tag_or_net()),
            ],
            triggers: &[
                on(
                    Event::BeforeTag,
                    Effect::Interrupt(crate::selection::Interrupt::TrashForTrace),
                ),
                on(
                    Event::BeforeNetDamage,
                    Effect::Interrupt(crate::selection::Interrupt::TrashForTrace),
                ),
            ],
            trace: Some(&crate::trace::Trace {
                failure: &[Effect::Interrupt(
                    crate::selection::Interrupt::PreventThreat,
                )],
                ..crate::trace::Trace::new(0, Key("Prevent"), &[])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "street_magic",
        &Definition {
            modifiers: &[Modifier::ChooseFiringOrder],
            ..Definition::EMPTY
        },
    ),
    (
        "london_library",
        &Definition {
            program_host: Some(crate::selection::ProgramHost {
                ordinary: false,
                accepts: |id| !id.card().has_subtype("virus"),
                ..crate::selection::ProgramHost::ANY
            }),
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::InstallOnSource)], |_| {
                    Offer {
                        label: Label::Brief,
                        ..Offer::new(Key("Choose a card to install"))
                    }
                })
                .mode("install-grip", 0)
                .identified(0),
                click(&[Effect::Runner(RunnerEffect::ReturnFromSource)], |_| {
                    Offer {
                        label: Label::Brief,
                        ..Offer::new(Key("Return a card to the grip"))
                    }
                })
                .mode("return", 1)
                .identified(1),
            ],
            triggers: &[on(
                Event::DiscardEnded,
                Effect::Runner(RunnerEffect::TrashHostedPrograms),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "street_peddler",
        &Definition {
            storage: Some(crate::selection::Storage {
                limit: 3,
                faceup: Some(false),
                ..crate::selection::Storage::RUNNER
            }),
            triggers: &[on(
                Event::Installed,
                Effect::Runner(RunnerEffect::HostStack { count: 3 }),
            )],
            abilities: &[crate::ability::Ability::install_from_host(1, |_| Offer {
                badge: Badge::Hidden,
                ..Offer::new(Key("Install"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "personal_workshop",
        &Definition {
            storage: Some(crate::selection::Storage {
                choices: &[
                    StorageChoice {
                        resolve: |card| {
                            card.host()?;
                            let cost = card.print().card().cost.unwrap_or(0);
                            if cost > 0 {
                                card.add_power(cost)
                            } else {
                                release_equipment(card)
                            }
                        },
                        ..StorageChoice::host(Key("Host"))
                    },
                    StorageChoice {
                        step: StorageStep::SpendPower,
                        repeat: None,
                        hint: None,
                        purpose: crate::selection::PickPurpose::Unspecified,
                        focus: true,
                        area: StorageArea::Held,
                        prompt: Number("Spend {0} power counter", 1),
                        accept: |_, power| power > 0,
                        resolve: |card| {
                            if card.spend_power(1)? == 0 {
                                release_equipment(card)
                            } else {
                                Ok(())
                            }
                        },
                    },
                ],
                ..crate::selection::Storage::EQUIPMENT
            }),
            triggers: &[on(Event::TurnStarted, WORKSHOP_SPEND)],
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.held_count() > 0)],
            abilities: &[
                click(&[WORKSHOP_HOST], |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(Key("Host"))
                })
                .mode("host", 0)
                .identified(0),
                action(Cost::Pay(1), &[WORKSHOP_SPEND], |_| Offer {
                    cost: Some(Number("{0}₡", 1)),
                    badge: Badge::Hidden,
                    quote_credits: false,
                    ..Offer::new(Number("Spend {0} power counter", 1))
                })
                .mode("remove-power", 1)
                .requires(Requirement::HostedPile)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_supplier",
        &Definition {
            storage: Some(crate::selection::Storage {
                choices: &[StorageChoice::host(Key("Choose a card to host"))],
                accepts: |_, child| {
                    matches!(
                        child.card().kind,
                        trace7_catalog::Kind::Hardware | trace7_catalog::Kind::Resource
                    )
                },
                ..crate::selection::Storage::RUNNER
            }),
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::OfferHeldInstall(2)),
            )],
            abilities: &[click(
                &[Effect::RunnerPile(RunnerPile::Storage(StorageStep::Host))],
                |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Verb(Key("Host")),
                    ..Offer::new(Key("Choose a card to host"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "crypt",
        &Definition {
            triggers: &[on(Event::SuccessfulArchives, Effect::OptionalVirus(1))],
            abilities: &[action(
                Cost::ClickVirus(3),
                &[
                    Effect::TrashSourceAsCost,
                    Effect::Runner(RunnerEffect::SearchStack(
                        crate::selection::StackChoice::Program {
                            virus: true,
                            discount: 0,
                        },
                    )),
                ],
                |_| Offer {
                    cost: Some(Text::Join(
                        &Key("Trash this card"),
                        &Text::Count("{n} virus counters", 3),
                    )),
                    badge: Badge::Hidden,
                    quick: Some(Quick::TrashAndCounter),
                    ..Offer::new(Key("Install"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reclaim",
        &Definition {
            heap_install: Some(&crate::ability::HeapInstall {
                accepts: |p| {
                    matches!(
                        p.card().kind,
                        trace7_catalog::Kind::Program | trace7_catalog::Kind::Hardware
                    ) || (p.card().kind == trace7_catalog::Kind::Resource
                        && p.card().has_subtype("virtual"))
                },
                discount: 0,
                prompt: "Choose a card to install",
                trade_hint: None,
            }),
            trade: Some(&Trade {
                payment: Payment::TrashBothAsCost,
                optional: false,
                purpose: crate::selection::PickPurpose::Unspecified,
                ..Trade::trash(
                    Area::Grip,
                    "Trash a card from the grip",
                    &[Effect::Runner(RunnerEffect::InstallProgramFromHeap)],
                )
            }),
            abilities: &[click(&[Effect::RunnerPile(RunnerPile::Trade)], |_| Offer {
                cost: Some(Text::Join(
                    &Key("Trash this card"),
                    &Key("Trash a card from the grip"),
                )),
                quick: Some(Quick::TrashAndGrip),
                ..Offer::new(Key("Install"))
            })
            .requires(Requirement::Grip)],
            ..Definition::EMPTY
        },
    ),
    (
        "rosetta_2_0",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Runner,
                timing: crate::selection::BoardTiming::Any,
                filter: |p| {
                    p.faceup
                        && p.print
                            .is_some_and(|id| id.card().kind == trace7_catalog::Kind::Program)
                },
                action: crate::selection::BoardAction::RemoveForNonVirus,
                prompt: "Remove from game",
                unavailable: "No eligible installed card",
            }),
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::BoardTarget)], |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Verb(Key("Install")),
                    cost: Some(Key("Remove an installed program from the game")),
                    quick: Some(Quick::RemoveProgram),
                    ..Offer::new(Key("Install a program"))
                })
                .requires(Requirement::BoardTarget),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "assimilator",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Runner,
                filter: |p| !p.faceup,
                timing: crate::selection::BoardTiming::Any,
                action: crate::selection::BoardAction::TurnFaceup,
                prompt: "Turn faceup",
                unavailable: "No eligible card",
            }),
            abilities: &[action(
                Cost::Click(2),
                &[Effect::Runner(RunnerEffect::BoardTarget)],
                |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Turn faceup"))
                },
            )
            .requires(Requirement::BoardTarget)],
            ..Definition::EMPTY
        },
    ),
    (
        "hunting_grounds",
        &Definition {
            reactions: &[Reaction::when(Event::BeforeEncounterAbility, |g| !g.used())],
            triggers: &[when(Event::BeforeEncounterAbility, |_| {
                Decision::runner_offer(
                    Key("Prevent encounter ability?"),
                    crate::behavior::Branch::before(
                        crate::behavior::Label::Answer,
                        Immediate::MarkUsed,
                        &[Effect::CancelEncounterAbility],
                    ),
                )
            })],
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::InstallStackFacedown(3)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Install facedown"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "kasi_string",
        &Definition {
            triggers: &[
                on(
                    Event::FirstRemoteBreachEndedWithoutSteal,
                    Effect::OptionalPower(1),
                ),
                when(Event::PowerAdded, |_| {
                    Decision::Apply(|g| {
                        if g.count(crate::behavior::Count::SourcePower) >= 4 {
                            g.add_to_score(Side::Runner, 1)?;
                        }
                        Ok(())
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "jackpot",
        &Definition {
            triggers: &[
                when(Event::TurnStarted, |_| {
                    Decision::runner_offer(
                        Text::Nested("+{0}", "{0}₡", Some(1)),
                        crate::behavior::Branch::steps(
                            crate::behavior::Label::Answer,
                            &[Effect::Load(1)],
                        ),
                    )
                }),
                on(Event::Stolen, Effect::ClaimAndTrash),
                on(Event::AddedToRunnerScore, Effect::ClaimAndTrash),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "crowdfunding",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Load(3)),
                on(Event::TurnStarted, Effect::Take(1)),
                on(Event::Emptied, Effect::TrashSelf),
                on(Event::Emptied, Effect::Draw(1)),
                when(Event::ThreeSuccessesFromHeap, |_| {
                    Decision::runner_offer(
                        Text::Source("Install {0}?"),
                        crate::behavior::Branch::steps(
                            crate::behavior::Label::Answer,
                            &[Effect::Runner(RunnerEffect::InstallFromHeapFree)],
                        ),
                    )
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    ("tallie_perrault", &report::<1>()),
    (
        "district_99",
        &Definition {
            triggers: &[on(Event::FirstEquipmentTrashed, Effect::OptionalPower(1))],
            abilities: &[action(
                Cost::ClickPower(3),
                &[Effect::RunnerPile(
                    crate::selection::RunnerPile::RecoverFaction,
                )],
                |_| Offer {
                    quick: Some(Quick::Spend),
                    ..Offer::new(Key("Grip"))
                },
            )
            .requires(Requirement::RecoverFaction)],
            ..Definition::EMPTY
        },
    ),
    (
        "same_old_thing",
        &Definition {
            abilities: &[action(
                Cost::ClickAndTrash(2),
                &[Effect::RunnerPile(
                    crate::selection::RunnerPile::ReplayEvent { free: false },
                )],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Play an event from the heap"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "the_shadow_net",
        &Definition {
            abilities: &[click(
                &[Effect::RunnerPile(
                    crate::selection::RunnerPile::ReplayEvent { free: true },
                )],
                |_| Offer {
                    badge: Badge::Verb(Key("Play")),
                    quick: Some(Quick::Forfeit),
                    ..Offer::new(Key("Play an event"))
                },
            )
            .requires(Requirement::ForfeitToReplay)
            .pay_extra(&crate::ability::ExtraCost {
                effects: &[Effect::Forfeit(crate::Forfeit::Cost(Side::Runner))],
                label: Key("Forfeit an agenda"),
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "always_be_running",
        &Definition {
            modifiers: &[Modifier::FirstActionRun],
            abilities: &[encounter(
                Cost::Click(2),
                Encounter::Break {
                    count: 1,
                    repeatable: false,
                    host_only: false,
                },
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Break 1"))
                },
            )
            .once()],
            ..Definition::EMPTY
        },
    ),
    (
        "chatterjee_university",
        &Definition {
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::Power(1))], |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(Key("+1 power"))
                })
                .mode("power", 0)
                .identified(0),
                click(
                    &[Effect::Runner(RunnerEffect::DiscountInstall {
                        cards: crate::selection::GripInstall::ProgramsOnPower,
                        amount: 0,
                        review_target: false,
                    })],
                    |_| Offer {
                        label: Label::Brief,
                        ..Offer::new(Key("Install a program from your grip"))
                    },
                )
                .requires(Requirement::GripInstall(
                    crate::selection::GripInstall::ProgramsOnPower,
                    0,
                ))
                .mode("install", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "jak_sinclair",
        &Definition {
            modifiers: &[Modifier::LinkDiscount(1)],
            triggers: &[
                crate::Trigger::optional(Event::TurnStarted, || {
                    crate::behavior::Choice::runner_steps(
                        Key("Run without using programs?"),
                        &[Effect::StartRun(crate::Run::ANY)],
                    )
                }),
                on(Event::OwnRunStarted, Effect::DisablePrograms),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "neutralize_all_threats",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Hq, 1)],
            triggers: &[on(
                Event::FirstTrashableAccess,
                Effect::Runner(RunnerEffect::RequireTrash),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "aeneas_informant",
        &Definition {
            triggers: &[when(Event::LeftTrashableCard, |_| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::AccessedCard,
                    yes: Branch::steps(
                        Label::ConfirmCost {
                            cost: Key("Reveal"),
                            effect: Number("Gain {0}₡", 1),
                        },
                        &[Effect::Runner(RunnerEffect::RevealAccess), Effect::Gain(1)],
                    ),
                    no: Branch::pass(Label::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "eden_shard",
        &Definition {
            alternative_breach: Some(crate::AlternativeBreach::Install(crate::Central::Rd)),
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::DrawFor(Side::Corp, 2)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Corp draws {0} cards", 2))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "utopia_shard",
        &Definition {
            alternative_breach: Some(crate::AlternativeBreach::Install(crate::Central::Hq)),
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::TrashRandomHq {
                    by: Side::Corp,
                    count: 2,
                }],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Trash from HQ"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "hades_shard",
        &Definition {
            alternative_breach: Some(crate::AlternativeBreach::Install(crate::Central::Archives)),
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Breach {
                    server: crate::Central::Archives,
                    skip_root: true,
                }],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Breach Archives"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "security_testing",
        &Definition {
            alternative_breach: Some(crate::AlternativeBreach::GainFirstChosen(2)),
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::ChooseBreachServer),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "patron",
        &Definition {
            alternative_breach: Some(crate::AlternativeBreach::DrawFirstChosen(2)),
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::ChooseBreachServer),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "bank_job",
        &Definition {
            alternative_breach: Some(crate::AlternativeBreach::Payout),
            triggers: &[
                crate::shared::fixed_install(Effect::Load(8)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dr_lovegood",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Runner,
                filter: |_| true,
                action: crate::selection::BoardAction::Blank,
                timing: crate::selection::BoardTiming::Any,
                prompt: "Blank a card this turn",
                unavailable: "No eligible installed card",
            }),
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::BoardTarget),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "maxwell_james",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Corp,
                filter: |p| p.ice && p.remote && p.rezzed,
                action: crate::selection::BoardAction::TrashToDerez,
                timing: crate::selection::BoardTiming::Response("hq"),
                prompt: "Derez",
                unavailable: "Requires a successful run on HQ this turn.",
            }),
            modifiers: &[Modifier::Link(1)],
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::BoardTarget)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Derez"))
                },
            )
            .requires(Requirement::BoardTarget)],
            ..Definition::EMPTY
        },
    ),
    (
        "political_operative",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Corp,
                filter: |p| p.rezzed,
                action: crate::selection::BoardAction::BuyTrash,
                timing: crate::selection::BoardTiming::Any,
                prompt: "Trash",
                unavailable: "No eligible installed card",
            }),
            requires: &[Condition::SuccessfulHq],
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::BoardTarget)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Pay to trash a rezzed card"))
                },
            )
            .requires(Requirement::BoardTarget)],
            ..Definition::EMPTY
        },
    ),
    (
        "rolodex",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::OrderStack(5)),
                on(
                    Event::TrashedFromRig,
                    Effect::TrashStack {
                        by: Side::Runner,
                        count: 3,
                    },
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "oracle_may",
        &Definition {
            abilities: &[click(&[Effect::Resolve(Event::Activated)], |_| Offer {
                label: Label::Brief,
                badge: Badge::Verb(Key("Type")),
                ..Offer::new(Key("Choose a card type"))
            })
            .once()],
            triggers: &[when(Event::Activated, |_| Decision::CardType {
                kinds: crate::selection::CARD_TYPES,
                prompt: Some("Choose a card type"),
                then: crate::behavior::Answer::Apply(|g, prediction| {
                    g.announce_type(prediction);
                    let Some((uid, print)) = g.reveal_top(Side::Runner, RevealBy::Card) else {
                        return Ok(());
                    };
                    if print.card().kind == prediction {
                        g.queue(&[Effect::Draw(1), Effect::Gain(2)])
                    } else {
                        g.trash(uid)
                    }
                }),
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "blockade_runner",
        &Definition {
            abilities: &[action(
                Cost::Click(2),
                &[
                    Effect::Draw(3),
                    Effect::RunnerPile(crate::selection::RunnerPile::ShuffleFromGrip),
                ],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Text::Join(&Number("Draw {0} cards", 3), &Key("Shuffle")))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "mr_li",
        &Definition {
            abilities: &[click(&[Effect::DrawThenBottom(2)], |_| Offer {
                label: Label::Brief,
                badge: Badge::Verb(Number("Draw {0}", 2)),
                ..Offer::new(Text::Join(
                    &Key("Draw 2 cards"),
                    &Key("Return to stack bottom"),
                ))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "levy_advanced_research_lab",
        &Definition {
            abilities: &[click(&[Effect::RevealPrograms(4)], |_| Offer {
                label: Label::Brief,
                ..Offer::new(Key("Reveal"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "officer_frank",
        &Definition {
            abilities: &[action(
                Cost::TrashAndPay(1),
                &[Effect::TrashRandomHq {
                    by: Side::Corp,
                    count: 2,
                }],
                |_| Offer {
                    badge: Badge::Hidden,
                    cost: Some(Text::Join(&Number("Pay {0}₡", 1), &Key("Trash this card"))),
                    ..Offer::new(Number("Trash {0} from HQ", 2))
                },
            )
            .requires(Requirement::SufferedMeat)],
            ..Definition::EMPTY
        },
    ),
    (
        "clan_vengeance",
        &Definition {
            triggers: &[on(
                Event::DamageSuffered,
                Effect::Runner(RunnerEffect::Power(1)),
            )],
            abilities: &[crate::ability::cash_out(
                Cost::TrashAndPay(0),
                |c| Effect::TrashRandomHq {
                    by: Side::Runner,
                    count: c.power as u16,
                },
                |c| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Trash {0} from HQ", c.power.into()))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sacrificial_clone",
        &Definition {
            prevention: Some(|f| {
                Some(
                    Prevention::confirm(f.remaining, PreventionCost::Trash).then(|_| {
                        Ok(Some(crate::prevention::Consequence::new(
                            Text::Key(
                                "Lose your grip, hardware, non-virtual resources, credits and tags",
                            ),
                            &[
                                Effect::Resolve(Event::Activated),
                                Effect::LoseAllCredits,
                                Effect::RemoveAllTags,
                            ],
                        )))
                    }),
                )
            }),
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| {
                    g.trash_runner_cards(true, |id| {
                        let card = id.card();
                        card.kind == trace7_catalog::Kind::Hardware
                            || card.kind == trace7_catalog::Kind::Resource
                                && !card.has_subtype("virtual")
                    })
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "guru_davinder",
        &Definition {
            modifiers: &[Modifier::PreventNetDamageCosts],
            prevention: Some(|f| {
                matches!(f.kind, Damage::Net | Damage::Meat).then_some(Prevention::confirm(
                    f.remaining,
                    PreventionCost::PayToKeep(4),
                ))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "new_angeles_city_hall",
        &Definition {
            reactions: &[Reaction::optional(Event::BeforeTag, |g| {
                g.incoming_tags() > 0
            })],
            triggers: &[
                on(
                    Event::BeforeTag,
                    Effect::ChooseTags(crate::selection::TagOffer::PayToAvoid(2)),
                ),
                on(Event::Stolen, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "tyson_observatory",
        &Definition {
            abilities: &[action(
                Cost::Click(2),
                &[Effect::Runner(RunnerEffect::SearchStack(
                    crate::selection::StackChoice::Hardware,
                ))],
                |_| Offer {
                    badge: Badge::Hidden,
                    label: Label::Brief,
                    ..Offer::new(Text::Nested(
                        "Search your stack for a {0}",
                        "Hardware",
                        None,
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "artist_colony",
        &Definition {
            abilities: &[action(
                Cost::Pay(0),
                &[
                    Effect::Forfeit(crate::Forfeit::Cost(Side::Runner)),
                    Effect::Runner(RunnerEffect::SearchStack(
                        crate::selection::StackChoice::Install,
                    )),
                ],
                |_| Offer {
                    cost: Some(Key("Forfeit an agenda")),
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Install from the stack"))
                },
            )
            .requires(Requirement::RunnerScoredCard)],
            ..Definition::EMPTY
        },
    ),
    (
        "paige_piper",
        &Definition {
            triggers: &[crate::on_print(Event::FirstRunnerInstall, |id| {
                Some(Effect::Runner(RunnerEffect::SearchStack(
                    crate::selection::StackChoice::MillCopies(id),
                )))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "bazaar",
        &Definition {
            triggers: &[crate::on_print(Event::GripHardwareInstalled, |id| {
                Some(Effect::Runner(RunnerEffect::DiscountInstall {
                    cards: crate::selection::GripInstall::Copy(id),
                    amount: 0,
                    review_target: false,
                }))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "rogue_trading",
        &Definition {
            triggers: &[on(Event::Installed, Effect::Load(18))],
            abilities: &[action(
                Cost::Click(2),
                &[
                    Effect::Take(6),
                    Effect::Tag(1),
                    Effect::Runner(RunnerEffect::TrashIfEmpty),
                ],
                |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Hidden,
                    ..Offer::new(Text::Join(
                        &Number("Take {0} credits", 6),
                        &Key("Take 1 tag"),
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "raymond_flint",
        &Definition {
            triggers: &[on(
                Event::BadPublicity,
                Effect::Breach {
                    server: crate::Central::Hq,
                    skip_root: true,
                },
            )],
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::RunnerPile(crate::selection::RunnerPile::Expose)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Expose"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "globalsec_security_clearance",
        &Definition {
            requires: &[Condition::MinimumLink(2, "Requires 2 link")],
            reactions: &[Reaction::optional(Event::TurnStarted, |g| {
                g.runner_clicks() > 0
            })],
            triggers: &[when(Event::TurnStarted, |g| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                if !g.available {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::steps(
                        Label::AnswerTerms {
                            effect: &Key("Look at the top card of R&D"),
                            cost: &Key("Lose 1 click"),
                        },
                        &[
                            Effect::LoseClicks(Side::Runner, 1),
                            Effect::LookTop {
                                public_count: false,
                                revealed: false,
                                pile: Side::Corp,
                                count: 1,
                            },
                        ],
                    ),
                    no: Branch::pass(Label::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "woman_in_the_red_dress",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::RevealRd(1)),
                when(Event::TurnStarted, |g| {
                    use crate::behavior::{Branch, Choice, Label, Prompt};
                    if g.rd_size == 0 {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Number("Draw {0} card", 1)),
                        yes: Branch::steps(Label::Answer, &[Effect::DrawFor(Side::Corp, 1)]),
                        no: Branch::pass(Label::Answer),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "enhanced_vision",
        &Definition {
            triggers: &[on(Event::GeneticsSuccess, Effect::RevealRandomHq)],
            ..Definition::EMPTY
        },
    ),
    (
        "find_the_truth",
        &Definition {
            triggers: &[
                crate::on_subject(Event::RunnerCardDrawn, Effect::RevealInGrip),
                crate::Trigger::optional(Event::FirstSuccessfulRun, || {
                    use crate::behavior::{Branch, Choice, Label, Prompt};
                    Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Look at the top card of R&D?")),
                        yes: Branch::steps(
                            Label::Answer,
                            &[Effect::LookTop {
                                public_count: false,
                                revealed: false,
                                pile: Side::Corp,
                                count: 1,
                            }],
                        ),
                        no: Branch::steps(Label::Answer, &[]),
                    }
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "off_campus_apartment",
        &Definition {
            program_host: Some(crate::selection::ProgramHost {
                kind: trace7_catalog::Kind::Resource,
                accepts: |p| p.card().has_subtype("connection"),
                ..crate::selection::ProgramHost::ANY
            }),
            triggers: &[on(Event::HostedCardInstalled, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "sacrificial_construct",
        &Definition {
            modifiers: &[Modifier::ProtectEquipment],
            ..Definition::EMPTY
        },
    ),
    (
        "fall_guy",
        &Definition {
            modifiers: &[Modifier::ProtectOtherResources],
            abilities: &[action(Cost::TrashAndPay(0), &[Effect::Gain(2)], |_| {
                Offer {
                    badge: Badge::Hidden,
                    credit_gain: true,
                    ..Offer::new(Number("Gain {0}₡", 2))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "dummy_box",
        &Definition {
            modifiers: &[Modifier::ProtectFromGrip],
            ..Definition::EMPTY
        },
    ),
    (
        "motivation",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Top of stack")),
                    yes: Branch::steps(
                        Label::Answer,
                        &[Effect::LookTop {
                            public_count: false,
                            revealed: false,
                            pile: Side::Runner,
                            count: 1,
                        }],
                    ),
                    no: Branch::pass(Label::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "psych_mike",
        &Definition {
            triggers: &[when(Event::FirstRdAccessEnded, |g| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Number("Gain {0} credits", i32::from(g.rd_accessed))),
                    yes: Branch::resolved_steps(Label::Answer, [Effect::Gain(g.rd_accessed)]),
                    no: Branch::steps(Label::Answer, &[]),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "gang_sign",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Breach {
                    server: crate::Central::Hq,
                    skip_root: true,
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "film_critic",
        &Definition {
            storage: Some(crate::selection::Storage {
                limit: 1,
                accepts: |_, child| child.card().kind == trace7_catalog::Kind::Agenda,
                ..crate::selection::Storage::CORP
            }),
            decline_archives: true,
            triggers: &[crate::on_subject(Event::AgendaAccessed, |target| {
                Effect::OfferAgendaHost { target }
            })],
            abilities: &[action(Cost::Click(2), &[Effect::CollectHostedAgenda], |_| {
                Offer::new(Key("Add to score area"))
            })
            .requires(Requirement::HostedAgenda)],
            ..Definition::EMPTY
        },
    ),
    (
        "adjusted_chronotype",
        &Definition {
            modifiers: &[Modifier::RefundLostClicks(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "order_of_sol",
        &Definition {
            modifiers: &[Modifier::PoolEmptyReward(1)],
            reactions: &[
                Reaction::when(Event::TurnStarted, |g| {
                    g.runner_credits() == 0 && !g.rewarded_empty_pool()
                }),
                Reaction::when(Event::OpponentTurnStarted, |g| {
                    g.runner_credits() == 0 && !g.rewarded_empty_pool()
                }),
            ],
            triggers: &[
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::RewardEmptyPool(1)),
                ),
                on(
                    Event::OpponentTurnStarted,
                    Effect::Runner(RunnerEffect::RewardEmptyPool(1)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dadiana_chacon",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted).only_if(|g| g.runner_credits() < 6)],
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(1)),
                when(Event::Installed, |g| {
                    if g.stats.runner_credits == 0 {
                        Decision::Apply(|g| {
                            g.queue(&[Effect::TrashSelf, Effect::Damage(Damage::Meat, 3)])
                        })
                    } else {
                        Decision::Done
                    }
                }),
                on(Event::RunnerPoolEmptied, Effect::TrashSelf),
                on(Event::RunnerPoolEmptied, Effect::Damage(Damage::Meat, 3)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "jarogniew_mercs",
        &Definition {
            modifiers: &[Modifier::LastResourceOnly],
            triggers: &[
                on(Event::Installed, Effect::Tag(1)),
                when(Event::Installed, |g| {
                    if g.available {
                        Decision::Apply(|g| {
                            g.queue(&[Effect::Runner(RunnerEffect::Power(
                                crate::tag_amount(g.context().stats.effective_tags)
                                    .saturating_add(3),
                            ))])
                        })
                    } else {
                        Decision::Done
                    }
                }),
            ],
            prevention: Some(|f| {
                (f.kind == Damage::Meat && f.power > 0)
                    .then_some(Prevention::depleting_power(f.power))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "the_source",
        &Definition {
            modifiers: &[Modifier::AgendaRequirement(1), Modifier::StealTax(3)],
            triggers: &[
                on(Event::Scored, Effect::TrashSelf),
                on(Event::Stolen, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "wireless_net_pavilion",
        &Definition {
            modifiers: &[Modifier::ResourceTrashCredits(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "donut_taganes",
        &Definition {
            modifiers: &[Modifier::PlayTax(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "starlight_crusade_funding",
        &Definition {
            modifiers: &[Modifier::DoubleEventDiscount],
            triggers: &[on(Event::TurnStarted, Effect::LoseClick)],
            ..Definition::EMPTY
        },
    ),
    (
        "rachel_beckman",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                clicks: 1,
                ..Changes::default()
            }),
            triggers: &[
                trash_if_tagged(Event::Installed),
                trash_if_tagged(Event::WhileTagged),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "zona_sul_shipping",
        &Definition {
            triggers: &[
                trash_if_tagged(Event::Installed),
                trash_if_tagged(Event::WhileTagged),
                on(Event::TurnStarted, Effect::Load(1)),
            ],
            abilities: &[click(&[Effect::TakeAll], |p| Offer {
                credit_gain: true,
                ..Offer::new(Number("Take {0}₡", p.credits.into()))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "stim_dealer",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    if g.count(crate::behavior::Count::SourcePower) >= 2 {
                        g.queue(&[
                            Effect::ClearPower,
                            Effect::UnpreventableDamage(Damage::Core, 1),
                        ])
                    } else {
                        g.queue(&[
                            Effect::Runner(RunnerEffect::Power(1)),
                            Effect::GainClicks(1),
                        ])
                    }
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "the_helpful_ai",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::RunBoost(
                    crate::selection::RunBoost::TurnStrength(2),
                ))],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("+2 breaker strength"))
                },
            )
            .requires(Requirement::BreakerProgram)],
            ..Definition::EMPTY
        },
    ),
    (
        "ddos",
        &Definition {
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::BlockOuterIce)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Block outermost ice"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "net_mercur",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Any,
            hosted_credits: Some(|_| true),
            rewards: Some(crate::selection::Rewards {
                prompt: None,
                options: &[
                    crate::selection::Reward::new(
                        crate::modes::Key::Load,
                        Key("Place 1₡"),
                        Effect::Load(1),
                    ),
                    crate::selection::Reward::new(
                        crate::modes::Key::Draw,
                        Key("Draw 1 card"),
                        Effect::Draw(1),
                    ),
                ],
            }),
            triggers: &[on(
                Event::FirstStealthSpend,
                Effect::Runner(RunnerEffect::Reward),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "logic_bomb",
        &Definition {
            abilities: &[encounter(
                Cost::TrashAndPay(0),
                Encounter::Bypass {
                    class: Class::Any,
                    lose_clicks: true,
                },
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Text::Join(
                        &Key("Bypass"),
                        &Key("Lose all remaining clicks"),
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "the_turning_wheel",
        &Definition {
            triggers: &[crate::Trigger::ordered(
                &Reaction::fixed(Event::HqOrRdEndedWithoutSteal),
                Effect::Runner(RunnerEffect::Power(1)),
            )],
            abilities: &[
                action(Cost::Power(2), &[Effect::AssignCentralAccess(1)], |_| {
                    Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Key("Access 1 additional card"))
                    }
                })
                .requires(Requirement::DuringRun),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "kongamato",
        &Definition {
            abilities: &[encounter(
                Cost::TrashAndPay(0),
                Encounter::BreakEdge(crate::ability::Edge::First),
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Break the first subroutine"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "gbahali",
        &Definition {
            abilities: &[encounter(
                Cost::TrashAndPay(0),
                Encounter::BreakEdge(crate::ability::Edge::Last),
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Break the last subroutine"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "dean_lister",
        &Definition {
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::RunBoost(
                    crate::selection::RunBoost::Grip,
                ))],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Choose an icebreaker"))
                },
            )
            .requires(Requirement::Icebreaker)],
            ..Definition::EMPTY
        },
    ),
    (
        "bloo_moose",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::RemoveFromHeapForCredits(2)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "temujin_contract",
        &Definition {
            triggers: &[
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::DesignateServer(
                        crate::selection::Designation::Mode,
                    )),
                ),
                on(Event::Installed, Effect::Load(20)),
                on(Event::SuccessfulRun, Effect::Take(4)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            reactions: &[Reaction::when(Event::SuccessfulRun, |g| {
                g.at_designated_server()
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "paparazzi",
        &Definition {
            modifiers: &[Modifier::AlwaysTagged],
            prevention: Some(|f| {
                (f.kind == Damage::Meat).then_some(Prevention::automatic(f.remaining))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "thunder_art_gallery",
        &Definition {
            triggers: &[on(
                Event::FirstTagEscape,
                Effect::Runner(RunnerEffect::DiscountInstall {
                    review_target: false,
                    cards: crate::selection::GripInstall::UpTo(1),
                    amount: 1,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "aesops_pawnshop",
        &Definition {
            trade: Some(&Trade::trash(
                Area::OtherInstalled,
                "Trash · gain 3",
                &[Effect::Gain(3)],
            )),
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::TradeRig),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "the_black_file",
        &Definition {
            modifiers: &[Modifier::BlockCorpPointWin],
            triggers: &[
                on(Event::TurnStarted, Effect::Runner(RunnerEffect::Power(1))),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| {
                        if g.count(crate::behavior::Count::SourcePower) >= 3 {
                            g.remove_from_game(crate::Removal::Cleanup)?;
                        }
                        Ok(())
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_archivist",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            triggers: &[crate::on_print(Event::Scored, |p| {
                let agenda = p.card();
                (agenda.has_subtype("security") || agenda.has_subtype("initiative"))
                    .then_some(Effect::Trace(crate::trace::Bid::ABILITY))
            })],
            trace: Some(&crate::trace::Trace {
                failure: &[Effect::BadPublicity(1)],
                ..crate::trace::Trace::new(1, Key("No effect"), &[])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "citadel_sanctuary",
        &Definition {
            reactions: &[Reaction::when(Event::DiscardEnded, |g| g.tagged())],
            triggers: &[on(
                Event::DiscardEnded,
                Effect::Trace(crate::trace::Bid::ABILITY),
            )],
            trace: Some(&crate::trace::Trace {
                failure: &[Effect::RemoveTags(1)],
                ..crate::trace::Trace::new(1, Key("No effect"), &[])
            }),
            prevention: Some(|f| {
                (f.kind == Damage::Meat).then_some(Prevention::confirm(
                    f.remaining,
                    PreventionCost::TrashBatch(&[TrashPart::Source, TrashPart::Grip]),
                ))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "first_responders",
        &Definition {
            abilities: &[action(Cost::Pay(2), &[Effect::Draw(1)], |_| {
                Offer::new(Key("Draw 1 card"))
            })
            .requires(Requirement::DamagedByCorp)],
            ..Definition::EMPTY
        },
    ),
    (
        "virus_breeding_ground",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::AddVirus(1))],
            abilities: &[click(
                &[Effect::Runner(RunnerEffect::PlaceVirus(
                    crate::selection::VirusGrant::Bearing,
                ))],
                |_| Offer {
                    badge: Badge::Verb(Key("Move")),
                    ..Offer::new(Key("Move virus counters"))
                },
            )
            .requires(Requirement::Virus(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "keros_mcintyre",
        &Definition {
            reactions: &[Reaction::when(Event::FirstRunnerDerezIce, |g| !g.used())],
            triggers: &[when(Event::FirstRunnerDerezIce, |_| {
                Decision::Apply(|g| {
                    g.mark_used()?;
                    g.gain(Side::Runner, 2)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "decoy",
        &Definition {
            reactions: &[Reaction::optional(Event::BeforeTag, |g| {
                g.incoming_tags() > 0
            })],
            triggers: &[when(Event::BeforeTag, |g| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                if !g.available {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Wrapped("Prevent {0}", &Number("{0} tag", 1))),
                    yes: Branch::steps(
                        Label::AnswerWith(Key("Trash this card")),
                        &[Effect::TrashSourceAsCost, Effect::AvoidTags(1)],
                    ),
                    no: Branch::pass(Label::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "joshua_b",
        &Definition {
            triggers: &[
                when(Event::TurnStarted, |_| {
                    use crate::behavior::{Branch, Choice, Label, Prompt};
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Source("Gain 1 click from {0}?")),
                        yes: Branch::steps(
                            Label::AnswerWith(Text::Join(
                                &Key("Gain 1 click"),
                                &Number("{0} tag", 1),
                            )),
                            &[Effect::GainClicks(1), Effect::DelayUntilTurnEnd],
                        ),
                        no: Branch::steps(Label::Answer, &[]),
                    })
                }),
                on(Event::DelayedTurnEnd, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "network_exchange",
        &Definition {
            modifiers: &[Modifier::OuterIceTax(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "hernando_cortez",
        &Definition {
            modifiers: &[Modifier::IceFeePerSub { at_least: 10 }],
            ..Definition::EMPTY
        },
    ),
    (
        "ice_analyzer",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::ProgramOrHardwareInstall,
            hosted_credits: Some(
                |s| matches!(s, Spend::Install(id) if id.card().kind == trace7_catalog::Kind::Program),
            ),
            triggers: &[on(Event::IceRezzed, Effect::Load(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "ghost_runner",
        &Definition {
            ai: &[Hint::RunFunding],
            modifiers: &[Modifier::RunCredits],
            triggers: &[
                on(Event::Installed, Effect::Load(3)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "miss_bones",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::InstalledTrash,
            hosted_credits: Some(|s| {
                matches!(
                    s,
                    Spend::Trash {
                        reason: TrashReason::Installed,
                        ..
                    }
                )
            }),
            triggers: &[
                on(Event::Installed, Effect::Load(12)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "slipstream",
        &Definition {
            triggers: &[crate::on_subject(
                Event::PassedRezzedAtCentralDepth,
                |ice| Effect::OnPass {
                    ice,
                    offer: crate::selection::Passing::TrashToReapproach,
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "algo_trading",
        &Definition {
            abilities: &[crate::ability::cash_out(
                Cost::ClickAndTrash(1),
                |c| Effect::Gain(c.credits),
                |c| Offer {
                    quick: Some(Quick::Trash),
                    ..Offer::new(Number("Take {0}₡", c.credits.into()))
                },
            )],
            ..crate::shared::credit_fund()
        },
    ),
    (
        "technical_writer",
        &Definition {
            triggers: &[on(Event::EquipmentInstalled, Effect::Load(1))],
            abilities: &[crate::ability::cash_out_credits(
                Cost::ClickAndTrash(1),
                |c| Offer {
                    quick: Some(Quick::Trash),
                    credit_gain: true,
                    ..Offer::new(Number("Take {0}₡", c.credits.into()))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "lewi_guilherme",
        &Definition {
            modifiers: &[Modifier::MaxCorpHand(-1)],
            triggers: &[when(Event::TurnStarted, |g| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                if g.stats.runner_credits == 0 {
                    return Decision::Apply(|g| g.trash_source());
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::immediate(
                        Label::AnswerWith(Key("Lose 1 credit")),
                        Immediate::Gain(Side::Runner, -1),
                    ),
                    no: Branch::immediate(
                        Label::AnswerWith(Key("Trash this card")),
                        Immediate::TrashSelf,
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "beth_kilrain_chang",
        &Definition {
            triggers: &[
                crate::economy::start::Payout::Runner(|credits| match credits {
                    15.. => Some(Effect::GainClicks(1)),
                    10.. => Some(Effect::Draw(1)),
                    5.. => Some(Effect::Gain(1)),
                    _ => None,
                })
                .trigger(),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "activist_support",
        &Definition {
            reactions: &[
                Reaction::when(Event::TurnStarted, |g| g.bad_publicity() == 0),
                Reaction::when(Event::OpponentTurnStarted, |g| !g.tagged()),
            ],
            triggers: &[
                on(Event::TurnStarted, Effect::BadPublicity(1)),
                on(Event::OpponentTurnStarted, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "data_dealer",
        &Definition {
            abilities: &[click(&[Effect::Gain(9)], |_| Offer {
                quick: Some(Quick::Forfeit),
                ..Offer::gain(9)
            })
            .requires(Requirement::RunnerScoredCard)
            .pay_extra(&crate::ability::ExtraCost {
                effects: &[Effect::Forfeit(crate::Forfeit::Cost(Side::Runner))],
                label: Key("Forfeit an agenda"),
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "ice_carver",
        &Definition {
            modify_strength: Some(|target| if target.encountered { -1 } else { 0 }),
            ..Definition::EMPTY
        },
    ),
    (
        "aaron_marron",
        &Definition {
            triggers: &[
                on(Event::Scored, Effect::Runner(RunnerEffect::Power(2))),
                on(Event::Stolen, Effect::Runner(RunnerEffect::Power(2))),
            ],
            abilities: &[action(
                Cost::Power(1),
                &[
                    Effect::Runner(RunnerEffect::Response(crate::Response::RemoveTags(1))),
                    Effect::Draw(1),
                ],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Text::Join(&Key("Remove 1 tag"), &Key("Draw 1 card")))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "data_leak_reversal",
        &Definition {
            requires: &[Condition::AnyCentral("Successful run")],
            abilities: &[click(&[Effect::TrashTopRd], |_| Offer {
                label: Label::Brief,
                badge: Badge::Verb(Text::Spaced(&Key("R&D"), &Text::Opaque("{0}", "−1"))),
                ..Offer::new(Key("Trash a card from R&D"))
            })
            .requires(Requirement::Tagged)],
            ..Definition::EMPTY
        },
    ),
    (
        "human_first",
        &Definition {
            triggers: &[
                crate::on_subject(Event::Scored, |agenda| Effect::GainAgendaValue {
                    agenda,
                    side: Side::Corp,
                }),
                crate::on_subject(Event::Stolen, |agenda| Effect::GainAgendaValue {
                    agenda,
                    side: Side::Runner,
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "fan_site",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Runner, 0))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "spoilers",
        &Definition {
            triggers: &[on(Event::Scored, Effect::TrashTopRd)],
            ..Definition::EMPTY
        },
    ),
    (
        "bhagat",
        &Definition {
            triggers: &[on(Event::FirstHqSuccess, Effect::TrashTopRd)],
            ..Definition::EMPTY
        },
    ),
    (
        "earthrise_hotel",
        &Definition {
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(3))),
                on(Event::TurnStarted, Effect::Countdown),
                on(Event::TurnStarted, Effect::Draw(2)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "safety_first",
        &Definition {
            modifiers: &[Modifier::MaxHand(-2)],
            triggers: &[on(Event::DiscardEnded, Effect::Draw(1))],
            reactions: &[Reaction::new(Event::DiscardEnded, |_| None).below_grip_limit()],
            ..Definition::EMPTY
        },
    ),
    (
        "chrome_parlor",
        &Definition {
            modifiers: &[Modifier::ProtectCybernetics],
            ..Definition::EMPTY
        },
    ),
    (
        "crash_space",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::RemoveTag,
            bonuses: Bonuses::recurring(2, |purpose| matches!(purpose, Spend::RemoveTag)),
            prevention: Some(|f| {
                (f.kind == Damage::Meat).then_some(Prevention::amount(3, PreventionCost::Trash))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "bio_modeled_network",
        &Definition {
            prevention: Some(|f| {
                (f.kind == Damage::Net && f.remaining > 1)
                    .then(|| Prevention::confirm(f.remaining - 1, PreventionCost::Trash))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "biometric_spoofing",
        &Definition {
            prevention: Some(|_| Some(Prevention::confirm(2, PreventionCost::Trash))),
            ..Definition::EMPTY
        },
    ),
    (
        "caldera",
        &Definition {
            prevention: Some(|f| {
                (matches!(f.kind, Damage::Net | Damage::Core) && f.funds >= 3).then_some(
                    Prevention::amount((f.funds / 3) as usize, PreventionCost::Credits(3)),
                )
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "akshara_sareen",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                clicks: 1,
                opposing_clicks: 1,
                ..Changes::default()
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "compromised_employee",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Trace,
            bonuses: Bonuses::recurring(1, |purpose| matches!(purpose, Spend::Trace)),
            reactions: &[Reaction::fixed(Event::IceRezzed)],
            triggers: &[on(Event::IceRezzed, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "inside_man",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::ProgramOrHardwareInstall,
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Install(id) if id.card().kind == trace7_catalog::Kind::Hardware),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "symmetrical_visage",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                basic_draw_reward: 1,
                ..Changes::default()
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "theophilius_bagbiter",
        &Definition {
            bonuses: Bonuses::continuous(|s| Changes {
                hand: s.credits - 5,
                ..Changes::default()
            }),
            triggers: &[when(Event::Installed, |_| {
                Decision::Apply(|g| g.gain(Side::Runner, -g.context().stats.runner_credits))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "access_to_globalsec",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "all_nighter",
        &Definition {
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[Effect::GainClicks(2)],
                |_| Offer {
                    label: Label::Custom(Key("Trash · gain 2 clicks")),
                    quick: Some(Quick::Trash),
                    ..Offer::new(Number("Gain {0} clicks", 2))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "armitage_codebusting",
        &Definition {
            triggers: &[
                crate::shared::fixed_install(Effect::Load(12)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<2>()],
            ..Definition::EMPTY
        },
    ),
    (
        "beach_party",
        &Definition {
            modifiers: &[Modifier::MaxHand(5)],
            triggers: &[on(Event::TurnStarted, Effect::LoseClick)],
            ..Definition::EMPTY
        },
    ),
    (
        "borrowed_satellite",
        &Definition {
            modifiers: &[Modifier::Link(1), Modifier::MaxHand(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "data_folding",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted).with_unused_memory(2)],
            triggers: &[on(Event::TurnStarted, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_defector",
        &Definition {
            triggers: &[crate::on_subject(
                Event::BasicCorpCardDrawn,
                Effect::RevealInHq,
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "drug_dealer",
        &Definition {
            triggers: &[
                on(Event::OpponentTurnStarted, Effect::Draw(1)),
                on(
                    Event::TurnStarted,
                    Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "duggars",
        &Definition {
            abilities: &[action(Cost::Click(4), &[Effect::Draw(10)], |_| Offer {
                label: Label::Brief,
                badge: Badge::Hidden,
                ..Offer::new(Number("Draw {0} cards", 10))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "emptied_mind",
        &Definition {
            triggers: &[when(Event::TurnStarted, |g| {
                if g.stats.grip == 0 {
                    Decision::Apply(|g| g.gain_clicks(Side::Runner, 1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "fester",
        &Definition {
            triggers: &[when(Event::Purged, |g| {
                if g.stats.corp_credits >= 2 {
                    Decision::Apply(|g| g.gain(Side::Corp, -2))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "gene_conditioning_shoppe",
        &Definition {
            modifiers: &[Modifier::RepeatGenetics],
            ..Definition::EMPTY
        },
    ),
    (
        "grifter",
        &Definition {
            ai: &[crate::ai::Hint::IncomeAfterSuccessfulRun],
            triggers: &[when(Event::DiscardEnded, |c| {
                if c.stats.successful_run {
                    Decision::Apply(|g| g.gain(Side::Runner, 1))
                } else {
                    Decision::Apply(|g| g.trash_source())
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hard_at_work",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(2)),
                on(Event::TurnStarted, Effect::LoseClick),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "investigative_journalism",
        &Definition {
            requires: &[Condition::BadPublicity],
            abilities: &[action(
                Cost::ClickAndTrash(4),
                &[Effect::BadPublicity(1)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("{0} bad publicity", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "john_masanori",
        &Definition {
            triggers: &[
                on(Event::FirstSuccessfulRun, Effect::Draw(1)),
                on(Event::FirstFailedRun, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "kati_jones",
        &Definition {
            turn_limits: &[TurnLimit::new("Payout", Usage::Source)],
            abilities: &[
                click(&[Effect::Load(3)], |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(crate::ability::Text::Join(&Key("Load"), &Number("{0}₡", 3)))
                })
                .once()
                .mode("load", 0)
                .identified(0),
                click(&[Effect::TakeAll], |p| Offer {
                    credit_gain: true,
                    ..Offer::new(Number("Take {0}₡", p.credits.into()))
                })
                .once()
                .mode("take", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "laguna_velasco_district",
        &Definition {
            modifiers: &[Modifier::BasicDraw(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "liberated_account",
        &Definition {
            triggers: &[
                crate::shared::fixed_install(Effect::Load(16)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<4>()],
            ..Definition::EMPTY
        },
    ),
    (
        "power_tap",
        &Definition {
            triggers: &[on(Event::BeforeTrace, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "professional_contacts",
        &Definition {
            abilities: &[click(&[Effect::Gain(1), Effect::Draw(1)], |_| Offer {
                label: Label::Brief,
                ..Offer::new(crate::ability::Text::Numbers(
                    "Gain {0}₡, then draw {1} cards",
                    1,
                    1,
                ))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "public_sympathy",
        &Definition {
            modifiers: &[Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "scrubber",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Trash,
            bonuses: Bonuses::recurring(2, |spend| matches!(spend, Spend::Trash { .. })),
            ..Definition::EMPTY
        },
    ),
    (
        "synthetic_blood",
        &Definition {
            triggers: &[on(Event::GeneticsDamage, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "tech_trader",
        &Definition {
            reactions: &[Reaction::fixed(Event::PaidTrash)],
            triggers: &[on(Event::PaidTrash, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "wasteland",
        &Definition {
            triggers: &[on(Event::FirstTrashedOwn, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "temple_of_the_liberated_mind",
        &Definition {
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::Power(1))], |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(Key("+1 power"))
                })
                .mode("power", 0)
                .identified(0),
                action(Cost::Power(1), &[Effect::GainClicks(1)], |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Gain 1 click"))
                })
                .requires(Requirement::OwnTurn)
                .once()
                .mode("gain-click", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "tri_maf_contact",
        &Definition {
            abilities: &[click(&[Effect::Gain(2)], |_| Offer::gain(2)).once()],
            triggers: &[on(
                Event::TrashedFromRig,
                Effect::Damage(crate::behavior::Damage::Meat, 3),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "underworld_contact",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::GainForLink {
                    minimum: 2,
                    amount: 1,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "wyldside",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::Draw(2)),
                on(Event::TurnStarted, Effect::LoseClick),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "xanadu",
        &Definition {
            modifiers: &[Modifier::IceRezTax(1)],
            ..Definition::EMPTY
        },
    ),
];
