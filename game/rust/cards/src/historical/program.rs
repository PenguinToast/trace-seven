use crate::ability::Text;
use crate::behavior::Damage;
use crate::behavior::{Branch, Choice, Count, Decision, Label as SelectionLabel, Prompt, when};
use crate::bonuses::{Bonuses, Spend};
use crate::ice::{BreakPayment, Interface, InterfaceCost};
use crate::limits::{TurnLimit, Usage};
use crate::prevention::{Cost as PreventionCost, Offer as Prevention};
use crate::selection::{Instead, Program, ProgramHost};
use crate::shared::prelude::*;

const HYPERDRIVER_CLICKS: u8 = 3;
const OVERMIND_COUNTERS: Count = Count::UnusedMemory;

// Match the current ice first. Otherwise maximize the number of rezzed
// defenses covered and stay closest to the card's usual strength.
fn exact_power(
    b: &crate::ice::Budget,
    ice: &mut dyn Iterator<Item = crate::ice::Defense>,
) -> Option<i16> {
    let standard = 4i16.saturating_sub(b.strength).clamp(0, b.credits);
    let mut frequency = std::collections::BTreeMap::new();
    for target in ice {
        if let Some(amount) = target.strength.checked_sub(b.strength)
            && (0..=b.credits).contains(&amount)
        {
            if target.current {
                return Some(amount);
            }
            *frequency.entry(amount).or_insert(0usize) += 1;
        }
    }
    Some(
        frequency
            .into_iter()
            .min_by_key(|&(n, count)| (std::cmp::Reverse(count), n.abs_diff(standard), n))
            .map_or(standard, |(n, _)| n),
    )
}

fn temporary_power(
    b: &crate::ice::Budget,
    ice: &mut dyn Iterator<Item = crate::ice::Defense>,
) -> Option<i16> {
    // Short menus display direct choices. In a long menu, reserve enough
    // credits to actually reach the strength of the chosen defense.
    if b.credits < 4 {
        return None;
    }
    let mut best = 0;
    for target in ice {
        let gap = i32::from(target.strength) - i32::from(b.strength);
        let boosts = (gap.max(0) + 1) / 2;
        let Ok(need) = i16::try_from(target.rows.saturating_sub(b.power.max(0) as usize)) else {
            continue;
        };
        if need > best && i32::from(need) + boosts * 2 <= i32::from(b.credits) {
            best = need;
        }
    }
    Some(best)
}

const fn rd_run(replacement: Instead, retain_source: bool) -> Definition {
    Definition {
        abilities: const {
            &[click(
                &[Effect::StartRun(Run {
                    target: Target::Rd,
                    ..Run::ANY
                })],
                |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(Key("Run R&D"))
                },
            )]
        },
        run_notes: crate::RunNotes {
            instead: Some(replacement),
            retain_source,
            ..crate::RunNotes::STANDARD
        },
        ..Definition::EMPTY
    }
}

const fn returning(class: Class) -> crate::Ability {
    encounter(Cost::Pay(2), Encounter::ReturnAfterFullBreak(class), |_| {
        Offer {
            cost: Some(Text::Join(
                &Number("{0}₡", 2),
                &Key("Return an installed card to the grip"),
            )),
            badge: Badge::Hidden,
            ..Offer::new(Key("Derez a card"))
        }
    })
}

const fn escape(class: Class) -> crate::Ability {
    encounter(
        Cost::TrashAndPay(0),
        Encounter::Bypass {
            class,
            lose_clicks: false,
        },
        |_| Offer {
            badge: Badge::Hidden,
            ..Offer::new(Key("Bypass"))
        },
    )
}

fn central_only(target: &dyn crate::BreakTarget) -> Option<&'static str> {
    (!target.central()).then_some("Central server only.")
}

const fn memory_breaker(class: Class) -> Definition {
    Definition {
        strength: Some(|p| p.unused_memory()),
        breaker: Some(fixed(class, 2, 1, 0, 0)),
        alternate_break: Some(crate::ice::Alternate {
            class: Class::Barrier,
            credits: 2,
            requires: |_| None,
        }),
        ..Definition::EMPTY
    }
}

const fn disposable(class: Class) -> Definition {
    Definition {
        breaker: Some(Breaker {
            payment: BreakPayment::TrashSelf,
            ..fixed(class, 0, 3, 0, 0)
        }),
        modifiers: &[Modifier::MemoryWaivedAtLink(2)],
        strength: Some(|p| p.icebreakers()),
        ..Definition::EMPTY
    }
}

const fn power_break(class: Class, amount: usize) -> Breaker {
    Breaker {
        payment: BreakPayment::Power(1),
        ..fixed(class, 0, amount, 1, 1)
    }
}

const fn cerberus(class: Class) -> Definition {
    const LOAD: &[crate::Trigger] = &[on(Event::Installed, Effect::Runner(RunnerEffect::Power(4)))];
    Definition {
        breaker: Some(power_break(class, 2)),
        triggers: LOAD,
        ..Definition::EMPTY
    }
}

const GROW_VIRUS: crate::Trigger = on(Event::SuccessfulRun, Effect::OptionalVirus(1));

pub(crate) const DARWIN: Definition = Definition {
    breaker: Some(fixed(Class::Any, 2, 1, 0, 0)),
    strength: Some(|p| p.viruses()),
    triggers: &[when(Event::TurnStarted, |_| {
        Decision::Choose(Choice {
            side: Side::Runner,
            prompt: Prompt::Message(Text::Join(
                &Number("Pay {0}₡", 1),
                &Key("Place 1 virus counter here."),
            )),
            yes: Branch::new(SelectionLabel::Answer, |g| g.change_virus(1)).paying_ability(1),
            no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
        })
    })],
    ..Definition::EMPTY
};

