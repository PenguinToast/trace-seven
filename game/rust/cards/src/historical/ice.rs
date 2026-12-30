use crate::behavior::{
    Branch, Choice, Confirmation, Count, Damage::Net, Decision, Label, Prompt, when,
};
use crate::ice::{
    CopyScope, CoreOffer, ExtraRows, Hit, InstallFrom, Mode, OnDecline, Penalty, RowCount,
    Strength, Subroutine::*, Trash as TrashTarget, TrashChoice, TrashPrompt, pay_end,
};
use crate::shared::prelude::*;

const fn printed(rows: &'static [Subroutine]) -> Definition {
    Definition {
        ice: Some(ice(rows)),
        ..Definition::EMPTY
    }
}

const fn grail(rows: &'static [Subroutine], label: Text) -> Definition {
    Definition {
        triggers: const {
            &[on(
                Event::Encountered,
                Effect::Corp(CorpEffect::Batch(crate::orders::Batch::GrantFromHq {
                    class: crate::Class::Grail,
                    max: 2,
                })),
            )]
        },
        granted: Some(crate::ice::Row {
            label: crate::ice::RowLabel::Granted(label),
            instruction: rows[0],
        }),
        ..printed(rows)
    }
}

const fn bioroid(rows: &'static [Subroutine]) -> Definition {
    Definition {
        ice: Some(Ice {
            break_clicks: 1,
            ..ice(rows)
        }),
        ..Definition::EMPTY
    }
}

const fn trash_or_core(target: TrashTarget) -> Subroutine {
    Trash(TrashTarget {
        chooser: Side::Runner,
        alternative: TrashChoice::pay_or(
            OnDecline::Damage(crate::behavior::Damage::Core, 1),
            TrashPrompt::Installed,
        ),
        ..target
    })
}

const fn armored(rows: &'static [Subroutine]) -> Definition {
    Definition {
        advanceable: true,
        strength: Some(|p| p.advancement()),
        ..printed(rows)
    }
}

const fn double_bioroid(rows: &'static [Subroutine]) -> Definition {
    Definition {
        ice: Some(Ice {
            break_clicks: 2,
            break_count: 2,
            ..ice(rows)
        }),
        ..Definition::EMPTY
    }
}

const CORE: Subroutine = Damage(Hit::core(1));
const TAGGED_END: Subroutine = Subroutine::end_if(|g| g.tagged);
const TRASH_PROGRAM: Subroutine = Trash(TrashTarget::PROGRAM);
const TRASH_RESOURCE: Subroutine = Trash(TrashTarget::RESOURCE);
const TRASH_HARDWARE: Subroutine = Trash(TrashTarget::HARDWARE);
const TRASH_OWN: Subroutine = Trash(TrashTarget::OWN);
const TRASH_OWN_PROGRAM: Subroutine = Trash(TrashTarget::RUNNER_PROGRAM);
const STOP: Effect = Effect::Corp(CorpEffect::EndRun);
const fn ambush_ice(rows: &'static [Subroutine]) -> Definition {
    Definition {
        modifiers: &[Modifier::RevealFromRd],
        triggers: const { &[on(Event::AccessedOutsideArchives, Effect::EncounterCopy)] },
        ..printed(rows)
    }
}

const MOVE_INSTALLED: Subroutine = Resolve(&[selection(Selection::Installed { margin: 0 })]);
const GAIN_AND_END: Subroutine = Resolve(&[Effect::Gain(2), STOP]);

use crate::ice::{Pick as TargetCard, Risk};

const fn zed<const DAMAGE: u8>() -> Subroutine {
    Dynamic(Risk::Core(DAMAGE), |p| {
        p.broke_with_clicks()
            .then_some(Effect::Damage(Core, DAMAGE as u16))
    })
}

const fn variable(instruction: Subroutine, label: Text, count: RowCount) -> Definition {
    Definition {
        ice: Some(Ice {
            extra: Some(ExtraRows {
                instruction,
                label,
                count,
            }),
            ..ice(&[])
        }),
        ..Definition::EMPTY
    }
}

const fn per_grip_card(instruction: Subroutine, label: Text) -> Definition {
    Definition {
        triggers: const { &[crate::ice::EncounterRows::PerGripCard.trigger()] },
        granted: Some(crate::ice::Row {
            label: crate::ice::RowLabel::NamedGrant(label),
            instruction,
        }),
        ..printed(&[])
    }
}

const fn repeated_end(count: fn(&dyn Strength) -> usize) -> Definition {
    variable(EndRun, Key("End the run."), RowCount::Before(count))
}

const fn space(rows: &'static [Subroutine]) -> Definition {
    Definition {
        advanceable: true,
        ice: Some(Ice {
            rez_adjustment: Some(|p| -3 * p.advancement()),
            ..ice(rows)
        }),
        ..Definition::EMPTY
    }
}

use crate::ability::Text;
use crate::behavior::Damage::Core;
use crate::trace::Trace as Contest;

pub(crate) const fn advance_trace<const BASE: i16>() -> Definition {
    Definition {
        triggers: const {
            &[on(
                Event::Encountered,
                Effect::Corp(CorpEffect::OptionalPaidAdvance(1)),
            )]
        },
        ..printed(const { &[trace_tag::<BASE>()] })
    }
}

const fn trace_tag<const BASE: i16>() -> Subroutine {
    const {
        Trace(&Contest::new(
            BASE,
            Key("Give the Runner 1 tag."),
            &[Effect::Tag(1)],
        ))
    }
}
const fn trace_end<const BASE: i16>() -> Subroutine {
    const {
        Trace(&Contest::new(
            BASE,
            Key("End the run"),
            &[Effect::Corp(crate::CorpEffect::EndRun)],
        ))
    }
}

const TRACE_PROGRAM: Subroutine = Trace(&Contest::new(
    4,
    Key("Trash 1 installed program"),
    &[order(Orders::TrashInstalled(
        crate::ice::TrashTarget::Program,
    ))],
));

const fn program_target(
    prompt: &'static str,
    detail: Option<&'static str>,
    destination: crate::selection::Destination,
) -> crate::orders::Rule {
    crate::orders::Rule::Target(crate::selection::Target {
        prompt,
        detail,
        purpose: crate::selection::PickPurpose::Unspecified,
        destination,
        ..crate::selection::Target::trash(|t| {
            t.faceup && t.card.kind == trace7_catalog::Kind::Program
        })
    })
}

const STACK_PROGRAM: crate::orders::Rule = program_target(
    "Program",
    Some("Top of stack"),
    crate::selection::Destination::Stack,
);

const CHARGE: Effect = Effect::Corp(CorpEffect::ChangePower(1));
const TRANSFER: Subroutine = Resolve(&[
    Effect::Gain(1),
    Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
]);

fn use_power(text: Text) -> Offer {
    Offer {
        badge: Badge::Hidden,
        cost: Some(Text::Count("{n} power counter", 1)),
        ..Offer::new(text)
    }
}

fn twice_defenses(facts: &dyn Strength) -> i16 {
    (facts.protecting_count() as i16).saturating_mul(2)
}

pub(crate) const fn delay_damage<const STRENGTH: i16>() -> Definition {
    Definition {
        triggers: const { &[on(Event::NextEncounterUnbroken, Effect::Damage(Net, 3))] },
        ..printed(const { &[Resolve(&[Effect::OnNextEncounter { strength: STRENGTH }])] })
    }
}

pub(crate) const fn reveal_grip_trace<const BASE: i16>() -> Definition {
    Definition {
        triggers: const { &[on(Event::Encountered, order(Orders::RevealGrip))] },
        abilities: const {
            &[action(
                Cost::Power(1),
                const { &[order(Orders::RevealAndTrashGrip)] },
                |_| use_power(Number("Reveal the grip and trash {0} card?", 1)),
            )]
        },
        ..printed(const { &[Trace(&Contest::new(BASE, Key("+1 power"), &[CHARGE]))] })
    }
}

pub(crate) const fn order_stack_trace<const BASE: i16>() -> Definition {
    printed(
        const {
            &[Trace(&Contest {
                margin_trash: true,
                on_success: Some(crate::trace::Consequence::ByMargin(|n| {
                    Ok(Effect::TrashThenOrderStack(
                        u16::try_from(n).unwrap_or(u16::MAX),
                    ))
                })),
                ..Contest::new(BASE, Text::Join(&Key("Top of stack"), &Key("Trash")), &[])
            })]
        },
    )
}

