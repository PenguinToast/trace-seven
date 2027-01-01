use crate::behavior::Immediate;
use crate::behavior::{
    Actions, Branch, Choice, Confirmation, Count, Damage, Decision, Label, Prompt, Scoring, when,
};
use crate::eligibility::Timing;
use crate::orders::modes::ModeId;
use crate::orders::modes::{Benefit::Labeled, Count as Modes, Menu, Progress};
use crate::orders::{Amount, Batch, Benefit, Counter, Filter, Install, Quote, Rule, Search};
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;
use crate::trace::{Bid, Trace};
use Side::{Corp, Runner};

// Overadvancement is measured at scoring. The benefit is a normal, orderable
// score ability, so the printed value alone can end the game first.
pub(crate) fn excess<const RATE: i16>(g: &mut dyn Actions) -> crate::behavior::Result {
    let extra = (g.context().advancement as i16 - 3).max(0);
    g.load_agenda_counters(Corp, extra / RATE)
}

const fn counters<const N: i16>(on: Event) -> crate::Trigger {
    crate::Trigger::bound(
        on,
        crate::TriggerCallback::AddCorpAgendaCounters(N, |g| g.add_agenda_counters(Corp, N)),
    )
}

macro_rules! strengthen {
    ($name:ident, $subtype:literal) => {
        pub(crate) const fn $name<const STRENGTH: i16, const CREDITS: i16>() -> Definition {
            Definition {
                modifiers: const { &[Modifier::IceStrengthOf($subtype, STRENGTH)] },
                triggers: const {
                    &[when(Event::Scored, |_| {
                        Decision::Apply(|g| {
                            g.gain(Corp, CREDITS * g.count(Count::RezzedIceOf($subtype)))
                        })
                    })]
                },
                ..Definition::EMPTY
            }
        }
    };
}
strengthen!(portals, "code gate");
strengthen!(cyberwalls, "barrier");

// Return the inspected cards before resolving any resulting trash triggers.
// Counts in the scheduled effects are fixed at the corresponding decision.
fn inspect_program(_: &crate::behavior::Context) -> Decision {
    const LOOK: u8 = 7;
    Decision::Choose(Choice {
        side: Corp,
        prompt: Prompt::Source,
        yes: Branch::steps(
            Label::Answer,
            &[
                Effect::Corp(CorpEffect::InspectRd(LOOK)),
                Effect::Corp(CorpEffect::Batch(Batch::TakeFromRd(LOOK))),
            ],
        ),
        no: Branch::pass(Label::Answer),
    })
}