pub(crate) const fn paid_install<const PRICE: i16>() -> Definition {
    Definition {
        abilities: const {
            &[action(
                Cost::Pay(PRICE),
                &[Effect::Runner(RunnerEffect::DiscountInstall {
                    review_target: false,
                    cards: crate::selection::GripInstall::Programs,
                    amount: 0,
                })],
                |_| Offer {
                    badge: Badge::Hidden,
                    quote_credits: false,
                    ..Offer::new(Key("Install a program from your grip"))
                },
            )
            .once()]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const CLOT: Definition = Definition {
    modifiers: &[Modifier::BlockFastScore],
    triggers: &[on(Event::Purged, Effect::TrashSelf)],
    ..Definition::EMPTY
};

const PAINT_FEE: i16 = 2;
const PAINTERS: &[Reaction] =
    &[
        Reaction::optional(Event::EncounteredIce, |g| g.ability_credits() >= PAINT_FEE)
            .only_if(|g| !g.used()),
    ];

fn paint_ice(g: &mut dyn crate::behavior::Actions, class: Class) -> crate::behavior::Result {
    g.mark_used()?;
    g.queue(&[Effect::Runner(RunnerEffect::AddEncounterSubtype(class))])
}

fn paint(label: &'static Text, resolve: crate::behavior::Handler) -> Decision {
    Decision::Choose(Choice {
        side: Side::Runner,
        prompt: Prompt::Message(Text::Join(&Number("Pay {0}₡", PAINT_FEE as i32), label)),
        yes: Branch::new(SelectionLabel::Answer, resolve).paying_ability(PAINT_FEE),
        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
    })
}

pub(crate) const DEEP_THOUGHT: Definition = Definition {
    reactions: &[
        Reaction::fixed(Event::SuccessfulRd),
        Reaction::when(Event::TurnStarted, |g| g.viruses() >= 3),
    ],
    triggers: &[
        on(Event::SuccessfulRd, Effect::AddVirus(1)),
        when(Event::TurnStarted, |_| {
            Decision::Choose(Choice {
                side: Side::Runner,
                prompt: Prompt::Message(Key("Look at the top card")),
                yes: Branch::new(SelectionLabel::Answer, |g| {
                    g.runner_look(Side::Corp);
                    Ok(())
                }),
                no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
            })
        }),
    ],
    ..Definition::EMPTY
};

const MOVE: &[crate::Ability] = &[click(&[Effect::Runner(RunnerEffect::MoveHost)], |_| Offer {
    badge: Badge::Verb(Key("Host")),
    ..Offer::new(Key("Choose a new host"))
})
.requires(Requirement::MoveHost)];

pub(crate) const BISHOP: Definition = Definition {
    abilities: MOVE,
    host_move: Some(|m| !m.occupied && m.from.is_none_or(|f| f.central != m.to.central)),
    modify_strength: Some(|t| if t.host { -2 } else { 0 }),
    ..Definition::EMPTY
};

const fn exchange(target: crate::run::Restriction) -> Definition {
    Definition {
        breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
        breaker_target: Some(target),
        abilities: const {
            &[crate::Ability::swap_program(Program::Deva, 2, |_| Offer {
                cost: Some(Number("{0}₡", 2)),
                ..Offer::new(Key("Swap"))
            })]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn reveal_draw<const PRICE: i16>() -> Definition {
    Definition {
        requires: &[crate::Condition::SuccessfulHq],
        reactions: const {
            &[Reaction::optional(Event::CorpCardDrawn, |g| {
                g.ability_credits() >= PRICE
            })]
        },
        triggers: const {
            &[crate::on_subject(Event::CorpCardDrawn, |target| {
                Effect::OfferRevealDraw {
                    target,
                    price: PRICE,
                }
            })]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn grip_breaker<const CARDS: u8>() -> Definition {
    Definition {
        breaker: Some(fixed(Class::Any, 0, 0, 0, 0)),
        modifiers: const {
            &[
                Modifier::ManualBreak(Interface::new(InterfaceCost::TrashGrip(1), 1)),
                Modifier::ManualPump(Interface::new(InterfaceCost::TrashGrip(CARDS), 2)),
            ]
        },
        ..Definition::EMPTY
    }
}

const HEAP_INSTALL: &[crate::Trigger] = &[on(
    Event::EncounterFromHeap,
    Effect::Runner(RunnerEffect::OfferHeapProgram),
)];

const fn on_encounter_in_heap(matching: fn(&dyn crate::reactions::Facts) -> bool) -> Reaction {
    Reaction::optional(Event::EncounterFromHeap, |g| g.playable_from_heap()).only_if(matching)
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "baba_yaga",
        &Definition {
            program_host: Some(ProgramHost {
                accepts: |id| id.card().has_subtype("icebreaker") && !id.card().has_subtype("ai"),
                ..ProgramHost::ANY
            }),
            modifiers: &[Modifier::CopyHostedBreakers],
            ..Definition::EMPTY
        },
    ),
    ("faust", &grip_breaker::<1>()),
    (
        "endless_hunger",
        &Definition {
            modifiers: &[Modifier::ManualBreak(Interface {
                end_run_only: true,
                ..Interface::new(InterfaceCost::TrashInstalled, 1)
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "blackat",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 0, 0, 0, 0)),
            modifiers: &[
                Modifier::ManualBreak(Interface {
                    with_stealth: Some(3),
                    ..Interface::new(InterfaceCost::Credits(1), 1)
                }),
                Modifier::ManualPump(Interface {
                    with_stealth: Some(2),
                    ..Interface::new(InterfaceCost::Credits(2), 1)
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "paperclip",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 0, 0, 0, 0)),
            modifiers: &[Modifier::BoostAndBreak { fixed: None }],
            reactions: &[on_encounter_in_heap(|g| g.encountering_subtype("barrier"))],
            triggers: HEAP_INSTALL,
            ..Definition::EMPTY
        },
    ),
    (
        "mkultra",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 0, 0, 0, 0)),
            modifiers: &[Modifier::BoostAndBreak {
                fixed: Some((3, 2)),
            }],
            reactions: &[on_encounter_in_heap(|g| g.encountering_subtype("sentry"))],
            triggers: HEAP_INSTALL,
            ..Definition::EMPTY
        },
    ),
    (
        "black_orchestra",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 0, 0, 0, 0)),
            modifiers: &[Modifier::BoostAndBreak {
                fixed: Some((3, 2)),
            }],
            reactions: &[on_encounter_in_heap(|g| {
                g.encountering_subtype("code gate")
            })],
            triggers: HEAP_INSTALL,
            ..Definition::EMPTY
        },
    ),
    (
        "customized_secretary",
        &Definition {
            storage: Some(crate::selection::Storage {
                batch: Some(crate::selection::StorageBatch {
                    area: crate::selection::BatchArea::Reveal(5),
                    limit: 5,
                    prompt: Key("Host"),
                    hint: |_| None,
                    decline: |_| Key("Done"),
                    group: Some("Host"),
                    focus: true,
                    resolve: |set| {
                        set.host()?;
                        set.shuffle();
                        Ok(())
                    },
                }),
                ..crate::selection::Storage::PROGRAMS
            }),
            triggers: &[on(
                Event::Installed,
                Effect::Runner(RunnerEffect::SelectForStorage),
            )],
            abilities: &[click(
                &[Effect::Runner(RunnerEffect::InstallHostedProgram)],
                |_| Offer {
                    badge: Badge::Verb(Key("Install")),
                    ..Offer::new(Key("Install a hosted program"))
                },
            )
            .requires(Requirement::InstallHostedProgram)],
            ..Definition::EMPTY
        },
    ),
    (
        "houdini",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            modifiers: &[
                Modifier::RunLongStrength,
                Modifier::MixedStealthPump {
                    fixed: Some((2, 4)),
                },
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "blackstone",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 0, 0)),
            modifiers: &[
                Modifier::RunLongStrength,
                Modifier::MixedStealthPump {
                    fixed: Some((3, 4)),
                },
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "fawkes",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 0, 0)),
            modifiers: &[
                Modifier::RunLongStrength,
                Modifier::MixedStealthPump { fixed: None },
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "grappling_hook",
        &Definition {
            abilities: &[encounter(
                Cost::TrashAndPay(0),
                Encounter::BreakExcept,
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Break all but 1 subroutine"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "harbinger",
        &Definition {
            modifiers: &[Modifier::TurnDownOnTrash],
            ..Definition::EMPTY
        },
    ),
    (
        "ika",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 2, 2, 3)),
            breaker_target: Some(|t| {
                (!t.on_host()).then_some("Only on the ice hosting this card.")
            }),
            host_move: Some(|_| true),
            abilities: &[crate::Ability::rehost_ice(2, |_| Offer {
                cost: Some(Text::Number("Pay {0}₡", 2)),
                ..Offer::new(Key("Choose a new host"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "llds_energy_regulator",
        &Definition {
            modifiers: &[Modifier::ProtectHardwareFor(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "panchatantra",
        &Definition {
            decline_encounter: true,
            reactions: &[Reaction::when(Event::EncounteredIce, |g| !g.used())],
            triggers: &[crate::on_subject(
                Event::EncounteredIce,
                Effect::OfferRunSubtype,
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "inversificator",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            reactions: &[Reaction::when(Event::PassedIce, |g| {
                !g.used() && g.fully_broken_by_source()
            })],
            triggers: &[crate::on_subject(Event::PassedIce, |ice| Effect::OnPass {
                ice,
                offer: crate::selection::Passing::SwapOnce,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "persephone",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 1, 1, 1)),
            reactions: &[Reaction::when(Event::PassedIce, |g| {
                g.encountering_subtype("sentry") && g.has_stack()
            })],
            triggers: &[crate::on_subject(Event::PassedIce, |ice| Effect::OnPass {
                ice,
                offer: crate::selection::Passing::MillForFired,
            })],
            ..Definition::EMPTY
        },
    ),
    ("bug", &reveal_draw::<2>()),
    (
        "wari",
        &Definition {
            triggers: &[when(Event::FirstHqSuccess, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::steps(
                        SelectionLabel::AnswerTerms {
                            effect: &Key("Expose"),
                            cost: &Key("Trash this card"),
                        },
                        &[
                            Effect::TrashSourceAsCost,
                            Effect::Predict(crate::selection::Prediction::NameClass),
                        ],
                    ),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "rng_key",
        &Definition {
            reactions: &[Reaction::when(Event::PredictedAccess, |g| {
                g.made_prediction()
            })],
            triggers: &[
                on(
                    Event::FirstHqOrRdSuccess,
                    Effect::Predict(crate::selection::Prediction::Number(25)),
                ),
                crate::on_subject(Event::PredictedAccess, |uid| {
                    Effect::Predict(crate::selection::Prediction::CheckAccess(uid))
                }),
                when(Event::PredictionMatched, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Source,
                        yes: Branch::named_choice(
                            "gain",
                            Number("Gain {0} credits", 3),
                            &[Effect::Gain(3)],
                        ),
                        no: Branch::named_choice(
                            "draw",
                            Number("Draw {0} cards", 2),
                            &[Effect::Draw(2)],
                        ),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "disrupter",
        &Definition {
            triggers: &[when(Event::BeforeTrace, |ctx| {
                let Some(base) = ctx.trace_base else {
                    return Decision::Done;
                };
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Number("Trace {0}", i32::from(base))),
                    yes: Branch::new(
                        SelectionLabel::ConfirmCost {
                            effect: Number("Trace {0}", 0),
                            cost: Key("Trash this card"),
                        },
                        |g| g.queue(&[Effect::SetTraceBase(0), Effect::TrashSourceAsCost]),
                    ),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "exer",
        &Definition {
            modifiers: &[Modifier::ExtraBreach(Target::Rd, 1)],
            triggers: &[on(Event::Purged, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "surfer",
        &Definition {
            abilities: &[encounter(
                Cost::Pay(2),
                Encounter::SwapAdjacent(Class::Barrier),
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Swap"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "trope",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::Runner(RunnerEffect::Power(1))),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| {
                        // The source leaves play and loses its counters before
                        // the heap selection may be presented.
                        let count = g.count(Count::SourcePower).clamp(0, i16::from(u8::MAX)) as u8;
                        g.queue(&[Effect::RunnerPile(crate::selection::RunnerPile::Recycle(
                            count,
                        ))])?;
                        g.remove_from_game(crate::Removal::Cleanup)
                    })
                }),
            ],
            abilities: &[action(Cost::Click(1), &[], |_| Offer {
                badge: Badge::Verb(Key("Shuffle")),
                quick: Some(Quick::RemoveSelf),
                ..Offer::new(Key("Shuffle into stack"))
            })
            .pay_extra(&crate::ability::ExtraCost {
                label: Key("Remove from game"),
                effects: &[Effect::Resolve(Event::Activated)],
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "false_echo",
        &Definition {
            triggers: &[crate::on_subject(Event::PassedUnrezzed, |ice| {
                Effect::OnPass {
                    ice,
                    offer: crate::selection::Passing::TrashToForceRez,
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "copycat",
        &Definition {
            triggers: &[crate::on_subject(Event::PassedWithRezzedCopy, |ice| {
                Effect::OnPass {
                    ice,
                    offer: crate::selection::Passing::TrashForCopy,
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "analog_dreamers",
        &rd_run(Instead::ShuffleUnadvancedRoot, false),
    ),
    ("keyhole", &rd_run(Instead::TrashTopRd(3), true)),
    (
        "expert_schedule_analyzer",
        &Definition {
            abilities: &[click(
                &[Effect::StartRun(Run {
                    target: Target::Hq,
                    ..Run::ANY
                })],
                |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(Key("Run HQ"))
                },
            )],
            run_notes: crate::RunNotes {
                instead: Some(Instead::RevealHq),
                ..crate::RunNotes::STANDARD
            },
            ..Definition::EMPTY
        },
    ),
    (
        "equivocation",
        &Definition {
            reactions: &[Reaction::when(Event::SuccessfulRd, |g| g.rd_size() > 0)],
            triggers: &[
                when(Event::SuccessfulRd, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Reveal the top card of R&D?")),
                        yes: Branch::new(SelectionLabel::Answer, |g| {
                            g.queue(&[Effect::RevealRd(1), Effect::Resolve(Event::AfterReveal)])
                        }),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
                when(Event::AfterReveal, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Have the Corp draw 1 card?")),
                        yes: Branch::new(SelectionLabel::Answer, |g| {
                            g.queue(&[Effect::DrawFor(Side::Corp, 1)])
                        }),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "misdirection",
        &Definition {
            abilities: &[action(Cost::Click(2), &[], |_| Offer {
                badge: Badge::Hidden,
                ..Offer::new(Key("Remove tags"))
            })
            .pay_extra(&crate::ability::ExtraCost {
                effects: &[Effect::ChooseTags(crate::selection::TagOffer::PayToRemove)],
                label: Key("1₡ per tag"),
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "tracker",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::OptionalRunTarget),
            )],
            abilities: &[action(
                Cost::ClickThenPay(2),
                &[Effect::Runner(RunnerEffect::RunSelected(crate::Run {
                    stop_first_subroutine: true,
                    ..crate::Run::ANY
                }))],
                |_| Offer {
                    badge: Badge::Verb(Key("Run")),
                    quick: Some(crate::ability::Quick::Pay),
                    ..Offer::new(Key("Make a run"))
                },
            )
            .requires(crate::ability::Requirement::SelectedServer)],
            ..Definition::EMPTY
        },
    ),
    (
        "chameleon",
        &Definition {
            triggers: &[
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::DeclareClass([
                        Class::Barrier,
                        Class::CodeGate,
                        Class::Sentry,
                    ])),
                ),
                on(
                    Event::DiscardEnded,
                    Effect::Runner(RunnerEffect::ReturnSelfToGrip),
                ),
            ],
            abilities: &[encounter(
                Cost::Pay(1),
                Encounter::BreakType {
                    class: crate::ability::BreakClasses::Declared,
                    count: 1,
                },
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Break {0}", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "diwan",
        &Definition {
            modifiers: &[Modifier::DesignatedInstallTax(1)],
            triggers: &[
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::DesignateServer(
                        crate::selection::Designation::Choice,
                    )),
                ),
                on(Event::Purged, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "davinci",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            triggers: &[on(
                Event::SuccessfulRun,
                Effect::Runner(RunnerEffect::Power(1)),
            )],
            abilities: &[crate::ability::cash_out(
                Cost::TrashAndPay(0),
                |p| Effect::Runner(RunnerEffect::FreeGripInstall(p.power)),
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Choose a card to install"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sadyojata",
        &exchange(|t| (t.subtype_count() < 3).then_some("Breaking is prevented.")),
    ),
    (
        "vamadeva",
        &exchange(|t| (t.subroutine_count() != 1).then_some("Breaking is prevented.")),
    ),
    (
        "aghora",
        &exchange(|t| (t.printed_cost() < 5).then_some("Breaking is prevented.")),
    ),
    (
        "brahman",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 2, 2, 1)),
            triggers: &[on(
                Event::EncounterEndedAfterBreak,
                Effect::Runner(RunnerEffect::StackInstalled(Program::NonVirus)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "djinn",
        &Definition {
            program_host: Some(ProgramHost {
                accepts: |p| !p.card().has_subtype("icebreaker"),
                capacity: 3,
                ..ProgramHost::FREE_MEMORY
            }),
            abilities: &[action(
                Cost::ClickThenPay(1),
                &[Effect::Runner(RunnerEffect::SearchToGrip(
                    crate::selection::Program::Virus,
                ))],
                |_| Offer {
                    badge: Badge::Verb(Key("Virus")),
                    quick: Some(crate::ability::Quick::Pay),
                    ..Offer::new(Text::Nested("Search your stack for a {0}", "Virus", None))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "scheherazade",
        &Definition {
            program_host: Some(ProgramHost::ANY),
            triggers: &[on(Event::HostedProgramInstalled, Effect::Gain(1))],
            reactions: &[Reaction::fixed(Event::HostedProgramInstalled)],
            ..Definition::EMPTY
        },
    ),
    (
        "progenitor",
        &Definition {
            program_host: Some(ProgramHost {
                accepts: |p| p.card().has_subtype("virus"),
                slots: 1,
                protected_virus: 1,
                ..ProgramHost::FREE_MEMORY
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "leprechaun",
        &Definition {
            program_host: Some(ProgramHost {
                slots: 2,
                ..ProgramHost::FREE_MEMORY
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "dhegdheer",
        &Definition {
            program_host: Some(ProgramHost {
                slots: 1,
                discount: 1,
                ..ProgramHost::FREE_MEMORY
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "algernon",
        &Definition {
            reactions: &[
                Reaction::optional(Event::TurnStarted, |g| g.ability_credits() >= 2),
                Reaction::when(Event::DelayedTurnEnd, |g| {
                    g.used() && !g.successful_this_turn()
                }),
            ],
            triggers: &[
                when(Event::TurnStarted, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Source,
                        yes: Branch::new(
                            SelectionLabel::AnswerTerms {
                                effect: &Key("Gain 1 click"),
                                cost: &Number("Pay {0}₡", 2),
                            },
                            |g| {
                                g.mark_used()?;
                                g.queue(&[Effect::DelayUntilTurnEnd])?;
                                g.gain_clicks(Side::Runner, 1)
                            },
                        )
                        .paying_ability(2),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
                on(Event::DelayedTurnEnd, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "paintbrush",
        &Definition {
            abilities: &[click(&[Effect::Runner(RunnerEffect::PaintIce)], |_| {
                Offer {
                    label: Label::Brief,
                    badge: Badge::Verb(Key("Subtype")),
                    ..Offer::new(Key("Choose ice"))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    ("savoir_faire", &paid_install::<2>()),
    ("clot", &CLOT),
    (
        "sneakdoor_beta",
        &Definition {
            abilities: &[click(
                &[Effect::StartRun(Run {
                    target: Target::Archives,
                    success_server: Some(crate::Central::Hq),
                    ..Run::ANY
                })],
                |_| Offer {
                    label: Label::Brief,
                    ..Offer::new(Key("Run Archives"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    ("deep_thought", &DEEP_THOUGHT),
    (
        "laamb",
        &Definition {
            decline_encounter: true,
            breaker: Some(unlimited(Class::Barrier, 2, 3, 6)),
            reactions: PAINTERS,
            encounter_subtype_fee: Some(PAINT_FEE),
            triggers: &[when(Event::EncounteredIce, |_| {
                paint(&Key("barrier"), |g| paint_ice(g, Class::Barrier))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "engolo",
        &Definition {
            decline_encounter: true,
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 4)),
            reactions: PAINTERS,
            encounter_subtype_fee: Some(PAINT_FEE),
            triggers: &[when(Event::EncounteredIce, |_| {
                paint(&Key("code gate"), |g| paint_ice(g, Class::CodeGate))
            })],
            ..Definition::EMPTY
        },
    ),
    ("bishop", &BISHOP),
    (
        "rook",
        &Definition {
            abilities: MOVE,
            host_move: Some(|m| {
                !m.occupied
                    && (!m.on_ice
                        || m.from
                            .is_some_and(|f| f.server == m.to.server || f.index == m.to.index))
            }),
            modifiers: &[Modifier::HostServerRezTax(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "knight",
        &Definition {
            abilities: MOVE,
            host_move: Some(|m| {
                !m.occupied
                    && m.from
                        .is_none_or(|f| f.server != m.to.server || f.index.abs_diff(m.to.index) > 1)
            }),
            breaker: Some(fixed(Class::Any, 2, 1, 0, 0)),
            breaker_target: Some(|t| {
                (!t.on_host()).then_some("Only on the ice hosting this card.")
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "pawn",
        &Definition {
            ai: &[crate::ai::Hint::MoveInwardOnSuccess],
            abilities: MOVE,
            host_move: Some(|m| m.to.central && m.to.outermost),
            triggers: &[when(Event::SuccessfulRun, |_| {
                Decision::Apply(|g| {
                    if g.rehost_inward()? != crate::ice::HostMovement::Blocked {
                        return Ok(());
                    }
                    // Trash reactions resolve first, then look in grip and heap.
                    g.queue(&[Effect::Runner(RunnerEffect::InstallOtherProgramFree(
                        crate::selection::Program::Caissa,
                    ))])?;
                    g.trash_source()
                })
            })],
            reactions: &[Reaction::when(Event::SuccessfulRun, |g| g.host_is_ice())],
            ..Definition::EMPTY
        },
    ),
    (
        "cyber_cypher",
        &Definition {
            modifiers: &[Modifier::BreakAtDesignation("Only on the chosen server.")],
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            triggers: &[on(
                Event::Installed,
                Effect::Runner(RunnerEffect::DesignateServer(
                    crate::selection::Designation::Mode,
                )),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "egret",
        &Definition {
            modifiers: &[
                Modifier::HostIce,
                Modifier::HostRezzedIce,
                Modifier::HostGrantsSubtype(Class::Barrier),
                Modifier::HostGrantsSubtype(Class::CodeGate),
                Modifier::HostGrantsSubtype(Class::Sentry),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "takobi",
        &Definition {
            triggers: &[when(Event::FullBreakObserved, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Wrapped(
                        "+{0}",
                        &Text::Count("{n} power counter", 1),
                    )),
                    yes: Branch::new(SelectionLabel::Answer, |g| {
                        g.queue(&[Effect::Runner(RunnerEffect::Power(1))])
                    }),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            abilities: &[encounter(
                Cost::Power(2),
                Encounter::BoostBreaker {
                    amount: 3,
                    allow_ai: false,
                },
                |_| Offer::new(Number("+{0} strength", 3)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "plague",
        &Definition {
            reactions: &[Reaction::when(Event::SuccessfulRun, |g| {
                g.at_designated_server()
            })],
            triggers: &[
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::DesignateServer(
                        crate::selection::Designation::Choice,
                    )),
                ),
                when(Event::SuccessfulRun, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Text::Wrapped(
                            "+{0}",
                            &Text::Count("{n} virus counters", 2),
                        )),
                        yes: Branch::new(SelectionLabel::Answer, |g| g.change_virus(2)),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "puffer",
        &Definition {
            modifiers: &[Modifier::MemoryPerPower(1)],
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 1)),
            strength: Some(|p| p.power()),
            abilities: &[click(&[Effect::Runner(RunnerEffect::AdjustPower)], |_| {
                Offer {
                    badge: Badge::Verb(Key("Counter")),
                    ..Offer::new(Key("Power counters"))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "parasite",
        &Definition {
            modifiers: &[
                Modifier::HostIce,
                Modifier::HostRezzedIce,
                Modifier::TrashHostAtStrength(0),
            ],
            modify_strength: Some(|t| if t.host { -t.viruses } else { 0 }),
            triggers: &[
                on(
                    Event::HostThreshold,
                    Effect::Runner(RunnerEffect::CheckHost),
                ),
                on(Event::TurnStarted, Effect::AddVirus(1)),
                on(Event::TurnStarted, Effect::Runner(RunnerEffect::CheckHost)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "trypano",
        &Definition {
            modifiers: &[Modifier::HostIce, Modifier::TrashHostAtViruses(5)],
            triggers: &[
                on(
                    Event::HostThreshold,
                    Effect::Runner(RunnerEffect::CheckHost),
                ),
                when(Event::TurnStarted, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Text::Wrapped(
                            "+{0}",
                            &Text::Count("{n} virus counter", 1),
                        )),
                        yes: Branch::new(SelectionLabel::Answer, |g| {
                            g.change_virus(1)?;
                            g.queue(&[Effect::Runner(RunnerEffect::CheckHost)])
                        }),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "incubator",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::AddVirus(1))],
            abilities: &[crate::ability::cash_out(
                Cost::ClickAndTrash(1),
                |c| Effect::Runner(RunnerEffect::TransferViruses(c.physical_viruses)),
                |_| Offer {
                    quick: Some(Quick::Trash),
                    badge: Badge::Verb(Key("Move")),
                    ..Offer::new(Key("Move virus counters"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "imp",
        &Definition {
            triggers: &[crate::shared::fixed_install(Effect::AddVirus(2))],
            modifiers: &[Modifier::AccessTrashWithVirus],
            ..Definition::EMPTY
        },
    ),
    (
        "hemorrhage",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            triggers: &[on(Event::SuccessfulRun, Effect::AddVirus(1))],
            abilities: &[action(
                Cost::ClickVirus(2),
                &[Effect::Corp(CorpEffect::TrashFromHand)],
                |_| Offer {
                    quick: Some(Quick::Spend),
                    badge: Badge::Verb(Text::Spaced(&Key("HQ"), &Text::Opaque("{0}", "−1"))),
                    ..Offer::new(Key("Trash from HQ"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "yusuf",
        &Definition {
            triggers: &[GROW_VIRUS],
            abilities: &[
                encounter(
                    Cost::AnyInstalledVirus,
                    Encounter::BreakType {
                        class: crate::ability::BreakClasses::Fixed(Class::Barrier),
                        count: 1,
                    },
                    |_| Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Number("Break {0}", 1))
                    },
                )
                .identified(0),
                action(
                    Cost::AnyInstalledVirus,
                    &[Effect::Runner(RunnerEffect::Boost(1))],
                    |_| Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Number("+{0} strength", 1))
                    },
                )
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "musaazi",
        &Definition {
            triggers: &[GROW_VIRUS],
            abilities: &[
                encounter(
                    Cost::AnyInstalledVirus,
                    Encounter::BreakType {
                        class: crate::ability::BreakClasses::Fixed(Class::Sentry),
                        count: 1,
                    },
                    |_| Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Number("Break {0}", 1))
                    },
                )
                .identified(0),
                action(
                    Cost::AnyInstalledVirus,
                    &[Effect::Runner(RunnerEffect::Boost(1))],
                    |_| Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Number("+{0} strength", 1))
                    },
                )
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "hivemind",
        &Definition {
            modifiers: &[Modifier::SharesViruses],
            triggers: &[crate::shared::fixed_install(Effect::AddVirus(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "aumakua",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 0, 0)),
            strength: Some(|p| p.viruses()),
            triggers: &[
                on(Event::Exposed, Effect::AddVirus(1)),
                on(Event::CleanBreach, Effect::AddVirus(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "snitch",
        &Definition {
            reactions: &[Reaction::when(Event::ApproachUnrezzedIce, |g| {
                g.unused_in_run()
            })],
            triggers: &[
                when(Event::ApproachUnrezzedIce, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Expose")),
                        yes: Branch::new(SelectionLabel::Answer, |g| {
                            g.queue(&[Effect::Runner(RunnerEffect::ExposeApproached)])
                        }),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
                when(Event::ExposureFinished, |g| {
                    if !g.can_jack_out {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Jack out")),
                        yes: Branch::new(SelectionLabel::Answer, |g| {
                            g.queue(&[Effect::Runner(RunnerEffect::JackOut)])
                        }),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "consume",
        &Definition {
            triggers: &[on(Event::RunnerTrashedCorp, Effect::OptionalVirus(1))],
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::ConvertVirus(2))], |p| {
                    Offer::new(Number("Gain {0} credits", 2 * i32::from(p.viruses)))
                })
                .requires(crate::ability::Requirement::Virus(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "gravedigger",
        &Definition {
            triggers: &[on(Event::InstalledCorpTrashed, Effect::AddVirus(1))],
            abilities: &[action(Cost::ClickVirus(1), &[Effect::TrashTopRd], |_| {
                Offer {
                    quick: Some(Quick::Spend),
                    badge: Badge::Verb(Text::Spaced(&Key("R&D"), &Text::Opaque("{0}", "−1"))),
                    ..Offer::new(Key("Trash the top card of R&D"))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "bankroll",
        &Definition {
            triggers: &[crate::Trigger::preview(
                Event::SuccessfulRun,
                crate::TurnQuestion::Instruction(Effect::Load(1)),
                |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Text::Nested("+{0}", "{0}₡", Some(1))),
                        yes: Branch::new(SelectionLabel::Answer, |g| g.queue(&[Effect::Load(1)])),
                        no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                    })
                },
            )],
            abilities: &[crate::ability::cash_out(
                Cost::TrashAndPay(0),
                |p| Effect::Gain(p.credits),
                |p| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Gain {0} credits", p.credits.into()))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "hyperdriver",
        &Definition {
            ai: &[crate::ai::Hint::RemoveForClicks(HYPERDRIVER_CLICKS)],
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        SelectionLabel::AnswerTerms {
                            effect: &Number("Gain {0} clicks", HYPERDRIVER_CLICKS as i32),
                            cost: &Key("Remove from game"),
                        },
                        |g| {
                            g.remove_from_game(crate::Removal::Cleanup)?;
                            g.gain_clicks(Side::Runner, HYPERDRIVER_CLICKS)
                        },
                    ),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "crescentus",
        &Definition {
            abilities: &[encounter(
                Cost::TrashAndPay(0),
                Encounter::DerezAfterFullBreak,
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Derez"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ixodidae",
        &Definition {
            modifiers: &[Modifier::CorpLossReward(1)],
            triggers: &[on(Event::Purged, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "gorman_drip_v1",
        &Definition {
            triggers: &[on(Event::CorpBasicCreditOrDraw, Effect::AddVirus(1))],
            abilities: &[click(
                &[Effect::Runner(RunnerEffect::CashInVirus(1))],
                |p| Offer {
                    quick: Some(Quick::Trash),
                    ..Offer::gain(p.viruses.into())
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "tapwrm",
        &Definition {
            requires: &[Condition::AnyCentral("Successful run")],
            triggers: &[
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, g.context().stats.corp_credits / 5))
                }),
                on(Event::Purged, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "kyuban",
        &Definition {
            modifiers: &[Modifier::HostIce],
            triggers: &[on(Event::HostPassed, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "pheromones",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::HqRun,
            reactions: &[Reaction::fixed(Event::SuccessfulHq)],
            bonuses: Bonuses {
                recurring: Some(crate::bonuses::Recurring {
                    amount: crate::bonuses::Balance::Virus,
                    accepts: |s| matches!(s, Spend::Run { hq: true, .. }),
                }),
                ..Bonuses::NONE
            },
            triggers: &[on(Event::SuccessfulHq, Effect::AddVirus(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "medium",
        &Definition {
            triggers: &[
                on(Event::SuccessfulRd, Effect::AddVirus(1)),
                on(
                    Event::RdAccessCount,
                    Effect::Runner(RunnerEffect::ExtraAccessPerVirus),
                ),
            ],
            reactions: &[
                Reaction::fixed(Event::SuccessfulRd),
                Reaction::when(Event::RdAccessCount, |g| g.viruses() > 1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "nerve_agent",
        &Definition {
            triggers: &[
                on(Event::SuccessfulHq, Effect::AddVirus(1)),
                on(
                    Event::HqAccessCount,
                    Effect::Runner(RunnerEffect::ExtraAccessPerVirus),
                ),
            ],
            reactions: &[
                Reaction::fixed(Event::SuccessfulHq),
                Reaction::when(Event::HqAccessCount, |g| g.viruses() > 1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "nyashia",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(
                    Event::RdBreach,
                    Effect::Runner(RunnerEffect::ExtraAccessForPower(1)),
                ),
            ],
            reactions: &[Reaction::when(Event::RdBreach, |g| g.power() > 0)],
            ..Definition::EMPTY
        },
    ),
    (
        "upya",
        &Definition {
            triggers: &[on(Event::SuccessfulRd, Effect::OptionalPower(1))],
            abilities: &[
                action(Cost::ClickPower(3), &[Effect::GainClicks(2)], |_| Offer {
                    quick: Some(Quick::Spend),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Gain {0} clicks", 2))
                })
                .once(),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dai_v",
        &Definition {
            breaker: Some(fixed(Class::Any, 0, 0, 1, 1)),
            abilities: &[encounter(Cost::Stealth(2), Encounter::Sweep, |_| Offer {
                badge: Badge::Hidden,
                ..Offer::new(Key("Break all subroutines"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "switchblade",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 0, 0, 0, 0)),
            modifiers: &[Modifier::StealthPump(7)],
            pump_order: Some(0),
            abilities: &[encounter(
                Cost::Stealth(1),
                Encounter::Interface(BreakLimit::Any),
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Break any number"))
                },
            )
            .ordered(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "atman",
        &Definition {
            breaker: Some(Breaker {
                target_strength: crate::ice::StrengthRule::Exact,
                ..fixed(Class::Any, 1, 1, 0, 0)
            }),
            triggers: &[on(Event::Installed, Effect::Runner(RunnerEffect::BuyPower))],
            power_purchase: Some(crate::ice::PowerPurchase {
                prompt: "Pay for power counters",
                suggest: exact_power,
            }),
            strength: Some(|p| p.power()),
            ..Definition::EMPTY
        },
    ),
    (
        "mammon",
        &Definition {
            breaker: Some(Breaker {
                payment: BreakPayment::Power(1),
                ..fixed(Class::Any, 0, 1, 2, 2)
            }),
            triggers: &[
                on(Event::TurnStarted, Effect::Runner(RunnerEffect::BuyPower)),
                when(Event::DiscardEnded, |ctx| {
                    if ctx.power > 0 {
                        Decision::Apply(|g| g.queue(&[Effect::ClearPower]))
                    } else {
                        Decision::Done
                    }
                }),
            ],
            power_purchase: Some(crate::ice::PowerPurchase {
                prompt: "Power counters",
                suggest: temporary_power,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "femme_fatale",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 1)),
            triggers: &[on(Event::Installed, Effect::Runner(RunnerEffect::MarkIce))],
            bypass: Some(crate::ice::Bypass {
                decline: Some(crate::ice::JointDecline::Plain),
                subtypes: &[],
                target: crate::ice::BypassTarget::ChosenIce,
                once: false,
                cost: crate::ice::BypassCost::PerSubroutine(1),
                prompt: crate::ice::BypassPrompt::AmountAndIce("Pay {0}₡ to bypass {1}?"),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "saker",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 2)),
            abilities: &[returning(Class::Barrier)],
            ..Definition::EMPTY
        },
    ),
    (
        "golden",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 2, 2, 4)),
            abilities: &[returning(Class::Sentry)],
            ..Definition::EMPTY
        },
    ),
    (
        "peregrine",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 3, 3)),
            abilities: &[returning(Class::CodeGate)],
            ..Definition::EMPTY
        },
    ),
    (
        "wyrm",
        &Definition {
            breaker: Some(Breaker {
                target_strength: crate::ice::StrengthRule::Maximum(0),
                ..fixed(Class::Any, 3, 1, 1, 1)
            }),
            abilities: &[encounter(
                Cost::Pay(1),
                Encounter::WeakenIfStrong(1),
                |_| Offer {
                    cue: Some("weaken"),
                    badge: Badge::Verb(Key("Weaken")),
                    ..Offer::new(Number("This ice gets −{0} strength this encounter", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "d4v1d",
        &Definition {
            triggers: &[crate::shared::fixed_install(Effect::Runner(
                RunnerEffect::Power(3),
            ))],
            abilities: &[encounter(
                Cost::Power(1),
                Encounter::ManualBreak(|_, strength| strength >= 5),
                |_| Offer {
                    badge: Badge::Hidden,
                    cost: Some(Text::Count("{n} power counter", 1)),
                    ..Offer::new(Key("Break 1"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "datasucker",
        &Definition {
            abilities: &[crate::shared::WEAKEN.requires(Requirement::InstalledIce)],
            ..crate::shared::VIRUS_WEAKENER
        },
    ),
    (
        "cache",
        &Definition {
            triggers: &[crate::shared::fixed_install(Effect::AddVirus(3))],
            abilities: &[action(Cost::Virus(1), &[Effect::Gain(1)], |_| Offer {
                quick: Some(Quick::SpendForCredits),
                blocked_at_ice: Some(crate::ability::QuickTarget::Encounter),
                ..Offer::gain(1)
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "chakana",
        &Definition {
            triggers: &[on(Event::SuccessfulRd, Effect::AddVirus(1))],
            reactions: &[Reaction::fixed(Event::SuccessfulRd)],
            modifiers: &[Modifier::AdvancementAtVirus { count: 3, bonus: 1 }],
            ..Definition::EMPTY
        },
    ),
    (
        "reaver",
        &Definition {
            triggers: &[on(Event::FirstRigTrash, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "multithreader",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Program,
            bonuses: Bonuses::recurring(
                2,
                |usage| matches!(usage, Spend::Ability(id) if id.card().kind == trace7_catalog::Kind::Program),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "paricia",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::AssetTrash,
            bonuses: Bonuses::recurring(
                2,
                |usage| matches!(usage, Spend::Trash { target: Some(id), .. } if id.card().kind == trace7_catalog::Kind::Asset),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "collective_consciousness",
        &Definition {
            triggers: &[on(Event::IceRezzed, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "au_revoir",
        &Definition {
            triggers: &[on(Event::JackedOut, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "origami",
        &Definition {
            modifiers: &[Modifier::HandPerCopy(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "lamprey",
        &Definition {
            triggers: &[
                on(Event::SuccessfulHq, Effect::GainFor(Side::Corp, -1)),
                on(Event::Purged, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "abagnale",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 2)),
            abilities: &[escape(Class::CodeGate)],
            ..Definition::EMPTY
        },
    ),
    (
        "demara",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 2, 3)),
            abilities: &[escape(Class::Barrier)],
            ..Definition::EMPTY
        },
    ),
    (
        "lustig",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 5)),
            abilities: &[escape(Class::Sentry)],
            ..Definition::EMPTY
        },
    ),
    (
        "flashbang",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 0, 0, 1, 1)),
            abilities: &[encounter(
                Cost::Pay(6),
                Encounter::Derez(Class::Sentry),
                |_| Offer {
                    badge: Badge::Hidden,
                    cost: Some(Number("Pay {0}₡", 6)),
                    ..Offer::new(Key("Derez"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "net_shield",
        &Definition {
            prevention: Some(|f| {
                (f.kind == Damage::Net && f.first && f.funds >= 1)
                    .then_some(Prevention::confirm(1, PreventionCost::Credits(1)))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "savant",
        &Definition {
            strength: Some(|p| p.unused_memory()),
            breaker: Some(Breaker {
                fixed_batch: true,
                ..fixed(Class::CodeGate, 2, 2, 0, 0)
            }),
            alternate_break: Some(crate::ice::Alternate {
                class: Class::Sentry,
                credits: 2,
                requires: |_| None,
            }),
            ..Definition::EMPTY
        },
    ),
    ("sage", &memory_breaker(Class::CodeGate)),
    ("adept", &memory_breaker(Class::Sentry)),
    (
        "crypsis",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            abilities: &[click(&[Effect::AddVirus(1)], |_| Offer {
                stores: Some("virus"),
                ..Offer::new(Key("Place 1 virus counter here."))
            })],
            triggers: &[when(Event::EncounterEndedAfterBreak, |p| {
                if p.viruses == 0 {
                    return Decision::Apply(|g| g.trash_source());
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        SelectionLabel::Mode {
                            id: "virus",
                            label: Key("Spend virus counter"),
                            terms: None,
                        },
                        |g| g.change_virus(-1),
                    ),
                    no: Branch::new(
                        SelectionLabel::Mode {
                            id: "trash",
                            label: Source("Trash {0}"),
                            terms: None,
                        },
                        |g| g.trash_source(),
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    ("darwin", &DARWIN),
    (
        "god_of_war",
        &Definition {
            breaker: Some(Breaker {
                payment: BreakPayment::Virus(1),
                ..fixed(Class::Any, 0, 1, 2, 1)
            }),
            triggers: &[when(Event::TurnStarted, |ctx| {
                if ctx.cannot_pay_tag {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Join(
                        &Key("Take 1 tag"),
                        &Text::Count("{n} virus counters", 2),
                    )),
                    yes: Branch::new(SelectionLabel::Answer, |g| {
                        g.unpreventable_tag(1)?;
                        g.change_virus(2)
                    }),
                    no: Branch::new(SelectionLabel::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "deus_x",
        &Definition {
            breaker: Some(Breaker {
                payment: BreakPayment::TrashSelf,
                ..unlimited(Class::Ap, 0, 0, 0)
            }),
            prevention: Some(DEUS_X),
            ..Definition::EMPTY
        },
    ),
    (
        "sharpshooter",
        &Definition {
            breaker: Some(Breaker {
                payment: BreakPayment::TrashSelf,
                ..unlimited(Class::Destroyer, 0, 1, 2)
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "alias",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 3)),
            breaker_target: Some(central_only),
            ..Definition::EMPTY
        },
    ),
    (
        "alpha",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            breaker_target: Some(|t| (!t.outermost()).then_some("Outermost")),
            ..Definition::EMPTY
        },
    ),
    (
        "amina",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 3, 2, 3)),
            turn_limits: &[TurnLimit::new("Refund", Usage::Source)],
            triggers: &[when(Event::FirstFullBreak, |ctx| {
                if ctx.stats.corp_credits > 0 {
                    Decision::Apply(|g| g.gain(Side::Corp, -1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "ankusa",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 1, 1, 1)),
            triggers: &[when(Event::FullBreak, |_| {
                Decision::Apply(|g| g.return_encountered_ice())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "aurora",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "battering_ram",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 1, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "berserker",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 0, 0)),
            reactions: &[Reaction::when(Event::EncounteredIce, |g| {
                g.encountering_subtype("barrier")
            })],
            triggers: &[when(Event::EncounteredIce, |_| {
                Decision::Apply(|g| {
                    let amount = g.count(Count::EncounterRows);
                    g.queue(&[Effect::Runner(RunnerEffect::EncounterBonus(amount))])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "breach",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 3, 2, 4)),
            breaker_target: Some(central_only),
            ..Definition::EMPTY
        },
    ),
    ("cerberus_cuj_0_h3", &cerberus(Class::Sentry)),
    ("cerberus_lady_h1", &cerberus(Class::Barrier)),
    ("cerberus_rex_h2", &cerberus(Class::CodeGate)),
    (
        "cloak",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::Icebreaker,
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "corroder",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "cradle",
        &Definition {
            breaker: Some(unlimited(Class::CodeGate, 2, 0, 0)),
            strength: Some(|p| -p.grip()),
            ..Definition::EMPTY
        },
    ),
    (
        "creeper",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 1, 1, 1)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    ("crowbar", &disposable(Class::CodeGate)),
    (
        "dagger",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 0, 0)),
            modifiers: &[Modifier::StealthPump(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "eater",
        &Definition {
            ai: &[crate::ai::Hint::BreakPreventsAccess],
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| g.prevent_access())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "force_of_nature",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 2, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "garrote",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "faerie",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 0, 1, 1, 1)),
            triggers: &[on(Event::EncounterEndedAfterBreak, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "gingerbread",
        &Definition {
            breaker: Some(fixed(Class::Tracer, 1, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "gordian_blade",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "gs_sherman_m3",
        &Definition {
            breaker: Some(unlimited(Class::Barrier, 2, 2, 3)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "gs_shrike_m2",
        &Definition {
            breaker: Some(unlimited(Class::Sentry, 2, 2, 3)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "gs_striker_m1",
        &Definition {
            breaker: Some(unlimited(Class::CodeGate, 2, 2, 3)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "inti",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "leviathan",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 3, 3, 3, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "magnum_opus",
        &Definition {
            abilities: &[click(&[Effect::Gain(2)], |_| Offer::gain(2)).income()],
            ..Definition::EMPTY
        },
    ),
    (
        "mass_driver",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 1, 1, 1)),
            triggers: &[when(Event::FullBreak, |_| {
                Decision::Apply(|g| g.skip_next_subroutines(3))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "maven",
        &Definition {
            breaker: Some(fixed(Class::Any, 2, 1, 0, 0)),
            strength: Some(|p| p.programs()),
            ..Definition::EMPTY
        },
    ),
    (
        "mimic",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "mongoose",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 2, 2, 2)),
            breaker_target: Some(|target| {
                target.broke_other_ice().then_some("Breaking is prevented.")
            }),
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| g.remember_encountered_ice())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "morning_star",
        &Definition {
            breaker: Some(unlimited(Class::Barrier, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "nanotk",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 2)),
            strength: Some(|p| p.attacked_ice()),
            ..Definition::EMPTY
        },
    ),
    (
        "nfr",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 0, 0)),
            strength: Some(|p| p.power()),
            triggers: &[on(Event::FullBreak, Effect::Runner(RunnerEffect::Power(1)))],
            ..Definition::EMPTY
        },
    ),
    (
        "ninja",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "omega",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            breaker_target: Some(|t| (!t.innermost()).then_some("Innermost")),
            ..Definition::EMPTY
        },
    ),
    (
        "overmind",
        &Definition {
            breaker: Some(power_break(Class::Any, 1)),
            ai: &[crate::ai::Hint::InstallPowerBy(OVERMIND_COUNTERS)],
            triggers: &[when(Event::Installed, |_| {
                Decision::Apply(|g| {
                    let counters = g.count(OVERMIND_COUNTERS).max(0);
                    g.queue(&[Effect::Runner(RunnerEffect::Power(counters))])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "passport",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 2)),
            breaker_target: Some(central_only),
            ..Definition::EMPTY
        },
    ),
    (
        "peacock",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "pipeline",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "refractor",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            modifiers: &[Modifier::StealthPump(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "sahasrara",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::ProgramOrHardwareInstall,
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Install(id) if id.card().kind == trace7_catalog::Kind::Program),
            ),
            ..Definition::EMPTY
        },
    ),
    ("shiv", &disposable(Class::Sentry)),
    (
        "snowball",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| g.add_run_strength(1))
            })],
            ..Definition::EMPTY
        },
    ),
    ("spike", &disposable(Class::Barrier)),
    (
        "study_guide",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            strength: Some(|p| p.power()),
            abilities: &[action(
                Cost::Pay(2),
                &[Effect::Runner(RunnerEffect::Power(1))],
                |_| Offer {
                    quick: Some(Quick::Pay),
                    badge: Badge::Verb(Key("+1 power")),
                    cue: Some("charge"),
                    stores: Some("power"),
                    ..Offer::new(Key("Add 1 power counter"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sunya",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 1, 0, 0)),
            strength: Some(|p| p.power()),
            triggers: &[on(Event::FullBreak, Effect::Runner(RunnerEffect::Power(1)))],
            ..Definition::EMPTY
        },
    ),
    (
        "torch",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "yog_0",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 0, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "tycoon",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 2, 2, 3)),
            triggers: &[when(Event::EncounterEndedAfterBreak, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, 2))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "zu_13_key_master",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
];

const DEUS_X: crate::prevention::Rule = |f| {
    (f.kind == Damage::Net).then_some(Prevention::new(
        f.remaining,
        PreventionCost::Trash,
        crate::prevention::Choice::TrashAmount,
    ))
};