pub(crate) const fn power_trace<const BASE: i16>() -> Definition {
    Definition {
        triggers: const { &[on(Event::Rezzed, order(Orders::BuyIcePower))] },
        strength: Some(|p| p.power()),
        ..printed(
            const {
                &[Trace(&Contest::new(
                    BASE,
                    Text::Join(&Key("Give the Runner 1 tag."), &Key("End the run")),
                    &[Effect::Tag(1), STOP],
                ))]
            },
        )
    }
}

pub(crate) const fn pending_trace<const BASE: i16>() -> Definition {
    Definition {
        triggers: const {
            &[
                on(Event::Rezzed, Effect::BadPublicity(1)),
                on(
                    Event::DelayedSuccess,
                    Effect::Damage(crate::behavior::Damage::Meat, 3),
                ),
            ]
        },
        ..printed(
            const {
                &[Trace(&Contest::new(
                    BASE,
                    Key("3 meat damage on success"),
                    &[Effect::AtRunSuccess],
                ))]
            },
        )
    }
}

pub(crate) const fn runner_program_trace<const BASE: i16>() -> Definition {
    printed(
        const {
            &[Trace(&Contest::new(
                BASE,
                Key("Trash 1 installed program"),
                &[Effect::IceTrash(TrashTarget::RUNNER_PROGRAM)],
            ))]
        },
    )
}