pub(crate) const fn sentinel<const N: u8>() -> Definition {
    Definition {
        triggers: const {
            &[on(
                Event::CoreDamageSuffered,
                Effect::Damage(Damage::Net, N as u16),
            )]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn cleaners<const BONUS: u8>() -> Definition {
    Definition {
        modifiers: const { &[Modifier::MeatDamageBonus(BONUS)] },
        ..Definition::EMPTY
    }
}

pub(crate) const fn breaking_news<const TAGS: u8>() -> Definition {
    Definition {
        reactions: const {
            &[Reaction::when(Event::ScoredTurnEnded, |f| {
                f.scored_this_turn()
            })]
        },
        triggers: const {
            &[
                crate::combat::Instruction::ScoreTurnTags(TAGS).on(Event::Scored),
                on(Event::ScoredTurnEnded, Effect::RemoveTags(TAGS)),
            ]
        },
        ..Definition::EMPTY
    }
}

fn optional(prompt: &'static str, yes: Branch, no: Branch) -> Decision {
    Decision::Choose(Choice {
        side: Corp,
        prompt: Prompt::Message(Key(prompt)),
        yes,
        no,
    })
}

pub(crate) const fn income<const CLICKS: u8, const CREDITS: u8>() -> Definition {
    Definition {
        abilities: const {
            &[
                action(Cost::Click(CLICKS), &[Effect::Gain(CREDITS as i16)], |_| {
                    Offer::gain(CREDITS.into())
                })
                .income(),
            ]
        },
        ..Definition::EMPTY
    }
}

const fn stolen_value<const CHANGE: i16>() -> Definition {
    Definition {
        scoring: Some(&Scoring {
            active: |side, _| side == Runner,
            points: |printed, _| printed + CHANGE,
            ..Scoring::DEFAULT
        }),
        ..Definition::EMPTY
    }
}

fn dynamic_income(_: crate::ability::Counters) -> Offer {
    Offer {
        credit_gain: true,
        ..Offer::new(Key("Gain credits"))
    }
}

pub(crate) const fn hades_fragment<const COUNT: u8>() -> Definition {
    Definition {
        reactions: const { &[Reaction::when(Event::TurnStarted, |g| !g.archives_empty())] },
        triggers: const {
            &[on(
                Event::TurnStarted,
                Effect::Corp(CorpEffect::BottomFromArchives {
                    count: COUNT,
                    optional: true,
                }),
            )]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn astro<const OLDER: bool>() -> Definition {
    use crate::orders::Placement;
    const fn target(older: bool) -> Placement {
        if older {
            Placement::PreviouslyInstalled
        } else {
            Placement::Advanceable
        }
    }
    Definition {
        triggers: const { &[crate::Trigger::agenda_counters::<1>(Corp)] },
        timing: Timing {
            smart_stop: Some(|w| w.early_advance),
            ..Timing::DEFAULT
        },
        abilities: const {
            &[action(
                Cost::Agenda(1),
                const {
                    &[order(Orders::PlaceOn {
                        count: 1,
                        target: target(OLDER),
                    })]
                },
                |_| Offer {
                    badge: Badge::Verb(Key("Advance")),
                    ..Offer::new(Key("Place 1 advancement counter"))
                },
            )
            .useful_when(Requirement::AdvancementTarget(target(OLDER)))]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn utopia<const RATE: i16>() -> Definition {
    Definition {
        modifiers: const { &[Modifier::StealTaxPerAdvancement(RATE)] },
        ..Definition::EMPTY
    }
}

pub(crate) const fn firmware<const COUNT: i16>() -> Definition {
    use crate::orders::Placement::AdvanceableIce;
    Definition {
        triggers: const { &[counters::<COUNT>(Event::Scored)] },
        abilities: const {
            &[action(
                Cost::Agenda(1),
                const {
                    &[order(Orders::PlaceOn {
                        count: 1,
                        target: AdvanceableIce,
                    })]
                },
                |_| Offer {
                    badge: Badge::Verb(Key("Advance ice")),
                    ..Offer::new(Key("Advance ice"))
                },
            )
            .once()
            .requires(Requirement::AdvancementTarget(AdvanceableIce))]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn labyrinthine<const POWER: i16>() -> Definition {
    Definition {
        reactions: const { &[Reaction::when(Event::JackOutAttempt, |g| g.power() > 0)] },
        triggers: const {
            &[
                on(Event::Scored, Effect::Corp(CorpEffect::ChangePower(POWER))),
                when(Event::JackOutAttempt, |ctx| {
                    if !ctx.can_jack_out {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Corp,
                        prompt: Prompt::Message(Key("Prevent jack out?")),
                        yes: Branch::steps(
                            Label::AnswerWith(Key("Spend 1 power counter")),
                            &[Effect::PreventJackOut],
                        )
                        .spending_power(1),
                        no: Branch::pass(Label::Answer),
                    })
                }),
            ]
        },
        ..Definition::EMPTY
    }
}

const PICK: Effect = selection(Selection::Installed { margin: 0 });

pub(crate) const fn wotan<const COUNT: i16>() -> Definition {
    const {
        Definition {
            triggers: &[
                crate::Trigger::agenda_counters::<COUNT>(Corp),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.grant_approached_row())
                }),
            ],
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key("End the run.")),
                instruction: Subroutine::EndRun,
            }),
            timing: Timing {
                smart_stop: Some(|w| {
                    w.approached
                        .is_some_and(|p| p.card().has_subtype("bioroid"))
                }),
                ..Timing::DEFAULT
            },
            abilities: &[action(
                Cost::Agenda(1),
                &[Effect::Resolve(Event::Activated)],
                |_| {
                    let text = Key("[subroutine] End the run.");
                    Offer {
                        badge: Badge::Verb(text),
                        ..Offer::new(text)
                    }
                },
            )
            .requires(Requirement::ApproachingRezzed("bioroid"))],
            ..Definition::EMPTY
        }
    }
}

pub(crate) const fn award_bait<const LIMIT: u8>() -> Definition {
    const {
        Definition {
            modifiers: &[Modifier::RevealFromRd],
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Corp),
                prompt: "Advancement counters",
                optional: true,
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: Destination::OfferCounters(Counter::Advancement, LIMIT),
                ..Pick::trash(|t| t.advanceable)
            })),
            triggers: &[on(Event::Accessed, PICK)],
            ..Definition::EMPTY
        }
    }
}

pub(crate) const fn helium<const LIMIT: u8>() -> Definition {
    const {
        Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: None,
                prompt: "Power counters",
                optional: true,
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: Destination::OfferCounters(Counter::Power, LIMIT),
                ..Pick::trash(|t| t.power > 0)
            })),
            triggers: &[on(Event::Scored, PICK)],
            ..Definition::EMPTY
        }
    }
}

pub(crate) const fn license<const COUNT: u16>() -> Definition {
    const {
        Definition {
            order_rule: Some(&Rule::Install(Install {
                filter: Filter::AssetOrUpgrade,
                prompt: "Install and rez",
                price: crate::orders::InstallPrice::Free,
                quote: true,
                after: Some(|_| Some(Benefit::RezFree)),
                ..Install::DEFAULT
            })),
            triggers: &[on(
                Event::Scored,
                order(Orders::InstallSeveral {
                    origin: Origin::HandOrArchives,
                    left: COUNT,
                }),
            )],
            ..Definition::EMPTY
        }
    }
}

pub(crate) const fn ares<const BASE: usize>() -> Definition {
    Definition {
        scoring: Some(&Scoring {
            overadvance: Some(1),
            ..Scoring::DEFAULT
        }),
        triggers: const {
            &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    let count = g.context().advancement.saturating_sub(BASE) as u16;
                    g.queue(&[Effect::Corp(CorpEffect::TrashRig {
                        count,
                        publicity: 1,
                    })])
                })
            })]
        },
        ..Definition::EMPTY
    }
}

