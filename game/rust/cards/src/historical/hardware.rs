use crate::behavior::Damage;
use crate::bonuses::{Bonuses, Changes, Spend};
use crate::prevention::{Cost as PreventionCost, Offer as Prevention};
use crate::selection::trade::{Area, Trade};
use crate::shared::prelude::*;
use trace7_catalog::Kind;

fn tap_jack_out(_: &crate::behavior::Context) -> crate::behavior::Decision {
    crate::behavior::Decision::runner_confirm(
        crate::ability::Text::Source("Trash {0} to jack out?"),
        |g| {
            g.queue(&[
                Effect::TrashSourceAsCost,
                Effect::Runner(RunnerEffect::JackOut),
            ])
        },
    )
}

pub(crate) const fn cortez<const N: i16>() -> Definition {
    Definition {
        board_target: Some(
            const {
                &crate::selection::BoardTarget {
                    side: Side::Corp,
                    filter: |p| p.ice,
                    action: crate::selection::BoardAction::TaxRez(N),
                    timing: crate::selection::BoardTiming::Any,
                    prompt: "Choose ice",
                    unavailable: "No eligible ice",
                }
            },
        ),
        abilities: const {
            &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::BoardTarget)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(crate::ability::Text::Join(
                        &Key("Rez cost"),
                        &Number("{0}₡", N as i32),
                    ))
                },
            )
            .requires(Requirement::BoardTarget)]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn capstone<const N: u8>() -> Definition {
    use crate::selection::batch::{GripCards, Movement};
    Definition {
        after_runner_batch: Some(|batch| {
            let copies = batch.targets.iter().filter(|p| p.installed_copy).count();
            let count = u8::try_from(copies * usize::from(N)).map_err(|_| "Draw limit")?;
            Ok((count > 0).then_some(Effect::Draw(count)))
        }),
        abilities: const {
            &[click(
                const { &[Movement::TrashGrip(GripCards::Any).select(None)] },
                |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(Key("Choose cards to trash"))
                },
            )]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn first_meat_prevention<const N: usize>() -> Definition {
    Definition {
        prevention: Some(|f| {
            (f.kind == Damage::Meat && f.first).then_some(Prevention::automatic(N))
        }),
        ..Definition::EMPTY
    }
}

pub(crate) const fn archives_interface<const LIMIT: u8>() -> Definition {
    Definition {
        decline_archives: true,
        triggers: const {
            &[crate::on_subject(Event::BeforeArchivesAccess, |target| {
                Effect::OfferArchiveRemoval {
                    target,
                    limit: LIMIT,
                }
            })]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn link_boost<const N: i16>() -> Definition {
    Definition {
        abilities: const {
            &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::RunBoost(
                    crate::selection::RunBoost::Link(N),
                ))],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Choose an icebreaker"))
                },
            )
            .requires(Requirement::DuringRun)]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn emergency_draw<const N: u8>() -> Definition {
    use crate::behavior::{Count, Decision, when};
    const fn empty(event: Event) -> Reaction {
        Reaction::when(event, |g| !g.used() && g.grip_size() == 0)
    }
    fn refill<const N: u8>(_: &crate::behavior::Context) -> Decision {
        Decision::Apply(|g| {
            g.mark_used()?;
            if g.count(Count::SourcePower) >= 2 {
                g.queue(&[
                    Effect::Draw(N),
                    Effect::Runner(RunnerEffect::Power(1)),
                    Effect::TrashSelf,
                ])
            } else {
                g.queue(&[Effect::Draw(N), Effect::Runner(RunnerEffect::Power(1))])
            }
        })
    }
    Definition {
        reactions: const {
            &[
                empty(Event::GripEmptied),
                empty(Event::TurnStarted),
                empty(Event::OpponentTurnStarted),
            ]
        },
        triggers: const {
            &[
                on(Event::Installed, Effect::Damage(Damage::Meat, 1)),
                when(Event::GripEmptied, refill::<N>),
                when(Event::TurnStarted, refill::<N>),
                when(Event::OpponentTurnStarted, refill::<N>),
            ]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    ("archives_interface", &archives_interface::<1>()),
    (
        "severnius_stim_implant",
        &Definition {
            run_notes: crate::RunNotes {
                server_menu: true,
                deferred_target: true,
                ..crate::RunNotes::CHOOSE
            },
            abilities: &[click(
                &[Effect::TrashForRun {
                    target: Target::HqOrRd,
                    minimum: 2,
                    per_access: 2,
                }],
                |_| Offer {
                    badge: Badge::Verb(Key("Run")),
                    label: Label::Brief,
                    ..Offer::new(Key("Run HQ or R&D"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "e3_feedback_implants",
        &Definition {
            reactions: &[Reaction::new(Event::PartialBreak, |_| None).decline_for_break()],
            triggers: &[on(Event::PartialBreak, Effect::OfferExtraBreak(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "patchwork",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::TrashForDiscount(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "monolith",
        &Definition {
            modifiers: &[Modifier::Memory(3)],
            triggers: &[on(
                Event::Installed,
                Effect::Runner(RunnerEffect::DiscountInstall {
                    cards: crate::selection::GripInstall::ProgramsUpTo(3),
                    amount: 4,
                    review_target: false,
                }),
            )],
            prevention: Some(|f| {
                matches!(f.kind, Damage::Net | Damage::Core)
                    .then(|| Prevention::confirm(1, PreventionCost::TrashProgram))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "hijacked_router",
        &Definition {
            triggers: &[
                on(Event::RemoteCreated, Effect::GainFor(Side::Corp, -1)),
                crate::behavior::when(Event::SuccessfulArchives, |_| {
                    use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Source,
                        yes: Branch::steps(
                            Label::AnswerTerms {
                                effect: &Number("Corp loses {0} credits", 3),
                                cost: &Key("Trash this card"),
                            },
                            &[Effect::TrashSourceAsCost, Effect::GainFor(Side::Corp, -3)],
                        ),
                        no: Branch::new(Label::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "blackguard",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            triggers: &[crate::on_subject(Event::Exposed, Effect::RequireRez)],
            ..Definition::EMPTY
        },
    ),
    (
        "dedicated_processor",
        &Definition {
            modifiers: &[Modifier::AttachToNonAiBreaker],
            grants_host: &[encounter(Cost::Pay(2), Encounter::BoostSelf(4), |_| {
                Offer {
                    cost: Some(Number("{0}₡", 2)),
                    ..Offer::new(Number("+{0} strength", 4))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "adjusted_matrix",
        &Definition {
            modifiers: &[Modifier::AttachToBreaker, Modifier::GrantsAi],
            grants_host: &[encounter(
                Cost::Click(1),
                Encounter::BreakType {
                    class: crate::ability::BreakClasses::Fixed(Class::Any),
                    count: 1,
                },
                |_| Offer {
                    cost: Some(Key("Lose 1 click")),
                    ..Offer::new(Key("Break 1"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "gebrselassie",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Runner,
                timing: crate::selection::BoardTiming::Any,
                filter: |p| {
                    p.faceup
                        && p.print
                            .is_some_and(|id| id.card().has_subtype("icebreaker"))
                },
                action: crate::selection::BoardAction::RehostNonAi { optional: false },
                prompt: "Choose a new host",
                unavailable: "No eligible card",
            }),
            modifiers: &[Modifier::HostTurnPump],
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::BoardTarget)], |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Verb(Key("Host")),
                    ..Offer::new(Key("Choose a new host"))
                })
                .requires(Requirement::BoardTarget),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "bookmark",
        &Definition {
            storage: Some(crate::selection::Storage {
                faceup: Some(false),
                ..crate::selection::Storage::RUNNER
            }),
            abilities: &[
                click(
                    &[Effect::RunnerPile(crate::selection::RunnerPile::StoreGrip(
                        3,
                    ))],
                    |_| Offer {
                        label: Label::Brief,
                        ..Offer::new(Key("Choose a card to host"))
                    },
                )
                .mode("store", 0)
                .identified(0),
                click(&[Effect::RetrieveStored], |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(Key("Return hosted cards to your grip"))
                })
                .mode("retrieve", 1)
                .identified(1),
                action(
                    Cost::Pay(0),
                    &[Effect::RetrieveStored, Effect::TrashSourceAsCost],
                    |_| Offer {
                        cost: Some(Key("Trash this card")),
                        badge: Badge::Hidden,
                        quote_credits: false,
                        ..Offer::new(Key("Return hosted cards to your grip"))
                    },
                )
                .mode("trash-retrieve", 2)
                .identified(2),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "rubicon_switch",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Corp,
                timing: crate::selection::BoardTiming::Any,
                filter: |p| p.ice && p.rezzed,
                action: crate::selection::BoardAction::PayToDerezRecentIce,
                prompt: "Derez",
                unavailable: "No eligible installed card",
            }),
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::BoardTarget)], |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Hidden,
                    quick: Some(Quick::RezPrice),
                    cost: Some(Key("Pay the ice’s printed rez cost")),
                    ..Offer::new(Key("Derez"))
                })
                .requires(Requirement::BoardTarget)
                .once(),
            ],
            ..Definition::EMPTY
        },
    ),
    ("respirocytes", &emergency_draw::<1>()),
    (
        "turntable",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            triggers: &[crate::on_subject(Event::Stolen, |agenda| {
                Effect::RunnerPile(crate::selection::RunnerPile::SwapStolen(agenda))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "comet",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                memory: 1,
                ..Changes::default()
            }),
            triggers: &[on(
                Event::AfterFirstEvent,
                Effect::RunnerPile(crate::selection::RunnerPile::ExtraEvent),
            )],
            ..Definition::EMPTY
        },
    ),
    ("security_chip", &link_boost::<1>()),
    (
        "maya",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                memory: 2,
                ..Changes::default()
            }),
            reactions: &[Reaction::when(Event::LeftRdCard, |g| !g.used())],
            triggers: &[crate::behavior::when(Event::LeftRdCard, |_| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::AccessedCard,
                    yes: Branch::new(
                        Label::AnswerWithDetail {
                            effect: Key("Bottom of R&D"),
                            detail: Key("Take 1 tag"),
                        },
                        |g| {
                            g.mark_used()?;
                            g.queue(&[Effect::Runner(RunnerEffect::BottomAccess), Effect::Tag(1)])
                        },
                    ),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "maw",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                memory: 2,
                ..Changes::default()
            }),
            reactions: &[Reaction::when(Event::LeftOutsideArchives, |g| !g.used())],
            triggers: &[crate::behavior::when(Event::LeftOutsideArchives, |_| {
                crate::behavior::Decision::Apply(|g| {
                    g.mark_used()?;
                    g.queue(&[Effect::TrashRandomHq {
                        by: Side::Corp,
                        count: 1,
                    }])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "gpi_net_tap",
        &Definition {
            triggers: &[
                crate::behavior::when(Event::ApproachUnrezzedIce, |_| {
                    use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Expose")),
                        yes: Branch::new(Label::Answer, |g| {
                            g.queue(&[Effect::Runner(RunnerEffect::ExposeApproached)])
                        }),
                        no: Branch::new(Label::Answer, |g| {
                            g.queue(&[Effect::Runner(RunnerEffect::OfferJackOut)])
                        }),
                    })
                }),
                crate::behavior::when(Event::ExposureFinished, tap_jack_out),
                crate::behavior::when(Event::ApproachRezzedIce, tap_jack_out),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "hippo",
        &Definition {
            triggers: &[crate::behavior::when(Event::FirstFullOuterBreak, |g| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                let Some((_, id)) = g.encountered else {
                    return Decision::Done;
                };
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        Label::ConfirmCost {
                            effect: crate::ability::Text::Card("Trash {0}", id),
                            cost: Key("Remove from game"),
                        },
                        |g| {
                            let (uid, _) =
                                g.context().encountered.ok_or("Missing encountered ice")?;
                            g.remove_from_game(crate::Removal::Cleanup)?;
                            g.queue(&[Effect::TrashBrokenIce(uid)])
                        },
                    ),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "doppelganger",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                memory: 1,
                ..Changes::default()
            }),
            reactions: &[Reaction::optional(Event::SuccessfulRunEnded, |g| !g.used())],
            triggers: &[crate::behavior::when(Event::SuccessfulRunEnded, |g| {
                use crate::behavior::Decision;
                if !g.available {
                    return Decision::Done;
                }
                Decision::runner_confirm(Key("Run a server?"), |g| {
                    g.mark_used()?;
                    g.queue(&[Effect::StartRun(crate::Run::ANY)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "top_hat",
        &Definition {
            alternative_breach: Some(crate::AlternativeBreach::Position(5)),
            ..Definition::EMPTY
        },
    ),
    (
        "record_reconstructor",
        &Definition {
            alternative_breach: Some(crate::AlternativeBreach::ReturnArchive),
            ..Definition::EMPTY
        },
    ),
    ("cortez_chip", &cortez::<2>()),
    (
        "lemuria_codecracker",
        &Definition {
            abilities: &[action(
                Cost::ClickThenPay(1),
                &[Effect::RunnerPile(crate::selection::RunnerPile::Expose)],
                |_| Offer {
                    quick: Some(Quick::Pay),
                    ..Offer::new(Key("Expose"))
                },
            )
            .requires(Requirement::SuccessfulHq)],
            ..Definition::EMPTY
        },
    ),
    (
        "unregistered_s_w_35",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Corp,
                filter: |p| {
                    p.rezzed
                        && p.remote
                        && p.print.is_some_and(|id| {
                            ["bioroid", "clone", "executive", "sysop"]
                                .iter()
                                .any(|s| id.card().has_subtype(s))
                        })
                },
                action: crate::selection::BoardAction::Trash,
                timing: crate::selection::BoardTiming::ThisTurn("hq"),
                prompt: "Choose rezzed cards to trash",
                unavailable: "No eligible installed card",
            }),
            abilities: &[action(
                Cost::Click(2),
                &[Effect::Runner(RunnerEffect::BoardTarget)],
                |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Choose rezzed cards to trash"))
                },
            )
            .requires(Requirement::BoardTarget)],
            ..Definition::EMPTY
        },
    ),
    ("capstone", &capstone::<1>()),
    (
        "spy_camera",
        &Definition {
            abilities: &[
                click(&[Effect::OrderPerCopy], |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(Key("Apply order"))
                })
                .mode("stack-order", 0)
                .identified(0),
                action(
                    Cost::TrashAndPay(0),
                    &[Effect::LookTop {
                        public_count: true,
                        revealed: false,
                        pile: Side::Corp,
                        count: 1,
                    }],
                    |_| Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Key("Look at the top card of R&D"))
                    },
                )
                .mode("look-rd", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "paragon",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            triggers: &[crate::behavior::when(Event::FirstSuccessfulRun, |_| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(crate::ability::Text::Join(
                        &Number("Gain {0}₡", 1),
                        &Key("Top of stack"),
                    )),
                    yes: Branch::new(Label::Answer, |g| {
                        g.queue(&[Effect::Gain(1), Effect::OfferBottomStack])
                    }),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "titanium_ribs",
        &Definition {
            modifiers: &[Modifier::ChooseDamage],
            triggers: &[on(
                Event::Installed,
                Effect::CyberneticDamage(Damage::Meat, 2),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "logos",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::MaxHand(1)],
            triggers: &[on(
                Event::Scored,
                Effect::Runner(RunnerEffect::SearchStack(
                    crate::selection::StackChoice::Take,
                )),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "replicator",
        &Definition {
            triggers: &[crate::on_print(Event::HardwareInstalled, |id| {
                Some(Effect::Runner(RunnerEffect::SearchStack(
                    crate::selection::StackChoice::RevealCopy(id),
                )))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "rabbit_hole",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            triggers: &[crate::on_print(Event::Installed, |id| {
                Some(Effect::Runner(RunnerEffect::SearchStack(
                    crate::selection::StackChoice::InstallCopy(id),
                )))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mirror",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            reactions: &[Reaction::when(Event::SuccessfulRd, |g| {
                g.spent_recurring_credit()
            })],
            triggers: &[on(
                Event::SuccessfulRd,
                Effect::Runner(RunnerEffect::ReplenishRecurring),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "the_personal_touch",
        &Definition {
            modifiers: &[Modifier::AttachToBreaker],
            modify_strength: Some(|target| i16::from(target.host)),
            ..Definition::EMPTY
        },
    ),
    (
        "omni_drive",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::HostedProgram,
            program_host: Some(crate::selection::ProgramHost {
                slots: 1,
                capacity: 1,
                ..crate::selection::ProgramHost::FREE_MEMORY
            }),
            bonuses: Bonuses::recurring(1, |purpose| matches!(purpose, Spend::HostedAbility)),
            ..Definition::EMPTY
        },
    ),
    (
        "dinosaurus",
        &Definition {
            triggers: &[on(Event::HostedAiAfterInstall, Effect::TrashHosted)],
            program_host: Some(crate::selection::ProgramHost {
                accepts: |id| id.card().has_subtype("icebreaker") && !id.card().has_subtype("ai"),
                slots: 1,
                ..crate::selection::ProgramHost::FREE_MEMORY
            }),
            modify_strength: Some(|target| 2 * i16::from(target.hosted)),
            ..Definition::EMPTY
        },
    ),
    (
        "netchip",
        &Definition {
            program_host: Some(crate::selection::ProgramHost {
                slots: 1,
                capacity: 1,
                capacity_per_copy: true,
                ..crate::selection::ProgramHost::FREE_MEMORY
            }),
            triggers: &[on(Event::HostedMemoryExceeded, Effect::TrashHosted)],
            ..Definition::EMPTY
        },
    ),
    (
        "flame_out",
        &Definition {
            // A first spend trashes the hosted program at turn end. Don't
            // promote it above recurring credits just for its narrow scope.
            credit_scope: crate::bonuses::CreditScope::Unspecified,
            program_host: Some(crate::selection::ProgramHost {
                slots: 1,
                ..crate::selection::ProgramHost::ANY
            }),
            hosted_credits: Some(|purpose| matches!(purpose, Spend::HostedAbility)),
            triggers: &[
                on(Event::Installed, Effect::Load(9)),
                on(
                    Event::CreditSpentTurnEnded,
                    Effect::Runner(RunnerEffect::TrashHosted),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "minds_eye",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::SuccessfulRd, Effect::OptionalPower(1))],
            abilities: &[action(
                Cost::ClickPower(3),
                &[Effect::Breach {
                    server: crate::Central::Rd,
                    skip_root: true,
                }],
                |_| Offer {
                    badge: Badge::Hidden,
                    quick: Some(Quick::Spend),
                    ..Offer::new(Key("Breach R&D"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "autoscripter",
        &Definition {
            triggers: &[
                on(Event::FirstGripProgramInstalled, Effect::GainClicks(1)),
                on(Event::UnsuccessfulRunEnded, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "chop_bot_3000",
        &Definition {
            trade: Some(&Trade::trash(
                Area::OtherInstalled,
                "Trash",
                &[Effect::Runner(RunnerEffect::Reward)],
            )),
            rewards: Some(crate::selection::Rewards {
                prompt: None,
                options: &[
                    crate::selection::Reward::new(
                        crate::modes::Key::Draw,
                        Key("Draw 1 card"),
                        Effect::Draw(1),
                    ),
                    crate::selection::Reward::new(
                        crate::modes::Key::RemoveTags,
                        Key("Remove 1 tag"),
                        Effect::RemoveTags(1),
                    ),
                ],
            }),
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::TradeRig),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sifr",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            reactions: &[Reaction::when(Event::EncounteredIce, |g| {
                !g.used() && g.can_lower_to_zero()
            })],
            triggers: &[crate::behavior::when(Event::EncounteredIce, |_| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Reduce this ice to 0 strength?")),
                    yes: Branch::new(Label::Answer, |g| {
                        g.mark_used()?;
                        g.queue(&[
                            Effect::ReduceGripUntilNextTurn(1),
                            Effect::ZeroEncounterStrength,
                        ])
                    }),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "net_ready_eyes",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::CyberneticDamage(Damage::Meat, 2)),
                on(
                    Event::RunStarted,
                    Effect::Runner(RunnerEffect::RunBoost(
                        crate::selection::RunBoost::Strength(1),
                    )),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "security_nexus",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Bypass",
                crate::limits::Usage::Source,
            )],
            modifiers: &[Modifier::Memory(1), Modifier::Link(1)],
            reactions: &[Reaction::when(Event::EncounteredIce, |g| !g.used())],
            triggers: &[crate::behavior::when(Event::EncounteredIce, |_| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Initiate a trace to bypass this ice?")),
                    yes: Branch::new(Label::Answer, |g| {
                        g.mark_used()?;
                        g.queue(&[Effect::Trace(crate::trace::Bid::ABILITY)])
                    }),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            trace: Some(&crate::trace::Trace {
                failure: &[Effect::BypassEncounter],
                ..crate::trace::Trace::new(
                    5,
                    Key("Give 1 tag and end the run"),
                    &[Effect::Tag(1), Effect::Corp(CorpEffect::EndRun)],
                )
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "acacia",
        &Definition {
            triggers: &[on(Event::Purged, Effect::OptionalPurgeCredits)],
            ..Definition::EMPTY
        },
    ),
    (
        "mache",
        &Definition {
            triggers: &[crate::on_print(Event::FirstPricedAccessTrash, |id| {
                id.card()
                    .trash
                    .filter(|&n| n > 0)
                    .map(Effect::OptionalPower)
            })],
            abilities: &[action(Cost::Power(3), &[Effect::Draw(1)], |_| {
                Offer::new(Key("Draw 1 card"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "knobkierie",
        &Definition {
            modifiers: &[Modifier::VirusMemory(3)],
            reactions: &[Reaction::when(Event::FirstSuccessfulRun, |g| {
                g.virus_program()
            })],
            triggers: &[on(
                Event::FirstSuccessfulRun,
                Effect::Runner(RunnerEffect::PlaceVirus(
                    crate::selection::VirusGrant::Program,
                )),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "friday_chip",
        &Definition {
            reactions: &[Reaction::when(Event::TurnStarted, |g| {
                g.local_viruses() > 0 && g.virus_program()
            })],
            triggers: &[
                on(Event::RunnerTrashedCorp, Effect::OptionalVirus(1)),
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::PlaceVirus(
                        crate::selection::VirusGrant::Transfer,
                    )),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "polyhistor",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1)],
            reactions: &[
                Reaction::when(Event::ApproachHq, |g| !g.used()).available_if(|g| g.has_stack())
            ],
            triggers: &[crate::behavior::when(Event::ApproachHq, |g| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                if !g.available {
                    return Decision::Apply(|g| g.mark_used());
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Number("Draw {0} card?", 1)),
                    yes: Branch::new(Label::Answer, |g| {
                        g.mark_used()?;
                        g.queue(&[Effect::Draw(1), Effect::DrawFor(Side::Corp, 1)])
                    }),
                    no: Branch::new(Label::Answer, |g| g.mark_used()),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "llds_processor",
        &Definition {
            triggers: &[crate::on_subject(Event::BreakerInstalled, |uid| {
                Effect::TurnStrength(uid, 1)
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reflection",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1)],
            reactions: &[Reaction::when(Event::JackedOut, |g| g.hq_size() > 0)],
            triggers: &[on(Event::JackedOut, Effect::RevealRandomHq)],
            ..Definition::EMPTY
        },
    ),
    (
        "the_gauntlet",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            triggers: &[on(Event::HqAccessCount, Effect::ExtraAccessPerBrokenIce)],
            ..Definition::EMPTY
        },
    ),
    (
        "forger",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            reactions: &[Reaction::optional(Event::BeforeTag, |g| {
                g.incoming_tags() > 0
            })],
            triggers: &[crate::behavior::when(Event::BeforeTag, |g| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                if !g.available {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        Label::AnswerTerms {
                            effect: &Key("Prevent 1 tag"),
                            cost: &Key("Trash this card"),
                        },
                        |g| g.queue(&[Effect::AvoidTags(1), Effect::TrashSourceAsCost]),
                    ),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::RemoveTags(1)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Remove 1 tag"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "qianju_pt",
        &Definition {
            triggers: &[crate::behavior::when(Event::TurnStarted, |g| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                if g.stats.runner_clicks == 0 {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        Label::AnswerTerms {
                            effect: &Key("Prevent 1 tag"),
                            cost: &Key("Lose 1 click"),
                        },
                        |g| {
                            g.queue(&[
                                Effect::LoseClicks(Side::Runner, 1),
                                Effect::ShieldNextTags(1),
                            ])
                        },
                    ),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "obelus",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(1), Modifier::HandPerTag],
            triggers: &[on(Event::FirstSuccessfulHqOrRdEnded, Effect::DrawPerAccess)],
            ..Definition::EMPTY
        },
    ),
    (
        "public_terminal",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::RunEvent,
            bonuses: Bonuses::recurring(1, |purpose| matches!(purpose, Spend::PlayRunEvent)),
            ..Definition::EMPTY
        },
    ),
    (
        "zamba",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            triggers: &[crate::behavior::when(Event::Exposed, |_| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Number("Gain {0} credits", 1)),
                    yes: Branch::new(Label::Answer, |g| g.gain(Side::Runner, 1)),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "window",
        &Definition {
            ai: &[Hint::ExtraDraw],
            abilities: &[click(&[Effect::DrawBottom], |_| Offer {
                badge: Badge::Verb(Number("Draw {0}", 1)),
                label: Label::Brief,
                ..Offer::new(Key("Draw from the bottom of the stack"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "deep_red",
        &Definition {
            modifiers: &[Modifier::CaissaMemory(3)],
            triggers: &[on(
                Event::MobileProgramInstalled,
                Effect::Runner(RunnerEffect::MoveInstalled),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "memstrips",
        &Definition {
            modifiers: &[Modifier::VirusMemory(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "dorm_computer",
        &Definition {
            modifiers: &[Modifier::PreventTagsOnOwnRun],
            triggers: &[crate::shared::fixed_install(Effect::Runner(
                RunnerEffect::Power(4),
            ))],
            abilities: &[action(
                Cost::ClickPower(1),
                &[Effect::StartRun(Run::ANY)],
                |_| Offer {
                    badge: Badge::Verb(Key("Run")),
                    quick: Some(Quick::Spend),
                    ..Offer::new(Key("Run any server"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "emp_device",
        &Definition {
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::LimitIceRezzes(1))],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Limit the Corp to 1 ice rez"))
                },
            )
            .requires(Requirement::DuringRun)],
            ..Definition::EMPTY
        },
    ),
    (
        "maui",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::HqRun,
            modifiers: &[Modifier::Memory(2)],
            bonuses: Bonuses {
                recurring: Some(crate::bonuses::Recurring {
                    amount: crate::bonuses::Balance::IceProtecting(crate::Central::Hq),
                    accepts: |spend| matches!(spend, Spend::Run { hq: true, .. }),
                }),
                ..Bonuses::NONE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "zer0",
        &Definition {
            ai: &[Hint::FlexibleIncome, Hint::ExtraDraw],
            abilities: &[click(&[Effect::Gain(1), Effect::Draw(2)], |_| {
                Offer::new(crate::ability::Text::Join(
                    &Number("Gain {0} credits", 1),
                    &Number("Draw {0} cards", 2),
                ))
            })
            .requires(Requirement::Grip)
            .once()
            .pay_extra(&crate::ability::ExtraCost {
                label: Key("Suffer 1 net damage"),
                effects: &[Effect::DamageCost(Damage::Net, 1)],
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "clone_chip",
        &Definition {
            heap_install: Some(&crate::ability::HeapInstall {
                accepts: |id| id.card().kind == trace7_catalog::Kind::Program,
                discount: 0,
                prompt: "Choose a card to install",
                trade_hint: None,
            }),
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::InstallProgramFromHeap)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Install a program from the heap"))
                },
            )
            .requires(Requirement::HeapProgram)],
            ..Definition::EMPTY
        },
    ),
    (
        "q_coherence_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::InstalledProgramTrashed, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "astrolabe",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::new(Event::RemoteCreated, |g| {
                OrderHint::draw(g, Side::Runner, 1)
            })],
            triggers: &[on(Event::RemoteCreated, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "daredevil",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(2)],
            reactions: &[
                Reaction::new(Event::RunStarted, |g| OrderHint::draw(g, Side::Runner, 2))
                    .only_if(|g| !g.used() && g.protecting_ice() >= 2),
            ],
            triggers: &[crate::behavior::when(Event::RunStarted, |_| {
                crate::behavior::Decision::Apply(|g| {
                    g.mark_used()?;
                    g.queue(&[Effect::Draw(2)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    ("muresh_bodysuit", &first_meat_prevention::<1>()),
    (
        "plascrete_carapace",
        &Definition {
            triggers: &[crate::shared::fixed_install(Effect::Runner(
                crate::RunnerEffect::Power(4),
            ))],
            prevention: Some(|f| {
                (f.kind == Damage::Meat && f.power > 0)
                    .then_some(Prevention::depleting_power(f.power))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "feedback_filter",
        &Definition {
            prevention: Some(|f| match f.kind {
                Damage::Net if f.funds >= 3 => Some(Prevention::amount(
                    (f.funds / 3) as usize,
                    PreventionCost::Credits(3),
                )),
                Damage::Core => Some(Prevention::amount(2, PreventionCost::Trash)),
                _ => None,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "heartbeat",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            prevention: Some(|_| Some(Prevention::confirm(1, PreventionCost::TrashInstalled))),
            ..Definition::EMPTY
        },
    ),
    (
        "ramujan_reliant_550_bmi",
        &Definition {
            prevention: Some(|f| {
                matches!(f.kind, Damage::Net | Damage::Core).then(|| {
                    Prevention::amount(f.copies, PreventionCost::Trash).then(|paid| {
                        let count =
                            u8::try_from(paid.amount).map_err(|_| "Invalid stack trash amount")?;
                        Ok(Some(crate::prevention::Consequence::single(
                            crate::ability::Text::Number("Trash {0} from the stack", count.into()),
                            Effect::TrashStack {
                                by: Side::Runner,
                                count,
                            },
                        )))
                    })
                })
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "recon_drone",
        &Definition {
            prevention: Some(|f| {
                f.access.then_some(Prevention::amount(
                    f.funds.max(0) as usize,
                    PreventionCost::TrashAndCredits(1),
                ))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "brain_cage",
        &Definition {
            modifiers: &[Modifier::MaxHand(3)],
            triggers: &[on(
                Event::Installed,
                Effect::CyberneticDamage(Damage::Core, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "cyberdelia",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::fixed(Event::FirstFullBreakObserved)],
            triggers: &[on(Event::FirstFullBreakObserved, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "cyberfeeder",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::BreakerUseOrVirusInstall,
            bonuses: Bonuses::recurring(1, |purpose| match purpose {
                Spend::Ability(id) => id.card().has_subtype("icebreaker"),
                Spend::Install(id) => {
                    id.card().kind == Kind::Program && id.card().has_subtype("virus")
                }
                _ => false,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "cybsoft_macrodrive",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::ProgramOrHardwareInstall,
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Install(id) if id.card().kind == Kind::Program),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "dyson_fractal_generator",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::BreakerClass,
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("fracter")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "ekomind",
        &Definition {
            bonuses: Bonuses::continuous(|s| Changes {
                memory: s.grip - 4,
                ..Changes::default()
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "grimoire",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            triggers: &[crate::on_subject(Event::VirusInstalled, |target| {
                Effect::AddVirusToTarget { target, count: 1 }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "lockpick",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::BreakerClass,
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("decoder")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "prepaid_voicepad",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Event,
            bonuses: Bonuses::recurring(1, |purpose| matches!(purpose, Spend::PlayEvent)),
            ..Definition::EMPTY
        },
    ),
    (
        "silencer",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::BreakerClass,
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("killer")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "skulljack",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                trash_cost: -1,
                ..Changes::default()
            }),
            triggers: &[on(
                Event::Installed,
                Effect::CyberneticDamage(Damage::Core, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "spinal_modem",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Icebreaker,
            modifiers: &[Modifier::Memory(1)],
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            triggers: &[on(
                Event::SuccessfulTraceDuringRun,
                Effect::Damage(Damage::Core, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sports_hopper",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            abilities: &[action(Cost::TrashAndPay(0), &[Effect::Draw(3)], |_| {
                Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Draw {0} cards", 3))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "the_toolbox",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Icebreaker,
            modifiers: &[Modifier::Memory(2), Modifier::Link(2)],
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "ubax",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::TurnStarted, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "vigil",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.hq_at_limit())],
            triggers: &[on(Event::TurnStarted, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "akamatsu_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "box_e",
        &Definition {
            modifiers: &[Modifier::Memory(2), Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "brain_chip",
        &Definition {
            modifiers: &[Modifier::MemoryPerPoint, Modifier::HandPerPoint],
            ..Definition::EMPTY
        },
    ),
    (
        "cybersolutions_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "desperado",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "dyson_mem_chip",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "hq_interface",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Hq, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "llds_memory_diamond",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::Link(1), Modifier::MaxHand(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "r_d_interface",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Rd, 1)],
            ..Definition::EMPTY
        },
    ),
];