pub(crate) const fn toll_on_encounter<const BASE: i16>() -> Definition {
    Definition {
        trace: Some(
            const {
                &Contest::new(
                    BASE,
                    Text::Separated(
                        " / ",
                        &Key("The Runner loses [click]."),
                        &Key("End the run"),
                    ),
                    &[Effect::SpendOr {
                        clicks: 1,
                        penalty: Penalty::EndRun,
                    }],
                )
            },
        ),
        triggers: const {
            &[on(
                Event::Encountered,
                Effect::Trace(crate::trace::Bid::ABILITY),
            )]
        },
        ..printed(&[])
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "loki",
        &Definition {
            triggers: &[on(Event::Encountered, order(Orders::InheritDefense))],
            ..printed(&[Dynamic(Risk::ConditionalEnd, |_| {
                Some(order(Orders::ShuffleGripOrEnd))
            })])
        },
    ),
    (
        "sadaka",
        &Definition {
            triggers: &[
                on(Event::Subroutine, order(Orders::OfferHqForResource)),
                on(Event::Subroutine, order(Orders::TrashIfInstalled)),
            ],
            ..printed(&[
                Resolve(&[order(Orders::OrderOrShuffle(3)), Effect::OptionalDraw(1)]),
                OnFire(Risk::TrashAndSelfTrash),
            ])
        },
    ),
    (
        "jua",
        &Definition {
            triggers: &[on(Event::Encountered, order(Orders::ForbidRunnerInstall))],
            batch: Some(|_| crate::batches::Plan {
                after: |result, _| {
                    let [a, b] = result.targets else {
                        return Ok(crate::batches::Steps::new());
                    };
                    Ok(smallvec::smallvec![order(Orders::StackNominated([
                        a.uid, b.uid
                    ]))])
                },
                ..crate::batches::Plan::DEFAULT
            }),
            ..printed(&[Resolve(&[Effect::Corp(CorpEffect::Batch(
                crate::orders::Batch::SelectRig(2),
            ))])])
        },
    ),
    (
        "next_sapphire",
        &printed(&[
            Dynamic(Risk::None, |p| {
                Some(order(Orders::DrawUpTo(p.rezzed_subtype("next") as u16)))
            }),
            Dynamic(Risk::None, |p| {
                Some(Effect::Corp(CorpEffect::Batch(
                    crate::orders::Batch::RecoverFromArchives(p.rezzed_subtype("next") as u16),
                )))
            }),
            Dynamic(Risk::ReturnHqToRd, |p| {
                Some(Effect::Corp(CorpEffect::Batch(
                    crate::orders::Batch::ShuffleHand {
                        max: Some(p.rezzed_subtype("next") as u16),
                        announce_count: false,
                    },
                )))
            }),
        ]),
    ),
    (
        "metamorph",
        &printed(&[Resolve(&[order(Orders::SwapOther)])]),
    ),
    (
        "magnet",
        &Definition {
            modifiers: &[Modifier::SuppressHosted],
            triggers: &[on(Event::Rezzed, order(Orders::TakeHostedProgram))],
            ..printed(&[EndRun])
        },
    ),
    (
        "mind_game",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::Redirect,
                Key("Run continues"),
                Key("Choose a server"),
                &[],
                &[order(Orders::RedirectAndTaxExit)],
            )),
            ..printed(&[Resolve(&[Effect::Psi(None)])])
        },
    ),
    (
        "otoroshi",
        &printed(&[Resolve(&[order(Orders::AdvanceThenAccess {
            max: 3,
            fee: 3,
        })])]),
    ),
    (
        "formicary",
        &Definition {
            triggers: &[on(Event::ServerReached, order(Orders::RezAndIntercept))],
            ..printed(&[Dynamic(Risk::ConditionalEndAndDamage(2), |_| {
                Some(order(Orders::DamageOrEnd(2)))
            })])
        },
    ),
    (
        "builder",
        &Definition {
            order_rule: Some(&crate::orders::Rule::AdvanceLocal {
                targets: crate::orders::LocalCards::AdvanceableIce,
                cost: 0,
                counters: crate::orders::LocalAdvancement::Place(|_| 1),
                prompt: "Place 1 advancement counter",
            }),
            abilities: &[click(&[order(Orders::MoveFromHere)], |_| Offer {
                label: crate::ability::Label::Custom(Key("Move")),
                ..Offer::new(Key("Outermost"))
            })],
            ..printed(&[Resolve(&[order(Orders::AdvanceLocal)]); 2])
        },
    ),
    (
        "howler",
        &printed(&[Install(InstallFrom::InwardTemporaryBioroid)]),
    ),
    (
        "bloom",
        &printed(&[
            Install(InstallFrom::FreeOtherIce),
            Install(InstallFrom::InwardFromHq),
        ]),
    ),
    (
        "gatekeeper",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::MarkUsed)],
            strength: Some(|p| if p.used_this_turn() { 6 } else { 0 }),
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: false,
                numeric: true,
                prompt: |_| Some(Key("Draw")),
                purpose: crate::selection::PickPurpose::Unspecified,
                limit: |_| 3,
                preferred: |b, _| (b.rd - 1).clamp(0, 3),
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: None,
                    remove_tags: 0,
                    then: if n > 0 {
                        smallvec::smallvec![Effect::Draw(n as u8)]
                    } else {
                        smallvec::smallvec![]
                    },
                },
            }),
            order_rule: Some(&crate::orders::Rule::AmountHint(
                crate::orders::AmountHint::Draw,
            )),
            ..printed(&[
                Resolve(&[
                    order(Orders::ChooseAmount),
                    Effect::Corp(CorpEffect::Batch(crate::orders::Batch::RecycleAgendas(3))),
                ]),
                EndRun,
            ])
        },
    ),
    (
        "shiro",
        &Definition {
            triggers: &[when(Event::Subroutine, |ctx| {
                let breach: crate::behavior::Handler =
                    |g| g.queue(&[Effect::AdditionalBreach(crate::Central::Rd)]);
                if ctx.stats.corp_credits < 1 {
                    return Decision::Apply(breach);
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Number("Pay {0}₡", 1)),
                    yes: Branch::new(Label::Answer, |_| Ok(()))
                        .paying(crate::behavior::Price::credits(1)),
                    no: Branch::new(Label::Answer, breach),
                })
            })],
            ..printed(&[
                Resolve(&[Effect::OrderRd {
                    side: Side::Corp,
                    count: 3,
                }]),
                OnFire(Risk::None),
            ])
        },
    ),
    (
        "kitsune",
        &printed(&[Resolve(&[order(Orders::OfferChosenHqBreach)])]),
    ),
    (
        "chimera",
        &Definition {
            triggers: &[
                on(
                    Event::Rezzed,
                    order(Orders::GainIceTypes { multiple: false }),
                ),
                on(Event::TurnEnded, Effect::DerezSelf),
            ],
            ..printed(&[EndRun])
        },
    ),
    (
        "bullfrog",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::MoveIce,
                Key("Run continues"),
                Key("Choose a server"),
                &[],
                &[Effect::MoveIceOutermost],
            )),
            ..printed(&[Resolve(&[Effect::Psi(None)])])
        },
    ),
    (
        "flare",
        &printed(&[Trace(&Contest::new(
            6,
            Text::Series(&[
                Key("Trash 1 installed piece of hardware"),
                Text::Count("{n} meat damage", 2),
                Key("End the run"),
            ]),
            &[
                order(Orders::TrashInstalled(crate::ice::TrashTarget::Hardware)),
                Effect::UnpreventableDamage(crate::behavior::Damage::Meat, 2),
                Effect::Corp(CorpEffect::EndRun),
            ],
        ))]),
    ),
    (
        "peeping_tom",
        &Definition {
            triggers: &[
                on(Event::Encountered, order(Orders::GrantByGrip)),
                when(Event::Subroutine, |g| {
                    let stop: crate::behavior::Handler =
                        |g| g.queue(&[Effect::Corp(CorpEffect::EndRun)]);
                    if g.cannot_pay_tag {
                        return Decision::Apply(stop);
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Take 1 tag")),
                        yes: Branch::new(Label::Answer, |g| g.unpreventable_tag(1)),
                        no: Branch::new(Label::Answer, stop),
                    })
                }),
            ],
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key(
                    "End the run unless the Runner takes 1 tag.",
                )),
                instruction: OnFire(Risk::ConditionalEndAndTag),
            }),
            ..printed(&[])
        },
    ),
    (
        "slot_machine",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::RevealMatchingStack(3))],
            ..printed(&[
                LoseCredits(3),
                Dynamic(Risk::Credits, |g| {
                    (g.matching_stack() >= 2).then_some(Effect::Gain(3))
                }),
                Dynamic(Risk::None, |g| {
                    (g.matching_stack() >= 3).then_some(order(Orders::PlaceOn {
                        count: 3,
                        target: crate::orders::Placement::Installed,
                    }))
                }),
            ])
        },
    ),
    (
        "meridian",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        crate::behavior::BranchChoice::Mode {
                            id: "score",
                            label: Key("Add to your score area for −1 agenda point"),
                            terms: None,
                        },
                        |g| g.add_to_score(Side::Runner, -1),
                    ),
                    no: Branch::new(
                        crate::behavior::BranchChoice::EndRun(Text::Join(
                            &Text::Credits("Corp gains {credits}", 4),
                            &Key("End the run"),
                        )),
                        |g| {
                            g.gain(Side::Corp, 4)?;
                            g.queue(&[Effect::Corp(CorpEffect::EndRun)])
                        },
                    ),
                })
            })],
            ..printed(&[OnFire(Risk::ConditionalEnd)])
        },
    ),
    (
        "yagura",
        &printed(&[
            Resolve(&[order(Orders::OfferBottom { inspect: false })]),
            Damage(Hit::net(1)),
        ]),
    ),
    ("chrysalis", &ambush_ice(&[Damage(Hit::net(2))])),
    ("sapper", &ambush_ice(&[TRASH_PROGRAM])),
    (
        "herald",
        &ambush_ice(&[Gain(2), Resolve(&[order(Orders::BuyAdvancement(2))])]),
    ),
    (
        "archangel",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::AccessedOutsideArchives, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::PayToTrigger,
                    yes: Branch::steps(Confirmation::Optional, &[Effect::EncounterCopy])
                        .paying(crate::behavior::Price::credits(3)),
                    no: Branch::steps(Confirmation::Optional, &[]),
                })
            })],
            order_rule: Some(&crate::orders::Rule::Target(
                crate::selection::Target::RETURN_TO_GRIP,
            )),
            ..printed(&[Trace(&Contest::new(
                6,
                Key("Return an installed card to the grip"),
                &[selection(Selection::Installed { margin: 0 })],
            ))])
        },
    ),
    (
        "thimblerig",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, order(Orders::SwapIce(None))),
                on(Event::PassedIce, order(Orders::SwapIce(None))),
            ],
            ..printed(&[EndRun])
        },
    ),
    ("snoop", &reveal_grip_trace::<3>()),
    ("data_hound", &order_stack_trace::<2>()),
    (
        "waiver",
        &printed(&[Trace(&Contest {
            margin_trash: true,
            on_success: Some(crate::trace::Consequence::ByMargin(|n| {
                Ok(Effect::RevealAndTrashByCost(n))
            })),
            ..Contest::new(
                5,
                Text::Opaque("Reveal the grip and trash {0} card?", "X"),
                &[],
            )
        })]),
    ),
    (
        "macrophage",
        &printed(&[
            Trace(&Contest::new(
                4,
                Key("Purge virus counters"),
                &[Effect::Corp(CorpEffect::Purge)],
            )),
            Trace(&Contest::new(
                3,
                Key("Trash a program"),
                &[order(Orders::TrashVirus)],
            )),
            Trace(&Contest::new(
                2,
                Key("Remove a card in the heap from the game"),
                &[order(Orders::RemoveHeapVirus)],
            )),
            Trace(&Contest::new(1, Key("End the run"), &[STOP])),
        ]),
    ),
    ("galahad", &grail(&[EndRun], Key("End the run."))),
    (
        "merlin",
        &grail(
            &[Damage(Hit::net(2))],
            Text::Number("Deal {0} net damage", 2),
        ),
    ),
    (
        "lancelot",
        &grail(
            &[Trash(TrashTarget::PROGRAM)],
            Key("Trash 1 installed program"),
        ),
    ),
    ("draco", &power_trace::<2>()),
    (
        "holmegaard",
        &printed(&[
            Trace(&Contest::new(
                4,
                Key("Prevent access"),
                &[Effect::PreventBreach],
            )),
            Trash(TrashTarget {
                target: crate::ice::TrashTarget::Icebreaker,
                ..TrashTarget::INSTALLED
            }),
        ]),
    ),
    (
        "cell_portal",
        &printed(&[Resolve(&[
            Effect::RedirectOutside(crate::ice::Outside::Same),
            Effect::OfferJackOut { named: true },
            Effect::DerezSelf,
        ])]),
    ),
    (
        "susanoo_no_mikoto",
        &printed(&[Resolve(&[Effect::RedirectOutside(
            crate::ice::Outside::OtherArchives,
        )])]),
    ),
    (
        "miraju",
        &Definition {
            triggers: &[
                on(
                    Event::NativeRowBrokenAtEnd,
                    Effect::RedirectOutside(crate::ice::Outside::Archives),
                ),
                on(
                    Event::NativeRowBrokenAtEnd,
                    Effect::OfferJackOut { named: false },
                ),
                on(Event::NativeRowBrokenAtEnd, Effect::DerezSelf),
            ],
            ..printed(&[Resolve(&[
                Effect::OptionalDraw(1),
                Effect::Corp(CorpEffect::ShuffleOneFromHq),
            ])])
        },
    ),
    (
        "sand_storm",
        &printed(&[Dynamic(Risk::SelfTrash, |_| Some(Effect::MoveAndTrashIce))]),
    ),
    (
        "next_gold",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    let count = g.count(Count::PrintedX);
                    g.damage(count as usize, Net)
                })
            })],
            ice: Some(Ice {
                printed_x: Some(|facts| facts.rezzed_subtype("next")),
                ..ice(&[
                    OnFire(Risk::Damage(1)),
                    Dynamic(Risk::Trash, |facts| {
                        let x = facts.printed_x();
                        (x > 0).then_some(Effect::Corp(CorpEffect::TrashPrograms(x as u16)))
                    }),
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "clairvoyant_monitor",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::AdvanceAndEndRun,
                Key("Run continues"),
                Text::Join(&Key("Place 1 advancement counter"), &Key("End the run")),
                &[],
                &[
                    order(Orders::PlaceOn {
                        target: crate::orders::Placement::Installed,
                        count: 1,
                    }),
                    STOP,
                ],
            )),
            ..printed(&[Dynamic(Risk::ConditionalEnd, |_| Some(Effect::Psi(None)))])
        },
    ),
    (
        "harvester",
        &printed(&[Resolve(&[Effect::DrawFor(Side::Runner, 3), Effect::DiscardExcessGrip]); 2]),
    ),
    ("matrix_analyzer", &advance_trace::<2>()),
    (
        "oduduwa",
        &Definition {
            triggers: &[
                on(Event::Encountered, Effect::AddAdvancement(1)),
                on(
                    Event::Encountered,
                    Effect::Corp(CorpEffect::MatchAdvancementOnOtherIce),
                ),
            ],
            ..printed(&[EndRun, EndRun])
        },
    ),
    (
        "himitsu_bako",
        &Definition {
            abilities: &[action(
                Cost::Pay(1),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer {
                    badge: crate::ability::Badge::Hidden,
                    ..Offer::new(Key("Add to HQ"))
                },
            )],
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| g.return_to_hand())
            })],
            ..printed(&[EndRun])
        },
    ),
    (
        "mother_goddess",
        &Definition {
            modifiers: &[Modifier::MirrorIceSubtypes],
            ..printed(&[EndRun])
        },
    ),
    (
        "border_control",
        &Definition {
            abilities: &[crate::ice::TRASH_TO_END_LOCAL_RUN],
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    let income = g.count(Count::ProtectingIce);
                    g.gain(Side::Corp, income)
                })
            })],
            ..printed(&[OnFire(Risk::None), EndRun])
        },
    ),
    (
        "kamali_1_0",
        &bioroid(&[
            trash_or_core(TrashTarget::RESOURCE),
            trash_or_core(TrashTarget::HARDWARE),
            trash_or_core(TrashTarget::PROGRAM),
        ]),
    ),
    (
        "mlinzi",
        &printed(&[
            Choose {
                first: Mode::Mill(2),
                otherwise: Mode::NetDamage(1),
            },
            Choose {
                first: Mode::Mill(3),
                otherwise: Mode::NetDamage(2),
            },
            Choose {
                first: Mode::Mill(4),
                otherwise: Mode::NetDamage(3),
            },
        ]),
    ),
    (
        "anansi",
        &Definition {
            triggers: &[
                on(Event::EncounterNotBroken, Effect::Damage(Net, 3)),
                when(Event::Subroutine, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(crate::ability::Text::Join(
                            &Number("Pay {0}₡", 2),
                            &Key("Draw 1 card"),
                        )),
                        yes: Branch::steps(Label::Answer, &[Effect::DrawFor(Side::Runner, 1)])
                            .paying(crate::behavior::Price::credits(2)),
                        no: Branch::steps(Label::Answer, &[]),
                    })
                }),
            ],
            ..printed(&[
                Resolve(&[Effect::OrderRd {
                    side: Side::Corp,
                    count: 5,
                }]),
                Resolve(&[Effect::OptionalDraw(1), Effect::Resolve(Event::Subroutine)]),
                Damage(Hit::net(1)),
            ])
        },
    ),
    (
        "mganga",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::Damage {
                    same: 1,
                    different: 2,
                },
                Key("Do 1 net damage"),
                Number("Deal {0} net damage", 2),
                &[Effect::Damage(Net, 1), Effect::TrashSelf],
                &[Effect::Damage(Net, 2), Effect::TrashSelf],
            )),
            ..printed(&[Dynamic(Risk::DamageAndSelfTrash(2), |_| {
                Some(Effect::Psi(None))
            })])
        },
    ),
    ("wormhole", &space(&[Copy(CopyScope::Other)])),
    (
        "orion",
        &space(&[TRASH_PROGRAM, Copy(CopyScope::Other), EndRun]),
    ),
    ("ravana_1_0", &bioroid(&[Copy(CopyScope::Bioroid); 2])),
    (
        "upayoga",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::LoseCredits(2),
                Key("Run continues"),
                Text::Credits("Runner loses {credits}", 2),
                &[],
                &[Effect::Corp(CorpEffect::LoseRunnerCredits(2))],
            )),
            ..printed(&[Resolve(&[Effect::Psi(None)]), Copy(CopyScope::Psi)])
        },
    ),
    ("chum", &delay_damage::<2>()),
    ("checkpoint", &pending_trace::<5>()),
    (
        "bandwidth",
        &Definition {
            triggers: &[on(Event::DelayedSuccess, Effect::RemoveTags(1))],
            ..printed(&[Resolve(&[Effect::AtRunSuccess, Effect::Tag(1)])])
        },
    ),
    (
        "sync_bre",
        &printed(&[
            Trace(&Contest::new(4, Key("Take 1 tag"), &[Effect::Tag(1)])),
            Trace(&Contest::new(
                2,
                Key("Access 1 fewer card"),
                &[Effect::ReduceBreach(1)],
            )),
        ]),
    ),
    (
        "data_raven",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::TakeTagOrEnd(1))],
            abilities: &[action(Cost::Power(1), &[Effect::Tag(1)], |_| {
                use_power(Key("Give the Runner 1 tag."))
            })],
            ..printed(&[Trace(&Contest::new(3, Key("+1 power"), &[CHARGE]))])
        },
    ),
    ("troll", &toll_on_encounter::<2>()),
    (
        "its_a_trap",
        &Definition {
            triggers: &[on(Event::Exposed, Effect::Damage(Net, 2))],
            ..printed(&[Resolve(&[
                Effect::IceTrash(TrashTarget::OWN),
                Effect::TrashSelf,
            ])])
        },
    ),
    (
        "swarm",
        &Definition {
            advanceable: true,
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ..variable(
                PayOr {
                    credits: 3,
                    penalty: Penalty::TrashProgram,
                },
                Text::Separated(
                    " / ",
                    &Number("Pay {0} credits", 3),
                    &Key("Trash a program"),
                ),
                RowCount::Before(|p| p.advancement() as usize),
            )
        },
    ),
    (
        "searchlight",
        &Definition {
            advanceable: true,
            ..printed(
                &[Trace(&Contest {
                    ice_base: Some(|p| p.advancement()),
                    ..Contest::new(0, Key("Give the Runner 1 tag."), &[Effect::Tag(1)])
                }); 2],
            )
        },
    ),
    (
        "surveyor",
        &Definition {
            strength: Some(twice_defenses),
            ..printed(&[
                Trace(&Contest {
                    ice_base: Some(twice_defenses),
                    ..Contest::new(0, Key("Give the Runner 2 tags."), &[Effect::Tag(2)])
                }),
                Trace(&Contest {
                    ice_base: Some(twice_defenses),
                    ..Contest::new(0, Key("End the run"), &[STOP])
                }),
            ])
        },
    ),
    (
        "thoth",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::Tag(1))],
            ..printed(&[
                Trace(&Contest {
                    ice_success: Some(|p| Effect::Damage(Net, p.tags())),
                    ..Contest::new(4, Text::Opaque("Deal {0} net damage", "X"), &[])
                }),
                Trace(&Contest {
                    ice_success: Some(|p| {
                        Effect::Corp(CorpEffect::LoseRunnerCredits(crate::tag_amount(p.tags())))
                    }),
                    ..Contest::new(
                        4,
                        Text::Wrapped("Runner loses {credits}", &Text::Opaque("{0}₡", "X")),
                        &[],
                    )
                }),
            ])
        },
    ),
    (
        "blockchain",
        &Definition {
            ice: Some(Ice {
                extra: Some(ExtraRows {
                    label: Key("Gain 1[credit] and the Runner loses 1[credit]."),
                    instruction: TRANSFER,
                    count: RowCount::Before(|p| p.faceup_archived_operations("transaction") / 2),
                }),
                ..ice(&[TRANSFER, EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "news_hound",
        &Definition {
            ice: Some(Ice {
                extra: Some(ExtraRows {
                    label: Key("End the run."),
                    instruction: EndRun,
                    count: RowCount::After(|p| usize::from(p.current_active())),
                }),
                ..ice(&[trace_tag::<3>()])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "free_lunch",
        &Definition {
            abilities: &[action(
                Cost::Power(1),
                &[Effect::Corp(CorpEffect::LoseRunnerCredits(1))],
                |_| Offer {
                    badge: Badge::Hidden,
                    cost: Some(Key("Spend 1 power counter")),
                    ..Offer::new(Key("The Runner loses 1[credit]."))
                },
            )],
            ..printed(&[Resolve(&[CHARGE]); 2])
        },
    ),
    (
        "viktor_2_0",
        &Definition {
            abilities: &[action(Cost::Power(1), &[Effect::Damage(Core, 1)], |_| {
                use_power(Key("Do 1 core damage"))
            })],
            ..double_bioroid(&[Trace(&Contest::new(2, Key("+1 power"), &[CHARGE])), EndRun])
        },
    ),
    (
        "mamba",
        &Definition {
            abilities: &[action(Cost::Power(1), &[Effect::Damage(Net, 1)], |_| {
                use_power(Key("Do 1 net damage"))
            })
            .requires(Requirement::DuringRun)],
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::Damage {
                    same: 0,
                    different: 1,
                },
                Key("Run continues"),
                Key("+1 power"),
                &[],
                &[CHARGE],
            )),
            ..printed(&[Damage(Hit::net(1)), Resolve(&[Effect::Psi(None)])])
        },
    ),
    ("burke_bugs", &runner_program_trace::<0>()),
    (
        "information_overload",
        &Definition {
            trace: Some(&Contest::new(
                1,
                Key("Give the Runner 1 tag."),
                &[Effect::Tag(1)],
            )),
            triggers: &[on(
                Event::Encountered,
                Effect::Trace(crate::trace::Bid::ABILITY),
            )],
            ..variable(
                TRASH_OWN,
                Key("Trash an installed Runner card"),
                RowCount::Before(|p| usize::from(p.tags())),
            )
        },
    ),
    (
        "sagittarius",
        &printed(&[Trace(&Contest::repeated(
            2,
            &Key("Trash 1 installed program"),
            &[order(Orders::TrashInstalled(
                crate::ice::TrashTarget::Program,
            ))],
        ))]),
    ),
    (
        "taurus",
        &printed(&[Trace(&Contest::repeated(
            2,
            &Key("Trash 1 installed piece of hardware"),
            &[order(Orders::TrashInstalled(
                crate::ice::TrashTarget::Hardware,
            ))],
        ))]),
    ),
    (
        "gemini",
        &printed(&[Trace(&Contest::repeated(
            2,
            &Key("Do 1 net damage"),
            &[Effect::Damage(Net, 1)],
        ))]),
    ),
    (
        "virgo",
        &printed(&[Trace(&Contest::repeated(
            2,
            &Key("Give the Runner 1 tag."),
            &[Effect::Tag(1)],
        ))]),
    ),
    (
        "salvage",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::AdvanceRezzedOnly],
            ..variable(
                trace_tag::<2>(),
                Text::Join(&Number("Trace {0}", 2), &Key("Give the Runner 1 tag.")),
                RowCount::Before(|p| p.advancement() as usize),
            )
        },
    ),
    (
        "tmi",
        &Definition {
            trace: Some(&Contest {
                failure: &[Effect::DerezSelf],
                ..Contest::new(2, Key("Rez"), &[])
            }),
            triggers: &[on(Event::Rezzed, Effect::Trace(crate::trace::Bid::ABILITY))],
            ..printed(&[EndRun])
        },
    ),
    (
        "changeling",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::OddSubtype {
                from: "barrier",
                to: "sentry",
            }],
            ..printed(&[EndRun])
        },
    ),
    (
        "lycan",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::OddSubtype {
                from: "sentry",
                to: "code gate",
            }],
            ..printed(&[TRASH_PROGRAM])
        },
    ),
    (
        "wendigo",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::OddSubtype {
                from: "code gate",
                to: "barrier",
            }],
            ..printed(&[Resolve(&[order(Orders::DisableProgram)])])
        },
    ),
    (
        "vikram_1_0",
        &bioroid(&[
            Resolve(&[Effect::DisablePrograms]),
            Trace(&Contest::new(
                4,
                Key("Do 1 core damage"),
                &[Effect::Damage(Core, 1)],
            )),
            Trace(&Contest::new(
                4,
                Key("Do 1 core damage"),
                &[Effect::Damage(Core, 1)],
            )),
        ]),
    ),
    ("excalibur", &printed(&[Resolve(&[Effect::PreventRuns])])),
    (
        "uroboros",
        &printed(&[
            Trace(&Contest::new(
                4,
                Key("No more runs this turn."),
                &[Effect::PreventRuns],
            )),
            trace_end::<4>(),
        ]),
    ),
    (
        "interrupt_0",
        &printed(&[Resolve(&[Effect::BreakerTax(1)]); 2]),
    ),
    (
        "snowflake",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::EndRun,
                Key("Run continues"),
                Key("End the run"),
                &[],
                &[STOP],
            )),
            ..printed(&[Resolve(&[Effect::Psi(None)])])
        },
    ),
    (
        "aiki",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::DamageAfterDraw { draw: 2, damage: 2 },
                Key("Run continues"),
                Number("Draw {0} cards", 2),
                &[],
                &[Effect::DrawFor(Side::Runner, 2)],
            )),
            ..printed(&[
                Resolve(&[Effect::Psi(None)]),
                Damage(Hit::net(1)),
                Damage(Hit::net(1)),
            ])
        },
    ),
    (
        "chetana",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::NetPerGrip,
                Key("Run continues"),
                Text::Opaque("Deal {0} net damage", "X"),
                &[],
                &[Effect::NetPerGrip],
            )),
            ..printed(&[
                Resolve(&[
                    Effect::GainFor(Side::Runner, 2),
                    Effect::GainFor(Side::Corp, 2),
                ]),
                Resolve(&[Effect::Psi(None)]),
            ])
        },
    ),
    (
        "ichi_2_0",
        &double_bioroid(&[
            TRASH_PROGRAM,
            TRASH_PROGRAM,
            Trace(&Contest::new(
                3,
                Text::Join(&Key("Do 1 core damage"), &Key("Give the Runner 1 tag.")),
                &[Effect::Damage(Core, 1), Effect::Tag(1)],
            )),
        ]),
    ),
    (
        "assassin",
        &Definition {
            ..printed(&[
                Trace(&Contest::new(
                    5,
                    Number("Deal {0} net damage", 3),
                    &[Effect::Damage(Net, 3)],
                )),
                TRACE_PROGRAM,
            ])
        },
    ),
    (
        "ip_block",
        &Definition {
            triggers: &[when(Event::Encountered, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::InstalledRunnerSubtype("ai")) > 0 {
                        g.queue(&[Effect::Tag(1)])?;
                    }
                    Ok(())
                })
            })],
            ..printed(&[trace_tag::<3>(), TAGGED_END])
        },
    ),
    (
        "shinobi",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ..printed(&[
                Trace(&Contest::new(
                    1,
                    Number("Deal {0} net damage", 1),
                    &[Effect::Damage(Net, 1)],
                )),
                Trace(&Contest::new(
                    2,
                    Number("Deal {0} net damage", 2),
                    &[Effect::Damage(Net, 2)],
                )),
                Trace(&Contest::new(
                    3,
                    Text::Join(&Number("Deal {0} net damage", 3), &Key("End the run")),
                    &[Effect::Damage(Net, 3), STOP],
                )),
            ])
        },
    ),
    (
        "sherlock_1_0",
        &Definition {
            order_rule: Some(&STACK_PROGRAM),
            ..bioroid(
                &[Trace(&Contest::new(
                    4,
                    Text::Join(&Key("Program"), &Key("Top of stack")),
                    &[selection(Selection::Installed { margin: 0 })],
                )); 2],
            )
        },
    ),
    (
        "sherlock_2_0",
        &Definition {
            order_rule: Some(&program_target(
                "Move to bottom",
                None,
                crate::selection::Destination::StackBottom,
            )),
            ..double_bioroid(&[
                Trace(&Contest::new(
                    4,
                    Key("Move to bottom"),
                    &[selection(Selection::Installed { margin: 0 })],
                )),
                Trace(&Contest::new(
                    4,
                    Key("Move to bottom"),
                    &[selection(Selection::Installed { margin: 0 })],
                )),
                Tag(1),
            ])
        },
    ),
    (
        "architect",
        &Definition {
            modifiers: &[Modifier::ImmuneToTrash],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                prompt: "Install a card",
                only_installable: true,
                price: crate::orders::InstallPrice::WaiveCredits,
                ..crate::orders::Install::DEFAULT
            })),
            ..printed(&[
                Resolve(&[order(Orders::InstallFrom(Origin::Top(5)))]),
                Install(InstallFrom::HqOrArchives),
            ])
        },
    ),
    (
        "hortum",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::NoAiBreak(3)],
            triggers: &[when(Event::Subroutine, |ctx| {
                if ctx.advancement < 3 {
                    Decision::Apply(|g| g.queue(&[STOP]))
                } else {
                    Decision::Apply(|g| {
                        g.queue(&[
                            Effect::Corp(CorpEffect::ToHq(crate::orders::Search::UpTo(2))),
                            STOP,
                        ])
                    })
                }
            })],
            ..printed(&[
                Dynamic(Risk::None, |p| {
                    Some(Effect::Gain(if p.advancement() >= 3 { 4 } else { 1 }))
                }),
                OnFire(Risk::EndRun),
            ])
        },
    ),
    (
        "authenticator",
        &Definition {
            triggers: &[when(Event::Encountered, |ctx| {
                if ctx.cannot_pay_tag || !ctx.can_bypass {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Join(&Key("Take 1 tag"), &Key("Bypass"))),
                    yes: Branch::new(Label::Answer, |g| {
                        g.queue(&[Effect::UnpreventableTag(1), Effect::Bypass])
                    }),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..printed(&[Gain(2), EndRun])
        },
    ),
    (
        "chiyashi",
        &Definition {
            triggers: &[when(Event::EachBreak, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::InstalledRunnerSubtype("ai")) > 0 {
                        g.queue(&[Effect::TrashStack {
                            by: Side::Corp,
                            count: 2,
                        }])?;
                    }
                    Ok(())
                })
            })],
            ..printed(&[Damage(Hit::net(2)), Damage(Hit::net(2)), EndRun])
        },
    ),
    (
        "inazuma",
        &printed(&[
            Resolve(&[Effect::PreventNextBreak]),
            Resolve(&[Effect::PreventJackUntilEncounter]),
        ]),
    ),
    (
        "data_loop",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::StackFromGrip(2))],
            ..printed(&[TAGGED_END, EndRun])
        },
    ),
    (
        "nightdancer",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    g.queue(&[
                        Effect::LoseClicks(Side::Runner, 1),
                        Effect::Corp(CorpEffect::NextActions(1)),
                    ])
                })
            })],
            ..printed(&[OnFire(Risk::None); 2])
        },
    ),
    (
        "nerine_2_0",
        &double_bioroid(&[Resolve(&[Effect::Damage(Core, 1), Effect::OptionalDraw(1)]); 2]),
    ),
    (
        "hudson_1_0",
        &bioroid(&[Resolve(&[Effect::LimitRunAccess(1)]); 2]),
    ),
    ("tl_dr", &printed(&[CopyNextRows])),
    (
        "wotan",
        &printed(&[
            Dynamic(Risk::EndUnless, |_| {
                Some(Effect::SpendOr {
                    clicks: 2,
                    penalty: Penalty::EndRun,
                })
            }),
            pay_end(3),
            Trash(TrashTarget {
                alternative: TrashChoice::pay_or(OnDecline::EndRun, TrashPrompt::ShowAlternative),
                ..TrashTarget::RUNNER_PROGRAM
            }),
            CoreOrEnd(CoreOffer::Suffer),
        ]),
    ),
    (
        "fairchild",
        &printed(&[
            pay_end(4),
            pay_end(4),
            Trash(TrashTarget {
                alternative: TrashChoice::pay_or(OnDecline::EndRun, TrashPrompt::Default),
                ..TrashTarget::OWN
            }),
            CoreOrEnd(CoreOffer::Deal(Side::Runner)),
        ]),
    ),
    (
        "bloodletter",
        &printed(&[Trash(TrashTarget {
            alternative: TrashChoice::Before {
                other: Mode::Mill(2),
                trash_first: true,
            },
            ..TrashTarget::RUNNER_PROGRAM
        })]),
    ),
    (
        "marker",
        &Definition {
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key("End the run.")),
                instruction: EndRun,
            }),
            ..printed(&[GrantNextIce])
        },
    ),
    (
        "gyri_labyrinth",
        &printed(&[Resolve(&[Effect::ReduceGripLimit(2)])]),
    ),
    (
        "lockdown",
        &printed(&[Resolve(&[Effect::PreventRunnerDraw])]),
    ),
    ("rsvp", &printed(&[Resolve(&[Effect::PreventRunSpending])])),
    (
        "enforcer_1_0",
        &Definition {
            rez_cost: Some(crate::rez::Cost::FORFEIT),
            ..bioroid(&[
                TRASH_PROGRAM,
                CORE,
                Trash(TrashTarget {
                    target: crate::ice::TrashTarget::Console,
                    ..TrashTarget::INSTALLED
                }),
                TrashAll(crate::ice::TrashTarget::VirtualResource),
            ])
        },
    ),
    (
        "tithonium",
        &Definition {
            rez_cost: Some(crate::rez::Cost::Forfeit {
                discount: Some(crate::rez::Discount::Replace),
                prompt: "Forfeit an agenda",
                verb: true,
            }),
            modifiers: &[Modifier::CannotHost],
            triggers: &[on(Event::Rezzed, Effect::TrashHosted)],
            ..printed(&[
                TRASH_PROGRAM,
                TRASH_PROGRAM,
                Resolve(&[Effect::IceTrash(TrashTarget::RESOURCE), STOP]),
            ])
        },
    ),
    (
        "sensei",
        &Definition {
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key("End the run.")),
                instruction: EndRun,
            }),
            ..printed(&[GrantOtherIce])
        },
    ),
    (
        "archer",
        &Definition {
            rez_cost: Some(crate::rez::Cost::FORFEIT),
            ..printed(&[
                Gain(2),
                Trash(TrashTarget::PROGRAM),
                Trash(TrashTarget::PROGRAM),
                EndRun,
            ])
        },
    ),
    (
        "bailiff",
        &Definition {
            triggers: &[on(Event::EachBreak, Effect::Gain(1))],
            ..printed(&[EndRun])
        },
    ),
    ("hunter", &printed(&[trace_tag::<3>()])),
    ("shadow", &armored(&[Gain(2), trace_tag::<3>()])),
    (
        "turnpike",
        &Definition {
            triggers: &[on(
                Event::Encountered,
                Effect::Corp(crate::CorpEffect::LoseRunnerCredits(1)),
            )],
            ..printed(&[trace_tag::<5>()])
        },
    ),
    (
        "veritas",
        &printed(&[Gain(2), LoseCredits(2), trace_tag::<2>()]),
    ),
    (
        "gutenberg",
        &Definition {
            protection: Some(crate::ice::Protection::Server("rd", 3)),
            ..printed(&[trace_tag::<7>()])
        },
    ),
    (
        "resistor",
        &Definition {
            strength: Some(|p| crate::tag_amount(p.tags())),
            ..printed(&[trace_end::<4>()])
        },
    ),
    (
        "muckraker",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ..printed(&[
                trace_tag::<1>(),
                trace_tag::<2>(),
                trace_tag::<3>(),
                TAGGED_END,
            ])
        },
    ),
    (
        "viper",
        &printed(&[
            Trace(&Contest::new(
                3,
                Key("The Runner loses [click]."),
                &[Effect::LoseClicks(trace7_catalog::Side::Runner, 1)],
            )),
            trace_end::<3>(),
        ]),
    ),
    (
        "caduceus",
        &printed(&[
            Trace(&Contest::new(
                3,
                Number("Gain {0} credits", 3),
                &[Effect::Gain(3)],
            )),
            trace_end::<2>(),
        ]),
    ),
    (
        "executive_functioning",
        &printed(&[Trace(&Contest::new(
            4,
            Key("Do 1 core damage"),
            &[Effect::Damage(Core, 1)],
        ))]),
    ),
    (
        "ichi_1_0",
        &bioroid(&[
            TRASH_PROGRAM,
            TRASH_PROGRAM,
            Trace(&Contest::new(
                1,
                Text::Join(&Key("Do 1 core damage"), &Key("Give the Runner 1 tag.")),
                &[Effect::Damage(Core, 1), Effect::Tag(1)],
            )),
        ]),
    ),
    ("heimdall_1_0", &bioroid(&[CORE, EndRun, EndRun])),
    ("viktor_1_0", &bioroid(&[CORE, EndRun])),
    ("zed_1_0", &bioroid(&[zed::<1>(), zed::<1>()])),
    (
        "zed_2_0",
        &double_bioroid(&[TRASH_HARDWARE, TRASH_HARDWARE, zed::<2>()]),
    ),
    ("markus_1_0", &bioroid(&[TRASH_OWN, EndRun])),
    (
        "owl",
        &Definition {
            order_rule: Some(&STACK_PROGRAM),
            ..printed(&[MOVE_INSTALLED])
        },
    ),
    (
        "sandman",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Target(
                crate::selection::Target::RETURN_TO_GRIP,
            )),
            ..printed(&[MOVE_INSTALLED; 2])
        },
    ),
    ("fairchild_1_0", &bioroid(&[PayOrTrash(1); 2])),
    (
        "fairchild_2_0",
        &double_bioroid(&[PayOrTrash(2), PayOrTrash(2), CORE]),
    ),
    (
        "fairchild_3_0",
        &Definition {
            ice: Some(Ice {
                break_clicks: 3,
                break_count: 3,
                ..ice(&[
                    PayOrTrash(3),
                    PayOrTrash(3),
                    CoreOrEnd(CoreOffer::Deal(Side::Corp)),
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "crick",
        &Definition {
            protection: Some(crate::ice::Protection::Server("archives", 3)),
            ..printed(&[Install(InstallFrom::Archives)])
        },
    ),
    (
        "minelayer",
        &printed(&[Install(InstallFrom::FreeIceFromHq)]),
    ),
    (
        "turing",
        &Definition {
            protection: Some(crate::ice::Protection::Remote(3)),
            modifiers: &[Modifier::NoAiBreak(0)],
            ..printed(&[Dynamic(Risk::EndUnless, |_| {
                Some(Effect::SpendOr {
                    clicks: 3,
                    penalty: Penalty::EndRun,
                })
            })])
        },
    ),
    (
        "tsurugi",
        &printed(&[
            CorpPayToContinue(1),
            Damage(Hit::net(1)),
            Damage(Hit::net(1)),
            Damage(Hit::net(1)),
        ]),
    ),
    (
        "whirlpool",
        &printed(&[Resolve(&[Effect::PreventJackOut, Effect::TrashSelf])]),
    ),
    (
        "tyrant",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::AdvanceRezzedOnly],
            ..repeated_end(|p| p.advancement() as usize)
        },
    ),
    (
        "woodcutter",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::AdvanceRezzedOnly],
            ..variable(
                Damage(Hit::net(1)),
                Key("Do 1 net damage"),
                RowCount::Before(|p| p.advancement() as usize),
            )
        },
    ),
    ("tribunal", &printed(&[TRASH_OWN; 3])),
    (
        "machicolation_a",
        &printed(&[
            TRASH_PROGRAM,
            TRASH_PROGRAM,
            TRASH_HARDWARE,
            Resolve(&[Effect::Corp(CorpEffect::LoseRunnerCredits(3)), STOP]),
        ]),
    ),
    (
        "machicolation_b",
        &printed(&[
            TRASH_RESOURCE,
            TRASH_RESOURCE,
            Damage(Hit::net(1)),
            Resolve(&[Effect::LoseClicks(Side::Runner, 1), STOP]),
        ]),
    ),
    (
        "weir",
        &printed(&[
            LoseClicks(1),
            Resolve(&[Effect::IcePick(TargetCard::TrashGrip)]),
        ]),
    ),
    (
        "hailstorm",
        &printed(&[
            Resolve(&[Effect::IcePick(TargetCard::RemoveHeap { announce: false })]),
            EndRun,
        ]),
    ),
    (
        "tapestry",
        &printed(&[
            LoseClicks(1),
            Resolve(&[Effect::OptionalDraw(1)]),
            Resolve(&[Effect::IcePick(TargetCard::TopFromHq)]),
        ]),
    ),
    (
        "lab_dog",
        &printed(&[Resolve(&[
            Effect::IceTrash(TrashTarget {
                chooser: Side::Runner,
                ..TrashTarget::HARDWARE
            }),
            Effect::TrashSelf,
        ])]),
    ),
    (
        "swordsman",
        &Definition {
            modifiers: &[Modifier::NoAiBreak(0)],
            ..printed(&[
                Trash(TrashTarget {
                    target: crate::ice::TrashTarget::AiProgram,
                    ..TrashTarget::PROGRAM
                }),
                Damage(Hit::net(1)),
            ])
        },
    ),
    (
        "conundrum",
        &Definition {
            strength: Some(|p| if p.installed_subtype("ai") > 0 { 3 } else { 0 }),
            ..printed(&[TRASH_OWN_PROGRAM, LoseClicks(1), EndRun])
        },
    ),
    (
        "bulwark",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::BadPublicity(1)),
                when(Event::Encountered, |_| {
                    Decision::Apply(|g| {
                        if g.count(Count::InstalledRunnerSubtype("ai")) > 0 {
                            g.gain(Side::Corp, 2)?;
                        }
                        Ok(())
                    })
                }),
            ],
            ..printed(&[TRASH_OWN_PROGRAM, GAIN_AND_END, GAIN_AND_END])
        },
    ),
    (
        "universal_connectivity_fee",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    let stats = g.context().stats;
                    let amount = if stats.tagged {
                        stats.runner_credits
                    } else {
                        1
                    };
                    g.lose_credits(Side::Runner, amount);
                    if stats.tagged {
                        g.trash_source()?;
                    }
                    Ok(())
                })
            })],
            ..printed(&[OnFire(Risk::Credits)])
        },
    ),
    (
        "hydra",
        &printed(&[
            Dynamic(Risk::DamageOrTag(3), |p| {
                Some(if p.tagged() {
                    Effect::Damage(Net, 3)
                } else {
                    Effect::Tag(1)
                })
            }),
            Dynamic(Risk::CreditsOrTag, |p| {
                Some(if p.tagged() {
                    Effect::Gain(5)
                } else {
                    Effect::Tag(1)
                })
            }),
            Dynamic(Risk::EndOrTag, |p| {
                Some(if p.tagged() { STOP } else { Effect::Tag(1) })
            }),
        ]),
    ),
    (
        "mausolus",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    if g.context().advancement >= 3 {
                        g.queue(&[Effect::Tag(1), STOP])
                    } else {
                        g.tag(1)
                    }
                })
            })],
            ..printed(&[
                Dynamic(Risk::None, |p| {
                    Some(Effect::Gain(if p.advancement() >= 3 { 3 } else { 1 }))
                }),
                Dynamic(Risk::Damage(1), |p| {
                    Some(Effect::Damage(
                        Net,
                        if p.advancement() >= 3 { 3 } else { 1 },
                    ))
                }),
                OnFire(Risk::ConditionalEndAndTag),
            ])
        },
    ),
    ("rototurret", &printed(&[TRASH_PROGRAM, EndRun])),
    ("neural_katana", &printed(&[Damage(Hit::net(3))])),
    ("wall_of_thorns", &printed(&[Damage(Hit::net(2)), EndRun])),
    (
        "tollbooth",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::PayIfAbleOrEndRun(3))],
            ..printed(&[EndRun])
        },
    ),
    ("hadrians_wall", &armored(&[EndRun, EndRun])),
    ("ice_wall", &armored(&[EndRun])),
    ("enigma", &printed(&[LoseClicks(1), EndRun])),
    ("wall_of_static", &printed(&[EndRun])),
    ("janus_1_0", &bioroid(&[CORE; 4])),
    ("hourglass", &printed(&[LoseClicks(1); 3])),
    ("eli_1_0", &bioroid(&[EndRun; 2])),
    ("bastion", &printed(&[EndRun])),
    ("quandary", &printed(&[EndRun])),
    ("rainbow", &printed(&[EndRun])),
    ("fire_wall", &armored(&[EndRun])),
    ("pachinko", &printed(&[TAGGED_END; 2])),
    ("spiderweb", &printed(&[EndRun; 3])),
    ("cobra", &printed(&[TRASH_PROGRAM, Damage(Hit::net(2))])),
    ("vanilla", &printed(&[EndRun])),
    ("battlement", &printed(&[EndRun; 2])),
    ("envelope", &printed(&[Damage(Hit::net(1)), EndRun])),
    (
        "data_mine",
        &printed(&[Resolve(&[Effect::Damage(Net, 1), Effect::TrashSelf])]),
    ),
    (
        "pop_up_window",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::Gain(1))],
            ..printed(&[pay_end(1)])
        },
    ),
    (
        "datapike",
        &printed(&[Resolve(&[Effect::PayIfAbleOrEndRun(2)]), EndRun]),
    ),
    (
        "next_bronze",
        &Definition {
            strength: Some(|p| p.rezzed_subtype("next")),
            ..printed(&[EndRun])
        },
    ),
    (
        "grim",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ..printed(&[TRASH_PROGRAM])
        },
    ),
    (
        "ireress",
        &variable(
            LoseCredits(1),
            Text::Credits("Runner loses {credits}", 1),
            RowCount::Before(|p| p.bad_publicity()),
        ),
    ),
    (
        "paper_wall",
        &Definition {
            triggers: &[on(Event::FullBreak, order(Orders::TrashIfInstalled))],
            ..printed(&[EndRun])
        },
    ),
    (
        "fenris",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ..printed(&[CORE, EndRun])
        },
    ),
    (
        "curtain_wall",
        &Definition {
            strength: Some(|p| if p.protecting_outermost() { 4 } else { 0 }),
            ..printed(&[EndRun; 3])
        },
    ),
    (
        "wraparound",
        &Definition {
            strength: Some(|p| {
                if p.installed_subtype("fracter") == 0 {
                    7
                } else {
                    0
                }
            }),
            ..printed(&[EndRun])
        },
    ),
    (
        "hive",
        &Definition {
            ice: Some(Ice {
                lose_rows: Some(|p| p.corp_points().max(0) as usize),
                ..ice(&[EndRun; 5])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "komainu",
        &per_grip_card(Damage(Hit::net(1)), Number("Deal {0} net damage", 1)),
    ),
    (
        "pup",
        &printed(
            &[PayOr {
                credits: 1,
                penalty: Penalty::NetDamage(1),
            }; 2],
        ),
    ),
    (
        "guard",
        &Definition {
            modifiers: &[Modifier::NoBypass],
            ..printed(&[EndRun])
        },
    ),
    (
        "next_silver",
        &repeated_end(|p| p.rezzed_subtype("next") as usize),
    ),
    (
        "lotus_field",
        &Definition {
            modifiers: &[Modifier::CannotLower],
            ..printed(&[EndRun])
        },
    ),
    (
        "iq",
        &Definition {
            strength: Some(|p| p.hand() as i16),
            ice: Some(Ice {
                rez_adjustment: Some(|p| p.hand() as i16),
                ..ice(&[EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
    ("ashigaru", &repeated_end(|p| p.hand())),
    ("asteroid_belt", &space(&[EndRun])),
    ("nebula", &space(&[TRASH_PROGRAM])),
    (
        "cortex_lock",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    let n = g.count(Count::UnusedMemory);
                    if n > 0 {
                        g.damage(n as usize, Net)?;
                    }
                    Ok(())
                })
            })],
            ..printed(&[OnFire(crate::ice::Risk::Damage(4))])
        },
    ),
    (
        "errand_boy",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        crate::behavior::BranchChoice::Mode {
                            id: "credit",
                            label: crate::ability::Text::Number("Gain {0}₡", 1),
                            terms: None,
                        },
                        |g| g.gain(Side::Corp, 1),
                    ),
                    no: Branch::new(
                        crate::behavior::BranchChoice::Mode {
                            id: "draw",
                            label: crate::ability::Text::Key("Draw 1 card"),
                            terms: None,
                        },
                        |g| g.queue(&[Effect::Draw(1)]),
                    ),
                })
            })],
            ..printed(&[OnFire(crate::ice::Risk::None); 3])
        },
    ),
    (
        "negotiator",
        &Definition {
            modifiers: &[Modifier::BreakWithCredits(2)],
            ..printed(&[Gain(2), TRASH_PROGRAM])
        },
    ),
    (
        "meru_mati",
        &Definition {
            protection: Some(crate::ice::Protection::Server("hq", 3)),
            ..printed(&[EndRun])
        },
    ),
    ("little_engine", &printed(&[EndRun, EndRun, RunnerGain(5)])),
    (
        "quicksand",
        &Definition {
            triggers: &[on(
                Event::Encountered,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            strength: Some(|p| p.power()),
            ..printed(&[EndRun])
        },
    ),
    ("tour_guide", &repeated_end(|p| p.rezzed_assets())),
    (
        "special_offer",
        &printed(&[Resolve(&[Effect::Gain(5), Effect::TrashSelf])]),
    ),
    ("brainstorm", &per_grip_card(CORE, Key("Do 1 core damage"))),
    (
        "dna_tracker",
        &printed(
            &[Resolve(&[
                Effect::Damage(Net, 1),
                Effect::Corp(CorpEffect::LoseRunnerCredits(2)),
            ]); 3],
        ),
    ),
    (
        "kakugo",
        &Definition {
            triggers: &[on(Event::PassedIce, Effect::Damage(Net, 1))],
            ..printed(&[EndRun])
        },
    ),
    (
        "seidr_adaptive_barrier",
        &Definition {
            strength: Some(|p| p.protecting_count() as i16),
            ..printed(&[EndRun])
        },
    ),
    (
        "self_adapting_code_wall",
        &Definition {
            modifiers: &[Modifier::CannotLower],
            ..printed(&[EndRun])
        },
    ),
    (
        "next_opal",
        &variable(
            Install(InstallFrom::Hq),
            Key("You may install 1 card from HQ."),
            RowCount::Before(|p| p.rezzed_subtype("next") as usize),
        ),
    ),
    ("najja_1_0", &bioroid(&[EndRun; 2])),
    ("endless_eula", &printed(&[pay_end(1); 6])),
    (
        "aimor",
        &printed(&[Resolve(&[
            Effect::TrashStack {
                by: Side::Corp,
                count: 3,
            },
            Effect::TrashSelf,
        ])]),
    ),
    (
        "watchtower",
        &printed(&[Resolve(&[Effect::Corp(CorpEffect::ToHq(
            crate::orders::Search::Unrestricted,
        ))])]),
    ),
    (
        "data_ward",
        &Definition {
            triggers: &[on(
                Event::Encountered,
                Effect::PayOr {
                    credits: 3,
                    penalty: Penalty::Tag,
                },
            )],
            ..printed(&[TAGGED_END; 4])
        },
    ),
    (
        "heimdall_2_0",
        &double_bioroid(&[
            CORE,
            Resolve(&[
                Effect::Damage(crate::behavior::Damage::Core, 1),
                Effect::Corp(CorpEffect::EndRun),
            ]),
            EndRun,
        ]),
    ),
    ("red_tape", &printed(&[Strengthen(3)])),
    (
        "eli_2_0",
        &double_bioroid(&[Resolve(&[Effect::OptionalDraw(1)]), EndRun, EndRun]),
    ),
    (
        "masvingo",
        &Definition {
            advanceable: true,
            triggers: &[on(Event::Rezzed, Effect::AddAdvancement(1))],
            ..repeated_end(|p| p.advancement() as usize)
        },
    ),
    (
        "next_diamond",
        &Definition {
            ice: Some(Ice {
                rez_adjustment: Some(|p| -p.rezzed_subtype("next")),
                ..ice(&[CORE, CORE, Trash(TrashTarget::INSTALLED)])
            }),
            ..Definition::EMPTY
        },
    ),
];