fn random_grip(ctx: &crate::behavior::Context) -> Decision {
    if ctx.stats.grip > 0 {
        Decision::Apply(|g| g.trash_random_grip())
    } else {
        Decision::Done
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "armored_servers",
        &Definition {
            triggers: &[counters::<1>(Event::Scored)],
            abilities: &[
                action(Cost::Agenda(1), &[Effect::GripRunCost(1)], |_| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(Key("Trash from grip to break or jack out"))
                })
                .requires(Requirement::DuringRun),
            ],
            ..Definition::EMPTY
        },
    ),
    ("accelerated_beta_test", &beta_test::<3>()),
    (
        "glenn_station",
        &Definition {
            storage: Some(crate::selection::Storage {
                limit: 1,
                faceup: Some(false),
                ..crate::selection::Storage::CORP
            }),
            abilities: &[crate::ability::bound_action(
                Cost::Click(1),
                |c| {
                    if c.held {
                        Effect::RetrieveStored
                    } else {
                        Effect::Corp(CorpEffect::StoreFromHq)
                    }
                },
                |c| Offer {
                    badge: Badge::Verb(Key("HQ")),
                    ..Offer::new(Key(if c.held {
                        "Add to HQ"
                    } else {
                        "Host a card from HQ"
                    }))
                },
            )
            .requires(Requirement::Any(&[
                Requirement::Hq,
                Requirement::HostedPile,
            ]))],
            ..Definition::EMPTY
        },
    ),
    (
        "bacterial_programming",
        &Definition {
            triggers: &[
                when(Event::Scored, inspect_program),
                when(Event::Stolen, inspect_program),
            ],
            batch: Some(|step| {
                use crate::batches::{Plan, Steps};
                match step {
                    Batch::TakeFromRd(_) => Plan {
                        after: |result, inspected| {
                            let count = result.remaining(inspected)?;
                            Ok((count > 0)
                                .then_some(Effect::Corp(CorpEffect::Batch(Batch::PartitionRd(
                                    count,
                                ))))
                                .into_iter()
                                .collect())
                        },
                        ..Plan::DEFAULT
                    },
                    Batch::PartitionRd(_) => Plan {
                        after: |result, inspected| {
                            let kept = result.remaining(inspected)?;
                            let mut steps = Steps::new();
                            if kept > 1 {
                                steps.push(Effect::OrderRd {
                                    side: Corp,
                                    count: kept,
                                });
                            }
                            if kept > 0 {
                                steps.push(Effect::Corp(CorpEffect::ReturnToRd(kept)));
                            }
                            if result.moved > 0 {
                                steps.push(Effect::Corp(CorpEffect::TrashRdRange {
                                    offset: kept,
                                    count: result.count()?,
                                }));
                            }
                            Ok(steps)
                        },
                        ..Plan::DEFAULT
                    },
                    _ => Plan::DEFAULT,
                }
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "sensor_net_activation",
        &Definition {
            modifiers: &[Modifier::TemporaryRezSubtype("bioroid")],
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| g.add_agenda_counters(Corp, 1))
            })],
            abilities: &[action(
                Cost::Agenda(1),
                &[Effect::Corp(CorpEffect::TemporaryRez)],
                |_| Offer {
                    badge: Badge::Verb(Key("Rez")),
                    ..Offer::new(Key("Rez"))
                },
            )
            .useful_when(Requirement::TemporaryRezTarget)],
            ..Definition::EMPTY
        },
    ),
    (
        "director_haas_pet_project",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::BuildRemote {
                    previous: None,
                    left: 3,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "timely_public_release",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| g.add_agenda_counters(Corp, 1))
            })],
            abilities: &[action(
                Cost::Agenda(1),
                &[Effect::Corp(CorpEffect::InstallIceAnywhere)],
                |_| Offer {
                    badge: Badge::Verb(Key("Install ice")),
                    ..Offer::new(Key("Install ice"))
                },
            )
            .useful_when(Requirement::InstallableIce)],
            ..Definition::EMPTY
        },
    ),
    (
        "degree_mill",
        &Definition {
            steal_requirement: crate::StealRequirement::Cards(
                crate::StealCards::ShuffleInstalled { count: 2 },
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "dedicated_neural_net",
        &Definition {
            triggers: &[on(Event::FirstHqSuccess, Effect::Psi(None))],
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::ChooseHq,
                Key("Access"),
                Key("Corp chooses the HQ cards"),
                &[],
                &[Effect::Corp(CorpEffect::GrantHqSelection)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "brain_rewiring",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::PayToBottomGrip { draw: 1 }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "personality_profiles",
        &Definition {
            triggers: &[
                when(Event::HeapInstalled, random_grip),
                when(Event::SearchedStack, random_grip),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "better_citizen_program",
        &Definition {
            reactions: &[Reaction::when(Event::FirstRunOrBreaker, |f| !f.used())],
            triggers: &[
                on(Event::FirstRunOrBreaker, Effect::MarkUsed),
                when(Event::FirstRunOrBreaker, |_| {
                    Decision::Choose(Choice {
                        side: Corp,
                        prompt: Prompt::Message(Key("Give 1 tag")),
                        yes: Branch::steps(Label::Answer, &[Effect::Tag(1)]),
                        no: Branch::steps(Label::Answer, &[]),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "standoff",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::AlternateTrash {
                    side: Side::Runner,
                    reward: 5,
                    draw: 1,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "mandatory_seed_replacement",
        &Definition {
            triggers: &[on(Event::Scored, Effect::Corp(CorpEffect::SwapIce(None)))],
            ..Definition::EMPTY
        },
    ),
    (
        "reeducation",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::Batch(Batch::BottomHq)),
            )],
            batch: Some(|_| crate::batches::Plan {
                verb: Some("Move"),
                after: |result, _| {
                    let count = result.count()?;
                    if count == 0 {
                        return Ok(crate::batches::Steps::new());
                    }
                    Ok(smallvec::smallvec![
                        Effect::Draw(count),
                        Effect::RandomGripToBottomIfAble(count)
                    ])
                },
                ..crate::batches::Plan::DEFAULT
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "successful_field_test",
        &Definition {
            order_rule: Some(&Rule::Install(Install {
                repeat: true,
                prompt: "Install",
                decline: Some("Done"),
                price: crate::orders::InstallPrice::Free,
                ..Install::DEFAULT
            })),
            triggers: &[on(Event::Scored, order(Orders::InstallFrom(Origin::Hand)))],
            ..Definition::EMPTY
        },
    ),
    (
        "new_construction",
        &Definition {
            modifiers: &[Modifier::InstallFaceup],
            order_rule: Some(&Rule::Install(Install {
                new_remote: true,
                prompt: "New remote",
                filter: Filter::Root,
                purpose: false,
                after: Some(|f| (f.source_advancement >= 5).then_some(Benefit::RezFree)),
                ..Install::DEFAULT
            })),
            triggers: &[on(
                Event::Advanced,
                order(Orders::InstallFrom(Origin::Hand)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "rebranding_team",
        &Definition {
            modifiers: &[Modifier::AssetSubtype("advertisement")],
            ..Definition::EMPTY
        },
    ),
    (
        "the_future_perfect",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::StealUninstalled,
                Key("Steal"),
                Key("Can’t steal"),
                &[],
                &[Effect::Corp(CorpEffect::PreventSteal)],
            )),
            triggers: &[on(Event::AccessedUninstalled, Effect::Psi(None))],
            ..Definition::EMPTY
        },
    ),
    (
        "advanced_concept_hopper",
        &Definition {
            order_rule: Some(&Rule::Modes(Menu {
                count: Modes::One(None),
                rows: &[
                    (ModeId::Draw, Labeled(Key("Draw"), &[Effect::Draw(1)])),
                    (
                        ModeId::Gain,
                        Labeled(Number("Gain {0}₡", 1), &[Effect::Gain(1)]),
                    ),
                    (ModeId::Decline, Labeled(Key("Decline"), &[])),
                ],
                install: None,
                public_trigger: Some(Event::FirstRunStarted),
            })),
            triggers: &[on(
                Event::FirstRunStarted,
                order(Orders::Modes(Progress::First)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ar_enhanced_security",
        &Definition {
            triggers: &[on(Event::FirstCorpCardTrashedByRunner, Effect::Tag(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "unorthodox_predictions",
        &Definition {
            order_rule: Some(&Rule::BreakRestriction(&[
                Class::Sentry,
                Class::CodeGate,
                Class::Barrier,
            ])),
            triggers: &[on(Event::Scored, order(Orders::BlockBreaks))],
            ..Definition::EMPTY
        },
    ),
    ("project_ares", &ares::<4>()),
    (
        "remote_enforcement",
        &Definition {
            order_rule: Some(&Rule::Install(Install {
                filter: Filter::Ice,
                remote: true,
                purpose: false,
                prompt: "Install ice",
                decline: Some("Skip search"),
                empty_hint: Some("No eligible ice"),
                after: Some(|_| {
                    Some(Benefit::WaiveRezCredits {
                        waiver: crate::orders::RezWaiver::RezCost,
                        reveal_if_unrezzed: false,
                    })
                }),
                ..Install::DEFAULT
            })),
            triggers: &[on(
                Event::Scored,
                order(Orders::InstallFrom(Origin::Search)),
            )],
            ..Definition::EMPTY
        },
    ),
    ("license_acquisition", &license::<1>()),
    ("helium_3_deposit", &helium::<2>()),
    ("award_bait", &award_bait::<2>()),
    (
        "hollywood_renovation",
        &Definition {
            modifiers: &[Modifier::InstallFaceup],
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Corp),
                optional: true,
                prompt: "Place {0}",
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: Destination::Advance(|n| if n >= 6 { 2 } else { 1 }),
                ..Pick::trash(|t| !t.source && t.advanceable)
            })),
            triggers: &[on(Event::Advanced, PICK)],
            ..Definition::EMPTY
        },
    ),
    (
        "puppet_master",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Corp),
                optional: true,
                prompt: "Place {0}",
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: Destination::Advance(|_| 1),
                ..Pick::trash(|t| t.advanceable)
            })),
            triggers: &[on(Event::SuccessfulRun, PICK)],
            ..Definition::EMPTY
        },
    ),
    (
        "jumon",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Corp),
                remote_root: true,
                prompt: "Place {0}",
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: Destination::Advance(|_| 2),
                ..Pick::trash(|_| true)
            })),
            reactions: &[Reaction::when(Event::ScoredTurnEnded, |f| f.has_target())],
            triggers: &[on(Event::ScoredTurnEnded, PICK)],
            ..Definition::EMPTY
        },
    ),
    ("project_wotan", &wotan::<3>()),
    (
        "improved_tracers",
        &Definition {
            modifiers: &[
                Modifier::IceStrengthOf("tracer", 1),
                Modifier::SubroutineTraceBonus(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "eden_fragment",
        &Definition {
            modifiers: &[Modifier::FirstIceInstallFree],
            ..Definition::EMPTY
        },
    ),
    (
        "oaktown_renovation",
        &Definition {
            modifiers: &[Modifier::InstallFaceup],
            triggers: &[
                crate::economy::Income::Advancement(|n| if n >= 5 { 3 } else { 2 })
                    .on(Event::Advanced),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "underway_renovation",
        &Definition {
            modifiers: &[Modifier::InstallFaceup],
            triggers: &[when(Event::Advanced, |_| {
                Decision::Apply(|g| {
                    let mill = if g.context().advancement >= 4 { 2 } else { 1 };
                    g.queue(&[Effect::TrashStack {
                        by: Side::Corp,
                        count: mill,
                    }])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "city_works_project",
        &Definition {
            modifiers: &[Modifier::InstallFaceup],
            scoring: Some(&Scoring {
                overadvance: Some(1),
                ..Scoring::DEFAULT
            }),
            triggers: &[crate::combat::Access::Damage {
                credits: 0,
                hit: crate::combat::ScaledDamage::advanced(Damage::Meat, 2, 1),
            }
            .on(Event::AccessedInstalled)],
            ..Definition::EMPTY
        },
    ),
    (
        "research_grant",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Corp),
                prompt: "Score",
                optional: true,
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: Destination::Score,
                ..Pick::trash(|t| t.same_print && t.can_score)
            })),
            triggers: &[on(Event::Scored, PICK)],
            ..Definition::EMPTY
        },
    ),
    (
        "project_kusanagi",
        &Definition {
            scoring: Some(&Scoring {
                overadvance: Some(1),
                ..Scoring::DEFAULT
            }),
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    g.add_agenda_counters(Corp, (g.context().advancement as i16 - 2).max(0))
                })
            })],
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key("Do 1 net damage")),
                instruction: Subroutine::Damage(crate::ice::Hit::net(1)),
            }),
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Corp),
                prompt: "Ice",
                purpose: crate::selection::PickPurpose::Unspecified,
                destination: Destination::GrantSubroutine,
                ..Pick::trash(|t| t.card.kind == trace7_catalog::Kind::Ice)
            })),
            abilities: &[action(Cost::Agenda(1), &[PICK], |_| Offer {
                badge: Badge::Verb(Key("Subroutines")),
                ..Offer::new(Key("Do 1 net damage"))
            })
            .requires(Requirement::DuringRun)],
            ..Definition::EMPTY
        },
    ),
    ("firmware_updates", &firmware::<3>()),
    ("utopia_fragment", &utopia::<2>()),
    ("labyrinthine_servers", &labyrinthine::<2>()),
    (
        "ancestral_imager",
        &Definition {
            triggers: &[on(Event::JackedOut, Effect::Damage(Damage::Net, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "paper_trail",
        &Definition {
            trace: Some(&Trace::new(
                6,
                Key("Trash all connections and jobs"),
                &[Effect::Resolve(Event::Activated)],
            )),
            triggers: &[
                on(Event::Scored, Effect::Trace(Bid::ABILITY)),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.trash_resource_subtypes(&["connection", "job"]))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "obokata_protocol",
        &Definition {
            steal_requirement: crate::StealRequirement::Net(4),
            ..Definition::EMPTY
        },
    ),
    ("encrypted_portals", &portals::<1, 1>()),
    ("superior_cyberwalls", &cyberwalls::<1, 1>()),
    (
        "water_monopoly",
        &Definition {
            modifiers: &[Modifier::PhysicalResourceTax(1)],
            ..Definition::EMPTY
        },
    ),
    ("astroscript_pilot_program", &astro::<false>()),
    (
        "house_of_knives",
        &Definition {
            triggers: &[counters::<3>(Event::Scored)],
            timing: Timing {
                // A jack out or an end-run subroutine can close the
                // last chance to deal lethal damage before approach.
                smart_stop: Some(|w| w.grip == 0 || w.paid == PaidWindow::ApproachServer),
                ..Timing::DEFAULT
            },
            abilities: &[
                action(Cost::Agenda(1), &[Effect::Damage(Damage::Net, 1)], |_| {
                    Offer {
                        badge: Badge::Verb(Key("1 net damage")),
                        ..Offer::new(Key("1 net damage"))
                    }
                })
                .requires(Requirement::OncePerRun),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "ssl_endorsement",
        &Definition {
            scoring: Some(&Scoring {
                active: |_, _| true,
                ..Scoring::CORP_EFFECT
            }),
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.credits() > 0)],
            triggers: &[
                on(Event::Scored, Effect::Store(9)),
                on(Event::Stolen, Effect::Store(9)),
                when(Event::TurnStarted, |_| {
                    Decision::Choose(Choice {
                        side: Corp,
                        prompt: Prompt::Source,
                        yes: Branch::steps(
                            Label::AnswerWith(Number("Take {0}₡", 3)),
                            &[Effect::Take(3)],
                        ),
                        no: Branch::steps(Label::Answer, &[]),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "graft",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::ToHq(Search::Many {
                    count: 3,
                    optional: true,
                    reveal: true,
                })),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_sales_team",
        &Definition {
            reactions: &[
                Reaction::when(Event::TurnStarted, |g| g.credits() > 0),
                Reaction::when(Event::OpponentTurnStarted, |g| g.credits() > 0),
            ],
            triggers: &[
                on(Event::Scored, Effect::Store(10)),
                on(Event::TurnStarted, Effect::Take(1)),
                on(Event::OpponentTurnStarted, Effect::Take(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "voting_machine_initiative",
        &Definition {
            reactions: &[Reaction::when(Event::OpponentTurnStarted, |g| {
                g.agenda() > 0
            })],
            triggers: &[
                counters::<3>(Event::Scored),
                when(Event::OpponentTurnStarted, |_| {
                    Decision::Choose(Choice {
                        side: Corp,
                        prompt: Prompt::Source,
                        yes: Branch::before(
                            Label::AnswerWith(Key("Spend 1 agenda counter")),
                            Immediate::SpendAgendaCounters(1),
                            &[Effect::LoseClicks(Runner, 1)],
                        ),
                        no: Branch::pass(Label::Answer),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "bifrost_array",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::RepeatScore { optional: true }),
            )],
            ..Definition::EMPTY
        },
    ),
    ("the_cleaners", &cleaners::<1>()),
    ("breaking_news", &breaking_news::<2>()),
    ("sentinel_defense_program", &sentinel::<1>()),
    (
        "viral_weaponization",
        &Definition {
            reactions: &[Reaction::when(Event::ScoredTurnEnded, |f| {
                f.scored_this_turn()
            })],
            triggers: &[
                when(Event::Scored, |_| {
                    Decision::Apply(|g| g.mark_scored_this_turn(true))
                }),
                when(Event::ScoredTurnEnded, |_| {
                    Decision::Apply(|g| g.damage(g.context().stats.grip, Damage::Net))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "net_quarantine",
        &Definition {
            scoring: Some(&Scoring::CORP_EFFECT),
            modifiers: &[
                crate::Modifier::IgnoreFirstTraceLink,
                crate::Modifier::IncomePerTraceCredits(2),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "ikawah_project",
        &Definition {
            steal_fee: 2,
            steal_clicks: 1,
            ..Definition::EMPTY
        },
    ),
    // Core set and Genesis.
    (
        "posted_bounty",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Corp,
                    prompt: Prompt::Message(Key("Forfeit this agenda")),
                    yes: Branch::forfeiting_self(
                        Confirmation::Forfeit,
                        [Effect::Tag(1), Effect::BadPublicity(1)],
                    ),
                    no: Branch::pass(Confirmation::Forfeit),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "restructured_datapool",
        &Definition {
            trace: Some(&Trace::new(2, Number("Give {0} tag", 1), &[Effect::Tag(1)])),
            abilities: &[action(
                Cost::Click(1),
                &[Effect::Trace(Bid::ABILITY)],
                |_| Offer {
                    detail: Some(Number("Give {0} tag", 1)),
                    ..Offer::new(Number("Trace {0}", 2))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "project_atlas",
        &Definition {
            ai: &[crate::ai::Hint::Scoring(crate::ai::ScoringTool::Search)],
            scoring: Some(&Scoring {
                overadvance: Some(1),
                ..Scoring::DEFAULT
            }),
            triggers: &[when(Event::Scored, |_| Decision::Apply(excess::<1>))],
            abilities: &[action(
                Cost::Agenda(1),
                &[Effect::Corp(CorpEffect::ToHq(Search::Reveal))],
                |_| Offer {
                    badge: Badge::Verb(Key("Search R&D?")),
                    ..Offer::new(Key("Search for a card to reveal"))
                },
            )
            .useful_when(Requirement::Rd)],
            ..Definition::EMPTY
        },
    ),
    (
        "project_vitruvius",
        &Definition {
            scoring: Some(&Scoring {
                overadvance: Some(1),
                ..Scoring::DEFAULT
            }),
            triggers: &[when(Event::Scored, |_| Decision::Apply(excess::<1>))],
            abilities: &[action(
                Cost::Agenda(1),
                &[Effect::Corp(CorpEffect::ToHq(Search::Archives))],
                |_| Offer {
                    badge: Badge::Verb(Key("Add a card to HQ")),
                    ..Offer::new(Key("Return an Archives card to HQ"))
                },
            )
            .useful_when(Requirement::Archives)],
            ..Definition::EMPTY
        },
    ),
    (
        "fetal_ai",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(
                Event::AccessedOutsideArchives,
                Effect::Damage(Damage::Net, 2),
            )],
            steal_fee: 2,
            ..Definition::EMPTY
        },
    ),
    (
        "executive_retreat",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    g.load_agenda_counters(Corp, 1)?;
                    g.shuffle_hq_into_rd();
                    Ok(())
                })
            })],
            abilities: &[action(Cost::ClickAgenda(1), &[Effect::Draw(5)], |_| {
                Offer {
                    badge: Badge::Verb(Number("Draw {0}", 5)),
                    ..Offer::new(Number("Draw {0} cards", 5))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hostile_takeover",
        &Definition {
            triggers: &[on(Event::Scored, Effect::gain_and_take_publicity(7, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "nisei_mk_ii",
        &Definition {
            triggers: &[crate::Trigger::agenda_counters::<1>(Corp)],
            timing: Timing::END_RUN,
            abilities: &[
                action(Cost::Agenda(1), &[Effect::Corp(CorpEffect::EndRun)], |_| {
                    Offer::new(Key("End the run"))
                })
                .requires(Requirement::DuringRun),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "priority_requisition",
        &Definition {
            triggers: &[on(Event::Scored, Effect::OptionalRezIce)],
            ..Definition::EMPTY
        },
    ),
    (
        "private_security_force",
        &Definition {
            abilities: &[
                action(Cost::Click(1), &[Effect::Damage(Damage::Meat, 1)], |_| {
                    Offer::new(Key("Do 1 meat damage"))
                })
                .requires(Requirement::Tagged),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mandatory_upgrades",
        &Definition {
            modifiers: &[Modifier::CorpClicks(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "braintrust",
        &Definition {
            scoring: Some(&Scoring {
                overadvance: Some(2),
                ..Scoring::DEFAULT
            }),
            triggers: &[when(Event::Scored, |_| Decision::Apply(excess::<2>))],
            modifiers: &[Modifier::IceRezDiscountPerAgendaCounter(1)],
            ..Definition::EMPTY
        },
    ),
    ("government_contracts", &income::<2, 4>()),
    (
        "project_beale",
        &Definition {
            scoring: Some(&Scoring {
                points: |printed, n| printed + n,
                overadvance: Some(2),
                ..Scoring::DEFAULT
            }),
            triggers: &[when(Event::Scored, |_| Decision::Apply(excess::<2>))],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_war",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    let credits = g.context().stats.corp_credits;
                    g.gain(Corp, if credits >= 7 { 7 } else { -credits })
                })
            })],
            ..Definition::EMPTY
        },
    ),
    // Creation and Control and Spin.
    (
        "character_assassination",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::TrashResources {
                    count: 1,
                    optional: false,
                    unpreventable: true,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "efficiency_committee",
        &Definition {
            ai: &[crate::ai::Hint::Scoring(
                crate::ai::ScoringTool::LockAdvance,
            )],
            triggers: &[
                crate::Trigger::agenda_counters::<3>(Corp),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| {
                        g.prevent_advance_this_turn();
                        Ok(())
                    })
                }),
            ],
            abilities: &[action(
                Cost::ClickAgenda(1),
                &[Effect::GainClicks(2), Effect::Resolve(Event::Activated)],
                |_| Offer {
                    detail: Some(Key("Cannot advance this turn.")),
                    ..Offer::new(Key("Gain [click][click]."))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    ("gila_hands_arcology", &income::<2, 3>()),
    (
        "geothermal_fracking",
        &Definition {
            triggers: &[crate::Trigger::agenda_counters::<2>(Corp)],
            abilities: &[action(
                Cost::ClickAgenda(1),
                &[Effect::gain_and_take_publicity(7, 1)],
                |_| Offer {
                    detail: Some(Key("Take 1 bad publicity")),
                    ..Offer::new(Number("Gain {0}₡", 7))
                },
            )
            .income()],
            ..Definition::EMPTY
        },
    ),
    (
        "clone_retirement",
        &Definition {
            triggers: &[
                on(Event::Scored, order(Orders::ChooseAmount)),
                on(Event::Stolen, Effect::BadPublicity(1)),
            ],
            amount: Some(&Amount::remove_publicity::<1>(|_| {
                Some(Number("Remove {0} bad publicity?", 1))
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "profiteering",
        &Definition {
            ai: &[crate::ai::Hint::PublicityIncome],
            amount: Some(&Amount {
                play_cost: false,
                confirm_zero: false,
                numeric: true,
                prompt: |_| None,
                purpose: crate::selection::PickPurpose::Unspecified,
                limit: |_| 3,
                preferred: |_, _| 0,
                quote: |_, n| Quote {
                    label: None,
                    pay: None,
                    remove_tags: 0,
                    then: smallvec::smallvec![Effect::BadPublicity(n as u8), Effect::Gain(n * 5)],
                },
            }),
            triggers: &[on(Event::Scored, order(Orders::ChooseAmount))],
            ..Definition::EMPTY
        },
    ),
    (
        "tgtbt",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(Event::Accessed, Effect::Tag(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "veterans_program",
        &Definition {
            triggers: &[on(Event::Scored, order(Orders::ChooseAmount))],
            amount: Some(&Amount::remove_publicity::<2>(|b| {
                Some(Number("Remove {0} bad publicity?", b.bad_pub.min(2).into()))
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "market_research",
        &Definition {
            scoring: Some(&Scoring::COUNTER_BONUS),
            triggers: &[crate::Trigger::if_tagged(Event::Scored, |g| {
                g.load_agenda_counters(Corp, 1)
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "vulcan_coverup",
        &Definition {
            triggers: &[
                on(Event::Scored, Effect::Damage(Damage::Meat, 2)),
                on(Event::Stolen, Effect::BadPublicity(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "napd_contract",
        &Definition {
            requirement: Some(|s| i16::from(s.bad_pub)),
            steal_fee: 4,
            ..Definition::EMPTY
        },
    ),
    // Honor and Profit, Lunar, Order and Chaos.
    (
        "domestic_sleepers",
        &Definition {
            scoring: Some(&Scoring::COUNTER_BONUS),
            triggers: &[counters::<1>(Event::Activated)],
            abilities: &[action(
                Cost::Click(3),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer::new(Key("Agenda counter")),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "medical_breakthrough",
        &Definition {
            modifiers: &[Modifier::RequirementPerScoredCopy(-1)],
            ..Definition::EMPTY
        },
    ),
    (
        "philotic_entanglement",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    let cards = g.count(Count::RunnerAgendas);
                    g.damage(cards as usize, Damage::Net)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "chronos_project",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    g.remove_from_heap(None);
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    ("government_takeover", &income::<1, 3>()),
    (
        "high_risk_investment",
        &Definition {
            triggers: &[
                counters::<1>(Event::Scored),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.gain(Corp, g.context().stats.runner_credits))
                }),
            ],
            abilities: &[action(
                Cost::ClickAgenda(1),
                &[Effect::Resolve(Event::Activated)],
                dynamic_income,
            )],
            ..Definition::EMPTY
        },
    ),
    // SanSan, Mumbad and Flashpoint.
    (
        "genetic_resequencing",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::OptionalAgendaCounter),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "15_minutes",
        &Definition {
            ai: &[crate::ai::Hint::ShuffleFromRunnerScore],
            scoring: Some(&Scoring {
                score_effect: Some(Side::Corp),
                abilities: crate::behavior::AgendaAbilities::AlsoInRunnerScore,
                ..Scoring::DEFAULT
            }),
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| g.shuffle_self_into_rd())
            })],
            abilities: &[action(
                Cost::Click(1),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer::new(Key("Shuffle into R&D")),
            )],
            ..Definition::EMPTY
        },
    ),
    ("hades_fragment", &hades_fragment::<1>()),
    (
        "the_future_is_now",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::ToHq(Search::Any)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "crisis_management",
        &Definition {
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.tagged())],
            triggers: &[on(Event::TurnStarted, Effect::Damage(Damage::Meat, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "explode_a_palooza",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, |_| {
                Decision::Choose(Choice {
                    side: Corp,
                    prompt: Prompt::Source,
                    yes: Branch::steps(
                        Label::AnswerWith(Number("Gain {0}₡", 5)),
                        &[Effect::Gain(5)],
                    ),
                    no: Branch::steps(Label::Answer, &[]),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "self_destruct_chips",
        &Definition {
            modifiers: &[Modifier::MaxRunnerHand(-1)],
            ..Definition::EMPTY
        },
    ),
    // No additional rules text. Scoring uses its printed value.
    ("vanity_project", &Definition::EMPTY),
    (
        "quantum_predictive_model",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, |c| {
                if c.stats.tagged {
                    Decision::Apply(|g| g.add_to_score(Corp, 1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    ("global_food_initiative", &stolen_value::<-1>()),
    (
        "remote_data_farm",
        &Definition {
            modifiers: &[Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "improved_protein_source",
        &Definition {
            triggers: &[
                when(Event::Scored, |_| Decision::Apply(|g| g.gain(Runner, 4))),
                when(Event::Stolen, |_| Decision::Apply(|g| g.gain(Runner, 4))),
            ],
            ..Definition::EMPTY
        },
    ),
    ("merger", &stolen_value::<1>()),
    (
        "show_of_force",
        &Definition {
            triggers: &[on(Event::Scored, Effect::Damage(Damage::Meat, 2))],
            ..Definition::EMPTY
        },
    ),
    // Red Sand and Kitara.
    (
        "escalate_vitriol",
        &Definition {
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| {
                    g.gain(Corp, crate::tag_amount(g.context().stats.effective_tags))
                })
            })],
            abilities: &[action(
                Cost::Click(1),
                &[Effect::Resolve(Event::Activated)],
                dynamic_income,
            )
            .once()],
            ..Definition::EMPTY
        },
    ),
    (
        "meteor_mining",
        &Definition {
            amount: Some(&Amount {
                play_cost: false,
                confirm_zero: false,
                numeric: false,
                prompt: |_| None,
                purpose: crate::selection::PickPurpose::Unspecified,
                limit: |b| if b.effective_tags >= 2 { 2 } else { 1 },
                preferred: |_, _| 0,
                quote: |_, n| {
                    let (label, then) = match n {
                        0 => (Number("Gain {0}₡", 7), smallvec::smallvec![Effect::Gain(7)]),
                        2 => (
                            Number("{0} meat damage", 7),
                            smallvec::smallvec![Effect::Damage(Damage::Meat, 7)],
                        ),
                        _ => (Key("Decline"), smallvec::SmallVec::new()),
                    };
                    Quote {
                        label: Some(label),
                        pay: None,
                        remove_tags: 0,
                        then,
                    }
                },
            }),
            triggers: &[on(Event::Scored, order(Orders::ChooseAmount))],
            ..Definition::EMPTY
        },
    ),
    (
        "next_wave_2",
        &Definition {
            triggers: &[
                when(Event::Scored, |_| {
                    Decision::Apply(|g| {
                        if g.count(Count::RezzedSubtype("next")) > 0 {
                            g.queue(&[Effect::Resolve(Event::Activated)])?;
                        }
                        Ok(())
                    })
                }),
                when(Event::Activated, |_| {
                    optional(
                        "1 core damage",
                        Branch::impact(
                            Label::Answer,
                            crate::combat::Impact::Damage(Damage::Core, 1),
                        ),
                        Branch::pass(Label::Answer),
                    )
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "cfc_excavation_contract",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    let n = g.count(Count::RezzedSubtype("bioroid"));
                    g.gain(Corp, n * 2)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "elective_upgrade",
        &Definition {
            triggers: &[counters::<2>(Event::Scored)],
            abilities: &[action(Cost::ClickAgenda(1), &[Effect::GainClicks(2)], |_| {
                Offer::new(Key("Gain 2 clicks"))
            })
            .once()],
            ..Definition::EMPTY
        },
    ),
    (
        "illicit_sales",
        &Definition {
            triggers: &[
                when(Event::Scored, |ctx| {
                    optional(
                        "Take 1 bad publicity",
                        Branch::steps(
                            Label::Answer,
                            &[Effect::BadPublicity(1), Effect::Resolve(Event::Activated)],
                        ),
                        Branch::immediate(Label::Answer, sales(ctx)),
                    )
                }),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| sales(&g.context()).apply(g))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "armed_intimidation",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Runner,
                    prompt: Prompt::Source,
                    yes: Branch::steps(
                        Label::Choice(Number("{0} meat damage", 5)),
                        &[Effect::Damage(Damage::Meat, 5)],
                    ),
                    no: Branch::steps(Label::Choice(Key("Take 2 tags")), &[Effect::Tag(2)]),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hyperloop_extension",
        &Definition {
            triggers: &[
                on(Event::Scored, Effect::Gain(3)),
                on(Event::Stolen, Effect::Gain(3)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "fly_on_the_wall",
        &Definition {
            triggers: &[on(Event::Scored, Effect::Tag(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "broad_daylight",
        &Definition {
            triggers: &[
                when(Event::Scored, |ctx| {
                    optional(
                        "Take 1 bad publicity",
                        Branch::steps(
                            Label::Answer,
                            &[Effect::BadPublicity(1), Effect::Resolve(Event::Activated)],
                        ),
                        Branch::immediate(Label::Answer, daylight(ctx)),
                    )
                }),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| daylight(&g.context()).apply(g))
                }),
            ],
            abilities: &[action(
                Cost::ClickAgenda(1),
                &[Effect::Damage(Damage::Meat, 2)],
                |_| Offer::new(Number("{0} meat damage", 2)),
            )
            .once()],
            ..Definition::EMPTY
        },
    ),
];

fn sales(ctx: &crate::behavior::Context) -> Immediate {
    Immediate::Gain(Corp, i16::from(ctx.stats.bad_pub) * 3)
}

fn daylight(ctx: &crate::behavior::Context) -> Immediate {
    Immediate::AddAgendaCounters(Corp, i16::from(ctx.stats.bad_pub))
}

pub(crate) const fn beta_test<const COUNT: u8>() -> Definition {
    use crate::orders::{Benefit, Build, Filter, Install, InstallPrice, Rule};
    Definition {
        order_rule: Some(&Rule::Install(Install {
            filter: Filter::Ice,
            price: InstallPrice::Free,
            after: Some(|_| Some(Benefit::RezFree)),
            ..Install::DEFAULT
        })),
        triggers: const {
            &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::Build(Build::OfferTop(COUNT))),
            )]
        },
        ..Definition::EMPTY
    }
}
