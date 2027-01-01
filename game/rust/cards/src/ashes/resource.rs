use crate::CompanionSpend;
use crate::behavior::Immediate;
use crate::behavior::{Branch, Choice, Confirmation, Decision, Label, Price, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const CASTS_PAYOUT: i16 = 2;
const RECYCLE_PER_POWER: u16 = 2;
const DREAMNET_DRAW: u8 = 1;
const COMPANION_UPKEEP: i16 = 3;

const COMPANION: Definition = Definition {
    reactions: &[
        Reaction::fixed(Event::TurnStarted),
        Reaction::fixed(Event::Stolen),
        Reaction::when(Event::DiscardEnded, |g| g.credits() >= COMPANION_UPKEEP),
    ],
    ai: &[Hint::RunFunding],
    ..Definition::EMPTY
};
const fn companion_credits(spend: CompanionSpend) -> Modifier {
    Modifier::CompanionCredits {
        spend,
        upkeep: COMPANION_UPKEEP,
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "baklan_bochkin",
        &Definition {
            run_notes: crate::RunNotes {
                first_encounter: Some("Power on first encounter"),
                ..crate::RunNotes::STANDARD
            },
            timing: crate::eligibility::Timing::ice_removal(&[
                crate::eligibility::IceRemoval::DerezPerPower,
            ]),
            triggers: &[on(
                Event::FirstEncounterThisRun,
                Effect::Runner(RunnerEffect::Power(1)),
            )],
            reactions: &[Reaction::fixed(Event::FirstEncounterThisRun)],
            abilities: &[encounter(
                Cost::Pay(0),
                Encounter::DerezForPower {
                    prompt: "Spend how many power counters? Trash Baklan and take 1 tag either way.",
                    cost: &[Effect::TrashSourceAsCost],
                    after: &[Effect::Tag(1)],
                },
                |_| {
                    use crate::ability::Text;
                    Offer {
                        cost: Some(Text::Plus(
                            &Key("Trash this card"),
                            &Text::Opaque("{n} power counters", "X"),
                        )),
                        detail: Some(Number("Take {0} tag either way.", 1)),
                        badge: Badge::Hidden,
                        ..Offer::new(Key("Derez this ice if its strength is X or less"))
                    }
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "climactic_showdown",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::RemoveFromRig),
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::ChallengeServer(2)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_back",
        &Definition {
            modifiers: &[Modifier::RunHardwareSpendReward],
            turn_limits: &[TurnLimit::new("Power gain", Usage::HardwareDuringRun)],
            triggers: &[
                on(Event::FirstRunHardwareUse, Effect::MarkUsed),
                on(
                    Event::FirstRunHardwareUse,
                    Effect::Runner(RunnerEffect::Power(1)),
                ),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| {
                        let power = g.context().power.max(0) as u16;
                        g.queue(&[
                            Effect::RemoveFromRig,
                            Effect::RunnerPile(crate::selection::RunnerPile::RecycleTrash(
                                power.saturating_mul(RECYCLE_PER_POWER),
                            )),
                        ])
                    })
                }),
            ],
            abilities: &[action(
                Cost::Click(1),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer {
                    cost: Some(Key("Remove from game")),
                    cue: Some("remove"),
                    badge: Badge::Hidden,
                    dynamic: Some("resource-action"),
                    detail: Some(Number(
                        "Up to {0} with a trash ability per power counter.",
                        i32::from(RECYCLE_PER_POWER),
                    )),
                    ..Offer::new(Key("Shuffle heap cards into your stack"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "paules_cafe",
        &Definition {
            storage: Some(crate::selection::Storage {
                choices: &[crate::selection::StorageChoice {
                    purpose: crate::selection::PickPurpose::Host,
                    focus: false,
                    hint: Some(Key("It stays uninstalled until you pay to install it.")),
                    ..crate::selection::StorageChoice::host(crate::ability::Text::Source(
                        "Host equipment on {0}",
                    ))
                }],
                install: Some(crate::selection::StorageInstall {
                    prompt: Key("Install a hosted card"),
                    mark_used: true,
                    discount: |g| {
                        if !g.own_turn || g.used {
                            return 0;
                        }
                        g.rig
                            .filter(|p| p.card().unique && p.card().has_subtype("connection"))
                            .count() as i16
                    },
                }),
                ..crate::selection::Storage::EQUIPMENT
            }),
            turn_limits: &[TurnLimit::new("Install discount", Usage::Source).on_owner_turn()],
            abilities: &[
                click(
                    &[Effect::RunnerPile(crate::selection::RunnerPile::Storage(
                        crate::selection::StorageStep::Host,
                    ))],
                    |_| Offer {
                        label: crate::ability::Label::Custom(Key(
                            "Spend 1 click to host equipment",
                        )),
                        dynamic: Some("resource-action"),
                        cue: Some("host"),
                        badge: Badge::Hidden,
                        detail: Some(Key("Choose a program or hardware from your grip.")),
                        ..Offer::new(Key("Host a card faceup"))
                    },
                )
                .requires(Requirement::GripEquipment)
                .mode("host", 0)
                .identified(0),
                action(
                    Cost::Pay(1),
                    &[Effect::Runner(RunnerEffect::InstallHeld)],
                    |_| Offer {
                        cue: Some("install"),
                        badge: Badge::Hidden,
                        cost: Some(Key("install cost")),
                        ..Offer::new(Key("Install a hosted card"))
                    },
                )
                .requires(Requirement::InstallHeld { affordable: false })
                .mode("install", 1)
                .keep_pass(crate::ability::PassCoverage::HostedInstall)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "whistleblower",
        &Definition {
            triggers: &[
                when(Event::SuccessfulRun, |_| {
                    Decision::runner_offer(
                        Key("Trash to name an agenda?"),
                        crate::behavior::Branch::steps(
                            crate::behavior::Label::Answer,
                            &[Effect::Resolve(Event::NameAgenda)],
                        ),
                    )
                }),
                when(Event::NameAgenda, |_| Decision::Name {
                    hint: crate::behavior::Naming::Agenda,
                    historical: false,
                    then: |g, id| {
                        // Trash and resolve reactions before the waiver takes effect.
                        g.queue(&[Effect::WaiveNextSteal(id)])?;
                        g.trash_source()
                    },
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_nihilist",
        &Definition {
            turn_limits: &[TurnLimit::new("Virus counter gain", Usage::InstalledVirus)],
            timing: crate::eligibility::Timing {
                reads_stack: Some(|w| w.runner.installed_viruses() >= 2),
                purge_rig_at_start: Some(2),
                ..crate::eligibility::Timing::DEFAULT
            },
            reactions: &[
                Reaction::fixed(Event::FirstVirusInstalled),
                Reaction::optional(Event::TurnStarted, |g| g.installed_viruses() >= 2),
            ],
            triggers: &[
                on(Event::FirstVirusInstalled, Effect::AddVirus(2)),
                crate::Trigger::preview_if(
                    Event::TurnStarted,
                    crate::TurnQuestion::SpendVirusForContestedDraw(2, 2),
                    |g| g.available,
                    |g| {
                        if !g.available {
                            return Decision::Done;
                        }
                        Decision::Choose(Choice {
                            side: Side::Runner,
                            prompt: Prompt::Message(Key(
                                "Spend 2 virus counters to draw 2? The Corp can stop the draw by trashing the top card of R&D.",
                            )),
                            yes: Branch::steps(
                                Label::AnswerWith(Key("Spend 2 counters")),
                                &[Effect::Runner(RunnerEffect::PayInstalledVirusesForDraw {
                                    cost: 2,
                                    requested: 2,
                                })],
                            ),
                            no: Branch::pass(Label::AnswerWith(Key("Keep counters"))),
                        })
                    },
                ),
                when(Event::PaidInstalledViruses, |g| {
                    if g.rd_size == 0 {
                        return Decision::Apply(|g| g.queue(&[Effect::Draw(2)]));
                    }
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Key(
                            "Trash the top card of R&D to stop the Runner drawing 2?",
                        )),
                        yes: Branch::steps(
                            Label::AnswerWith(Key("Trash top card")),
                            &[Effect::PreventDrawByTrashingRd],
                        ),
                        no: Branch::steps(
                            Label::AnswerWith(Key("Let Runner draw")),
                            &[Effect::Draw(2)],
                        ),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_artist",
        &Definition {
            turn_limits: &[
                TurnLimit::new("Income", Usage::Source),
                TurnLimit::new("Discounted install", Usage::Equipped),
            ],
            abilities: &[
                click(&[Effect::Gain(2)], |_| Offer {
                    cue: Some("credits"),
                    badge: Badge::Hidden,
                    credit_gain: true,
                    dynamic: Some("resource-action"),
                    ..Offer::new(Number("Gain {0}₡", 2))
                })
                .mode("gain", 0)
                .once()
                .identified(0),
                click(
                    &[Effect::Runner(RunnerEffect::DiscountInstall {
                        cards: crate::selection::GripInstall::Equipment,
                        amount: 1,
                        review_target: false,
                    })],
                    |_| Offer {
                        cue: Some("install"),
                        detail: Some(Key("Choose a program or hardware from your grip.")),
                        badge: Badge::Hidden,
                        dynamic: Some("resource-action"),
                        ..Offer::new(Number("Install from your grip for {0}₡ less", 1))
                    },
                )
                .mode("install", 1)
                .requires(Requirement::UnusedEquipmentInstall(1))
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "cybertrooper_talut",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            reactions: &[Reaction::fixed(Event::NonAiBreakerInstalled)],
            triggers: &[crate::on_subject(Event::NonAiBreakerInstalled, |uid| {
                Effect::TurnStrength(uid, 2)
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "daily_casts",
        &Definition {
            transcript: &crate::TranscriptStyle::POOL_FIRST,
            reactions: &[crate::shared::campaign_order::<CASTS_PAYOUT, 0>()],
            ai: &[Hint::DeferredIncome, Hint::IndependentIncome],
            triggers: &[
                crate::shared::fixed_install(Effect::Load(8)),
                on(Event::TurnStarted, Effect::Take(CASTS_PAYOUT)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dreamnet",
        &Definition {
            timing: crate::eligibility::Timing {
                reads_stack: Some(|w| w.paid == PaidWindow::ApproachServer && w.first_success),
                ..crate::eligibility::Timing::DEFAULT
            },
            turn_limits: &[TurnLimit::new("Successful run bonus", Usage::SuccessfulRun)],
            reactions: &[Reaction::new(Event::FirstSuccessfulRun, |g| {
                OrderHint::draw(g, Side::Runner, DREAMNET_DRAW)
            })],
            triggers: &[
                on(Event::FirstSuccessfulRun, Effect::Draw(DREAMNET_DRAW)),
                on(
                    Event::FirstSuccessfulRun,
                    Effect::Runner(RunnerEffect::Response(Response::DigitalOrLink {
                        link: 2,
                        gain: 1,
                    })),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "penumbral_toolkit",
        &Definition {
            ai: &[Hint::RunFunding],
            modifiers: &[Modifier::RunCredits, Modifier::DiscountAfterHq(2)],
            triggers: &[
                crate::shared::fixed_install(Effect::Load(4)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_class_act",
        &Definition {
            turn_limits: &[TurnLimit::new("Draw selection", Usage::RunnerDraw)],
            observes: |change, g| {
                change == Change::BeforeDraw(Side::Runner) && !g.runner_has_drawn()
            },
            modifiers: &[Modifier::FilterFirstDraw],
            triggers: &[on(Event::InstallationTurnEnded, Effect::Draw(4))],
            ..Definition::EMPTY
        },
    ),
    (
        "trickster_taka",
        &Definition {
            modifiers: &[companion_credits(CompanionSpend::ProgramAbilityDuringRun)],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                crate::Trigger::question_effect(Event::DiscardEnded, Effect::CompanionUpkeep),
            ],
            ..COMPANION
        },
    ),
    (
        "paladin_poemu",
        &Definition {
            ai: &[],
            modifiers: &[companion_credits(CompanionSpend::NonConnectionInstall)],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                crate::Trigger::question_effect(
                    Event::DiscardEnded,
                    Effect::Runner(RunnerEffect::TrashInstalled),
                ),
            ],
            ..COMPANION
        },
    ),
    (
        "mystic_maemi",
        &Definition {
            ai: &[],
            modifiers: &[companion_credits(CompanionSpend::Event)],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                crate::Trigger::preview_if(
                    Event::DiscardEnded,
                    crate::TurnQuestion::RandomTrashToKeep,
                    |g| g.stats.grip > 0,
                    |ctx| {
                        if ctx.stats.grip == 0 {
                            return Decision::Apply(|g| g.trash_source());
                        }
                        Decision::Choose(Choice {
                            side: Side::Runner,
                            prompt: Prompt::Message(crate::ability::Text::Source(
                                "Trash a random grip card to keep {0}?",
                            )),
                            yes: Branch::immediate(
                                Confirmation::Optional,
                                Immediate::TrashRandomGrip(Side::Runner),
                            ),
                            no: Branch::immediate(Confirmation::Optional, Immediate::TrashSelf),
                        })
                    },
                ),
            ],
            ..COMPANION
        },
    ),
    (
        "fencer_fueno",
        &Definition {
            modifiers: &[companion_credits(CompanionSpend::AfterSuccess)],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                crate::Trigger::preview_if(
                    Event::DiscardEnded,
                    crate::TurnQuestion::PayToKeep(1),
                    |g| g.stats.runner_credits >= 1,
                    |ctx| {
                        if ctx.stats.runner_credits < 1 {
                            return Decision::Apply(|g| g.trash_source());
                        }
                        Decision::Choose(Choice {
                            side: Side::Runner,
                            prompt: Prompt::NumberAndSource("Pay {0} credit to keep {1}?", 1),
                            yes: Branch::pass(Confirmation::Optional).paying(Price::credits(1)),
                            no: Branch::immediate(Confirmation::Optional, Immediate::TrashSelf),
                        })
                    },
                ),
            ],
            ..COMPANION
        },
    ),
];
