pub(crate) mod trace;
use crate::batches::Plan;
use crate::condition::Host;
use crate::ice::{Hit, Row, RowLabel};

use crate::behavior::{Count, Damage, Decision, Naming, when};
use crate::orders::{Batch, Benefit, Filter, Install, Rule, Search};
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;

const SWEEPS: crate::economy::CreditRule = crate::economy::CreditRule::PerGripCard;

pub(crate) const fn fixed_income<const AMOUNT: i16>() -> Definition {
    const {
        Definition {
            ai: &[Hint::Refill, Hint::NetIncome],
            play: &[Effect::Gain(AMOUNT)],
            ..Definition::EMPTY
        }
    }
}

pub(crate) const fn patch<const STRENGTH: i16>() -> Definition {
    const {
        Definition {
            play: &[Effect::Corp(CorpEffect::Attach(Host::RezzedIce {
                prompt_host: false,
            }))],
            modifiers: &[Modifier::HostStrength(STRENGTH)],
            ..Definition::EMPTY
        }
    }
}

const PICK: Effect = selection(Selection::Installed { margin: 0 });

const PORTFOLIO_INCOME: Count = Count::RootedRemotes;
const EFFICIENCY_INCOME: Count = Count::RezzedIce;
const ADVANCED_RATE: i16 = 2;
const SHORTAGE_CLICKS: u8 = 2;

pub(crate) const fn back_channels<const PER: i16>() -> Definition {
    const {
        Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Side::Corp),
                remote_root: true,
                destination: Destination::AdvancementCredits {
                    per: PER,
                    trash: true,
                },
                ..Pick::trash(|_| true)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        }
    }
}

pub(crate) const fn freelancer(count: u8) -> CorpEffect {
    CorpEffect::TrashResources {
        count,
        optional: true,
        unpreventable: false,
    }
}

pub(crate) const fn play_top<const COUNT: u8>() -> Definition {
    Definition {
        play: const { &[order(Orders::PlayTopOperations(COUNT))] },
        ..Definition::EMPTY
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "media_blitz",
        &Definition {
            play: &[selection(Selection::CopyRunnerScored)],
            ..Definition::EMPTY
        },
    ),
    (
        "fast_break",
        &Definition {
            order_rule: Some(&Rule::Install(Install {
                variable_sequence: Some(Origin::HandTogether(None)),
                prompt: "Install",
                destination: Some("Choose a remote"),
                remote: true,
                quote: true,
                purpose: false,
                ..Install::DEFAULT
            })),
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let n = g.count(Count::RunnerAgendas);
                    if n > 0 {
                        let left = u16::try_from(n).map_err(|_| "Agenda count limit")?;
                        g.queue(&[
                            Effect::Gain(n),
                            order(Orders::DrawUpTo(left)),
                            order(Orders::InstallSeveral {
                                origin: Origin::HandTogether(None),
                                left,
                            }),
                        ])?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "an_offer_you_cant_refuse",
        &Definition {
            play: &[selection(Selection::OfferRun(None))],
            triggers: &[when(Event::RunRefused, |_| {
                Decision::Apply(|g| g.add_to_score(trace7_catalog::Side::Corp, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "subliminal_messaging",
        &Definition {
            archives_event: Some(Event::TurnStarted),
            reactions: &[crate::reactions::Reaction::when(Event::TurnStarted, |g| {
                !g.ran_last_turn()
            })],
            triggers: &[
                when(Event::TurnStarted, |_| {
                    use crate::behavior::{Branch, Choice, Label, Prompt};
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Source("Add {0} to HQ?")),
                        yes: Branch::steps(Label::Optional, &[Effect::RecoverSelf]),
                        no: Branch::steps(Label::Optional, &[]),
                    })
                }),
                on(Event::FirstPlayOfTitle, Effect::GainClicks(1)),
            ],
            play: &[Effect::Gain(1)],
            ..Definition::EMPTY
        },
    ),
    ("accelerated_diagnostics", &play_top::<3>()),
    (
        "mutate",
        &Definition {
            pay_requires: &[Condition::RezzedIce],
            pay_extra: &[order(Orders::TrashIceForSlot)],
            after_payment: Some(crate::payment::AfterPayment::Vacated(|slot| {
                order(Orders::InstallFirstIce(slot))
            })),
            play: &[Effect::ShuffleDeck(Side::Corp)],
            ..Definition::EMPTY
        },
    ),
    (
        "ad_blitz",
        &Definition {
            order_rule: Some(&Rule::Install(Install {
                variable_sequence: Some(Origin::HandOrArchives),
                prompt: "Install and rez",
                filter: Filter::RezzableSubtype("advertisement"),
                price: crate::orders::InstallPrice::Split(0),
                purpose: false,
                optional: false,
                ..Install::DEFAULT
            })),
            amount: Some(&crate::orders::Amount {
                play_cost: true,
                confirm_zero: false,
                numeric: true,
                prompt: |_| Some(Key("spend how many credits?")),
                purpose: "",
                limit: |b| b.credits,
                preferred: |b, _| b.planned_installs,
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: Some(n),
                    remove_tags: 0,
                    then: if n == 0 {
                        smallvec::SmallVec::new()
                    } else {
                        smallvec::smallvec![order(Orders::InstallSeveral {
                            origin: Origin::HandOrArchives,
                            left: n as u16,
                        })]
                    },
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "recruiting_trip",
        &Definition {
            amount: Some(&crate::orders::Amount {
                play_cost: true,
                confirm_zero: false,
                numeric: true,
                prompt: |_| Some(Key("spend how many credits?")),
                purpose: "",
                limit: |b| b.credits,
                // Suggest one before searching without revealing how many
                // distinct matching cards are in the deck.
                preferred: |b, _| 1.min(b.credits).min(b.rd),
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: Some(n),
                    remove_tags: 0,
                    then: smallvec::smallvec![Effect::Corp(CorpEffect::ToHq(Search::Sysops(
                        n as u16
                    )))],
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "hangeki",
        &Definition {
            requires: &[Condition::TrashedCorpLastTurn, Condition::TargetAvailable],
            remove_after_play: Some(crate::Removal::Cleanup),
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Access",
                purpose: "",
                owner: Some(trace7_catalog::Side::Corp),
                destination: Destination::OfferPenalty(
                    crate::selection::Penalty::AccessOrLosePoint,
                ),
                ..Pick::trash(|_| true)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "sunset",
        &Definition {
            play: &[order(Orders::ChooseIceToOrder)],
            ..Definition::EMPTY
        },
    ),
    (
        "divert_power",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(Batch::Derez))],
            batch: Some(|_| Plan {
                after: |result, _| {
                    Ok(smallvec::smallvec![order(Orders::RezForDiscount(
                        result.credits_per_card(3)?
                    ))])
                },
                ..Plan::DEFAULT
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "biased_reporting",
        &Definition {
            triggers: &[when(Event::Played, |_| Decision::CardType {
                kinds: &[
                    trace7_catalog::Kind::Resource,
                    trace7_catalog::Kind::Hardware,
                    trace7_catalog::Kind::Program,
                ],
                prompt: Some("Name a card type"),
                then: crate::behavior::Answer::Queue(|kind| {
                    // Count the cards still installed after trash prevention and reactions.
                    Ok(smallvec::smallvec![
                        Effect::Corp(CorpEffect::Batch(Batch::RunnerTrashKind { kind, per: 1 })),
                        order(Orders::GainForInstalled(kind, 2)),
                    ])
                }),
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hasty_relocation",
        &Definition {
            pay_requires: &[Condition::CardInRd],
            pay_extra: &[Effect::TrashTopRd],
            play: &[
                Effect::Draw(3),
                Effect::Corp(CorpEffect::Batch(Batch::OrderTop(3))),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reverse_infection",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::new(Label::Choice(Key("Purge virus counters")), |g| {
                        g.queue(&[
                            Effect::Corp(CorpEffect::Purge),
                            order(Orders::TrashStackPerPurged(3)),
                        ])
                    }),
                    no: Branch::new(Label::Choice(Number("Gain {0} credits", 2)), |g| {
                        g.gain(Side::Corp, 2)
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "targeted_marketing",
        &Definition {
            triggers: &[
                when(Event::Played, |_| Decision::Name {
                    hint: Naming::Side(Side::Runner),
                    historical: true,
                    then: |g, print| {
                        g.name_print(print);
                        Ok(())
                    },
                }),
                on(Event::MatchingRunnerCard, Effect::Gain(10)),
            ],
            modifiers: &[Modifier::NamedRunnerIncome(10)],
            ..Definition::EMPTY
        },
    ),
    (
        "kill_switch",
        &Definition {
            trace: Some(&crate::trace::Trace::new(
                3,
                Key("Do 1 core damage"),
                &[Effect::Damage(Damage::Core, 1)],
            )),
            triggers: &[
                on(Event::AgendaAccessed, order(Orders::RevealAccessInRd)),
                on(
                    Event::AgendaAccessed,
                    Effect::Trace(crate::trace::Bid::ABILITY),
                ),
                on(
                    Event::AgendaScored,
                    Effect::Trace(crate::trace::Bid::ABILITY),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "bad_times",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[order(Orders::ReduceMemory(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "o_shortage",
        &Definition {
            ai: &[Hint::ClicksUnlessGripTrash(SHORTAGE_CLICKS)],
            triggers: &[when(Event::Played, |ctx| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                let clicks: crate::behavior::Handler =
                    |g| g.gain_clicks(Side::Corp, SHORTAGE_CLICKS);
                if ctx.stats.grip == 0 {
                    return Decision::Apply(clicks);
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Trash a random card?")),
                    yes: Branch::new(Label::Optional, |g| g.trash_random_grip_by(Side::Runner)),
                    no: Branch::new(Label::Optional, clicks),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "psychokinesis",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Top(5)))],
            order_rule: Some(&Rule::Install(Install {
                remote: true,
                filter: Filter::Root,
                purpose: false,
                destination: Some("Choose a server"),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "replanting",
        &Definition {
            play: &[
                selection(Selection::ReturnForInstall),
                order(Orders::InstallSeveral {
                    origin: Origin::Hand,
                    left: 2,
                }),
            ],
            order_rule: Some(&Rule::Install(Install {
                price: crate::orders::InstallPrice::Free,
                optional: false,
                purpose: false,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "attitude_adjustment",
        &Definition {
            play: &[
                Effect::Draw(2),
                Effect::Corp(CorpEffect::Batch(Batch::RecycleAgendas(2))),
            ],
            batch: Some(|_| Plan {
                prompt: Some(crate::ability::Text::Key("Reveal")),
                verb: Some("Reveal"),
                reveal_credits: Some(|result| result.credits_per_card(2)),
                ..Plan::DEFAULT
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "financial_collapse",
        &Definition {
            requires: &[Condition::RunnerCreditsAtLeast(
                6,
                "Runner needs at least 6₡.",
            )],
            play: &[Effect::Corp(CorpEffect::TrashResourceOrLose(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "voter_intimidation",
        &Definition {
            requires: &[Condition::RunnerScored],
            play: &[Effect::Psi(None)],
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::TrashResource,
                Key("No effect"),
                Key("Trash a resource"),
                &[],
                &[Effect::Corp(CorpEffect::TrashResources {
                    count: 1,
                    optional: false,
                    unpreventable: false,
                })],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "ultraviolet_clearance",
        &Definition {
            play: &[
                Effect::gain_and_draw(10, 4),
                order(Orders::InstallFrom(Origin::Hand)),
            ],
            order_rule: Some(&Rule::Install(Install {
                purpose: false,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "consulting_visit",
        &Definition {
            order_rule: Some(&Rule::PlayFromDeck {
                subtype: None,
                reveal: true,
            }),
            play: &[order(Orders::PlayOperations {
                origin: Origin::Deck,
                remaining: 1,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "subcontract",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[order(Orders::PlayOperations {
                origin: Origin::Hand,
                remaining: 2,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "localized_product_line",
        &Definition {
            play: &[Effect::Corp(CorpEffect::ToHq(Search::Product))],
            ..Definition::EMPTY
        },
    ),
    (
        "reclamation_order",
        &Definition {
            ai: &[crate::ai::Hint::Scoring(
                crate::ai::ScoringTool::RecoverCopies,
            )],
            triggers: &[when(Event::Played, |_| Decision::Name {
                hint: Naming::ArchivesExceptSource,
                historical: true,
                then: |g, print| {
                    g.name_print(print);
                    g.queue(&[Effect::Corp(CorpEffect::ToHq(Search::Copies {
                        print,
                        first: None,
                    }))])
                },
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "restore",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Archives))],
            order_rule: Some(&Rule::Install(Install {
                optional: false,
                purpose: false,
                after: Some(|_| Some(Benefit::RezAndRemoveCopies)),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "exchange_of_information",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[selection(Selection::SwapScored(None))],
            ..Definition::EMPTY
        },
    ),
    (
        "cerebral_static",
        &Definition {
            modifiers: &[Modifier::BlankOpponentIdentity],
            ..Definition::EMPTY
        },
    ),
    (
        "rolling_brownout",
        &Definition {
            modifiers: &[Modifier::PlayTax(1)],
            triggers: &[on(Event::FirstEventPlayed, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "death_and_taxes",
        &Definition {
            decline_window: Some(crate::reactions::Decline::Trashes(
                Event::InstalledTrashedByRunner,
            )),
            triggers: &[
                when(Event::RunnerCardInstalled, crate::shared::offer_corp_credit),
                when(
                    Event::InstalledTrashedByRunner,
                    crate::shared::offer_corp_credit,
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mushin_no_shin",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Hand))],
            order_rule: Some(&Rule::Install(Install {
                new_remote: true,
                prompt: "Install",
                filter: Filter::Root,
                optional: false,
                purpose: false,
                after: Some(|_| Some(Benefit::AdvanceAndLockUntilCorp(3))),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "psychographics",
        &Definition {
            order_rule: Some(&Rule::AmountHint(crate::orders::AmountHint::Advance)),
            amount: Some(&crate::orders::Amount {
                play_cost: true,
                confirm_zero: false,
                numeric: true,
                prompt: |_| Some(Key("Pay for how many advancements?")),
                purpose: "",
                limit: |b| b.effective_tags.min(b.credits),
                preferred: |_, _| 0,
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: Some(n),
                    remove_tags: 0,
                    then: smallvec::smallvec![order(Orders::PlaceOn {
                        target: crate::orders::Placement::Advanceable,
                        count: n,
                    })],
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "power_shutdown",
        &Definition {
            requires: &[Condition::RanLastTurn(
                "The Runner must have run last turn.",
            )],
            order_rule: Some(&Rule::AmountHint(crate::orders::AmountHint::TrashEquipment)),
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: true,
                numeric: true,
                prompt: |_| Some(Key("How many cards?")),
                purpose: "",
                limit: |b| b.rd,
                preferred: |_, _| 0,
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: None,
                    remove_tags: 0,
                    then: smallvec::smallvec![
                        Effect::TrashFromRd(n as u16),
                        selection(Selection::TrashEquipment(n))
                    ],
                },
            }),
            play: &[order(Orders::ChooseAmount)],
            ..Definition::EMPTY
        },
    ),
    (
        "trick_of_light",
        &Definition {
            order_rule: Some(&Rule::Transfer {
                ice_only: false,
                amount_limit: Some((2, "Move advancement counters")),
                purposes: false,
                origin: "Move advancement counters from",
                destination: "Move the advancement to",
            }),
            play: &[selection(Selection::ChooseTransferDestination)],
            ..Definition::EMPTY
        },
    ),
    (
        "dedication_ceremony",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Place {0} advancement counters",
                purpose: "",
                owner: None,
                destination: Destination::AdvanceAndLock(3),
                ..Pick::trash(|t| t.faceup || t.rezzed)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "restoring_face",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Side::Corp),
                destination: Destination::RevealAndTrash,
                ..Pick::trash(|t| {
                    ["sysop", "executive", "clone"]
                        .iter()
                        .any(|s| t.card.has_subtype(s))
                })
            })),
            amount: Some(
                &crate::orders::Amount::remove_publicity::<2>(|_| {
                    Some(Number("Remove up to {0} bad publicity", 2))
                })
                .confirm_zero(),
            ),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "wake_up_call",
        &Definition {
            requires: &[Condition::TrashedCorpLastTurn, Condition::TargetAvailable],
            remove_after_play: Some(crate::Removal::Cleanup),
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Choose a card",
                purpose: "",
                destination: Destination::OfferPenalty(crate::selection::Penalty::TrashOrMeat(4)),
                ..Pick::trash(|t| {
                    t.faceup
                        && match t.card.kind {
                            trace7_catalog::Kind::Hardware => true,
                            trace7_catalog::Kind::Resource => !t.card.has_subtype("virtual"),
                            _ => false,
                        }
                })
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "threat_assessment",
        &Definition {
            requires: &[Condition::TrashedCorpLastTurn, Condition::TargetAvailable],
            remove_after_play: Some(crate::Removal::Cleanup),
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Choose a card",
                purpose: "",
                destination: Destination::OfferPenalty(crate::selection::Penalty::TagsOrStack(2)),
                ..Pick::trash(|_| true)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "cerebral_cast",
        &Definition {
            requires: &[Condition::SuccessfulLastTurn],
            play: &[Effect::Psi(None)],
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::CoreOrTag,
                Key("No effect"),
                Key("1 tag or 1 core damage"),
                &[],
                &[Effect::Resolve(Event::Activated)],
            )),
            triggers: &[when(Event::Activated, |_| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Choose one effect")),
                    yes: Branch::new(Label::Choice(Key("Take 1 tag")), |g| g.tag(1)),
                    no: Branch::new(Label::Choice(Key("Suffer 1 core damage")), |g| {
                        g.damage(1, Damage::Core)
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "riot_suppression",
        &Definition {
            requires: &[Condition::TrashedCorpLastTurn],
            remove_after_play: Some(crate::Removal::Cleanup),
            triggers: &[when(Event::Played, |_| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(Label::Choice(Key("Suffer 1 core damage")), |g| {
                        g.queue(&[Effect::DamageCost(Damage::Core, 1)])
                    }),
                    no: Branch::new(Label::Choice(Key("Lose 3 clicks next turn")), |g| {
                        g.change_next_clicks(-3)
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "observe_and_destroy",
        &Definition {
            requires: &[Condition::RunnerCreditsBelow(
                6,
                "Runner needs fewer than 6₡.",
            )],
            pay_requires: &[Condition::RemovableTag],
            pay_extra: &[Effect::RemoveTags(1)],
            order_rule: Some(&Rule::Target(Pick {
                owner: None,
                ..Pick::trash(|_| true)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "shoot_the_moon",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let count = g.context().stats.effective_tags;
                    if count == 0 {
                        return Ok(());
                    }
                    g.queue(&[Effect::RequireRezIce(count)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hellion_beta_test",
        &Definition {
            requires: &[Condition::TrashedDuringAccessLastTurn],
            trace: Some(&crate::trace::Trace {
                failure: &[Effect::BadPublicity(1)],
                ..crate::trace::Trace::new(
                    2,
                    Key("Trash"),
                    &[Effect::Corp(CorpEffect::Batch(Batch::TrashExceptProgram(
                        2,
                    )))],
                )
            }),
            play: &[Effect::Trace(crate::trace::Bid::ABILITY)],
            ..Definition::EMPTY
        },
    ),
    (
        "standard_procedure",
        &Definition {
            requires: &[Condition::SuccessfulLastTurn],
            play: &[Effect::Inspect(crate::selection::Inspection::Name(
                crate::selection::GripMatch::Gain(2),
            ))],
            ..Definition::EMPTY
        },
    ),
    (
        "salems_hospitality",
        &Definition {
            triggers: &[when(Event::Played, |_| Decision::Name {
                hint: Naming::Side(Side::Runner),
                historical: true,
                then: |g, named| g.queue(&[Effect::RevealAndTrashNamed(named)]),
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "invasion_of_privacy",
        &Definition {
            trace: Some(&crate::trace::Trace {
                on_success: Some(crate::trace::Consequence::ByMargin(|n| {
                    Ok(Effect::Inspect(
                        crate::selection::Inspection::RevealGripToTrash(
                            u16::try_from(n).map_err(|_| "Invalid trace margin")?,
                        ),
                    ))
                })),
                failure: &[Effect::BadPublicity(1)],
                ..crate::trace::Trace::new(2, Key("Trash a card from the grip"), &[])
            }),
            play: &[Effect::Trace(crate::trace::Bid::ABILITY)],
            ..Definition::EMPTY
        },
    ),
    (
        "the_all_seeing_i",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[when(Event::Played, |ctx| {
                use crate::behavior::{Actions, Branch, Choice, Label as Answer, Prompt};
                let trash = |g: &mut dyn Actions| g.trash_resource_subtypes(&[]);
                if ctx.stats.bad_pub == 0 {
                    return Decision::Apply(trash);
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Remove 1 bad publicity?")),
                    yes: Branch::new(Answer::Optional, |g| {
                        g.queue(&[Effect::RemoveBadPublicity(1)])
                    }),
                    no: Branch::new(Answer::Optional, trash),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "precognition",
        &Definition {
            play: &[Effect::OrderRd {
                side: Side::Corp,
                count: 5,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "clones_are_not_people",
        &Definition {
            triggers: &[when(Event::AgendaScored, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Corp, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "housekeeping",
        &Definition {
            triggers: &[on(
                Event::FirstRunnerInstall,
                Effect::RunnerPile(crate::selection::RunnerPile::TrashOne),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "door_to_door",
        &Definition {
            triggers: &[
                on(
                    Event::OpponentTurnStarted,
                    Effect::Trace(crate::trace::Bid::ABILITY),
                ),
                when(Event::SuccessfulTrace, |ctx| {
                    if ctx.stats.tagged {
                        Decision::Apply(|g| g.damage(1, Damage::Meat))
                    } else {
                        Decision::Apply(|g| g.queue(&[Effect::Tag(1)]))
                    }
                }),
            ],
            trace: Some(&crate::trace::Trace::new(
                1,
                crate::ability::Text::Separated(
                    " / ",
                    &Number("Give {0} tag", 1),
                    &Number("{0} meat damage", 1),
                ),
                &[Effect::Resolve(Event::SuccessfulTrace)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "lag_time",
        &Definition {
            modifiers: &[Modifier::AllIceStrength(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "defective_brainchips",
        &Definition {
            modifiers: &[Modifier::FirstCoreBonus(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "enhanced_login_protocol",
        &Definition {
            modifiers: &[Modifier::FirstBasicRunClicks(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "predictive_algorithm",
        &Definition {
            modifiers: &[Modifier::StealTax(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "enforced_curfew",
        &Definition {
            modifiers: &[Modifier::MaxRunnerHand(-1)],
            ..Definition::EMPTY
        },
    ),
    (
        "scarcity_of_resources",
        &Definition {
            modifiers: &[Modifier::ResourceInstallTax(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "service_outage",
        &Definition {
            modifiers: &[Modifier::FirstRunnerTurnRunTax(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "paywall_implementation",
        &Definition {
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "manhunt",
        &Definition {
            triggers: &[on(
                Event::FirstSuccessfulRun,
                Effect::Trace(crate::trace::Bid::ABILITY),
            )],
            trace: Some(&crate::trace::Trace::new(
                2,
                Key("Give 1 tag"),
                &[Effect::Tag(1)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "celebrity_gift",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(Batch::RevealHq { max: 5 }))],
            batch: Some(|_| Plan {
                after: |result, _| {
                    Ok(smallvec::smallvec![Effect::Gain(
                        result.credits_per_card(2)?
                    )])
                },
                ..Plan::DEFAULT
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reuse",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(Batch::TrashHq {
                max: None,
                purpose: false,
            }))],
            batch: Some(|_| Plan {
                after: |result, _| {
                    Ok(smallvec::smallvec![Effect::Gain(
                        result.credits_per_card(2)?
                    )])
                },
                ..Plan::DEFAULT
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "liquidation",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(Batch::TrashRezzed {
                max: None,
            }))],
            batch: Some(|_| Plan {
                gain: Some(|_| 3),
                after: |result, _| {
                    Ok(smallvec::smallvec![Effect::Gain(
                        result.credits_per_card(3)?
                    )])
                },
                ..Plan::DEFAULT
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "shipment_from_kaguya",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(Batch::Advance {
                max: 2,
                each: 1,
                single_prompt: false,
                focus: true,
            }))],
            ..Definition::EMPTY
        },
    ),
    (
        "genotyping",
        &Definition {
            remove_after_play: Some(crate::Removal::Cleanup),
            play: &[
                Effect::TrashTop,
                Effect::TrashTop,
                Effect::Corp(CorpEffect::Recycle(4)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "distract_the_masses",
        &Definition {
            remove_after_play: Some(crate::Removal::Cleanup),
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Runner, 2))
            })],
            play: &[
                Effect::Corp(CorpEffect::Batch(Batch::TrashHq {
                    max: Some(2),
                    purpose: true,
                })),
                Effect::Corp(CorpEffect::Recycle(2)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "shipment_from_sansan",
        &Definition {
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: false,
                numeric: true,
                prompt: |_| Some(Key("Place advancement counters")),
                purpose: "",
                limit: |_| 2,
                preferred: |_, _| 2,
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: None,
                    remove_tags: 0,
                    then: if n == 0 {
                        smallvec::smallvec![]
                    } else {
                        smallvec::smallvec![order(Orders::PlaceOn {
                            count: n,
                            target: crate::orders::Placement::Advanceable,
                        })]
                    },
                },
            }),
            play: &[order(Orders::ChooseAmount)],
            ..Definition::EMPTY
        },
    ),
    (
        "shipment_from_tennin",
        &Definition {
            requires: &[Condition::AfterFirstTurn, Condition::NoSuccessLastTurn],
            play: &[order(Orders::PlaceAnywhere(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "audacity",
        &Definition {
            requires: &[Condition::OtherCardsInHq(2, "Requires 2 cards in HQ.")],
            play: &[Effect::TrashHand, order(Orders::PlaceIndividually(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "red_planet_couriers",
        &Definition {
            play: &[order(Orders::MoveAllAdvancements)],
            ..Definition::EMPTY
        },
    ),
    (
        "preemptive_action",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.remove_from_game(crate::Removal::Cleanup))
            })],
            play: &[Effect::Corp(CorpEffect::Batch(Batch::RecycleArchives(3)))],
            ..Definition::EMPTY
        },
    ),
    (
        "building_blocks",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Hand))],
            order_rule: Some(&Rule::Install(Install {
                filter: Filter::Barrier,
                purpose: false,
                price: crate::orders::InstallPrice::Free,
                reveal: true,
                optional: false,
                prompt: "Barrier",
                after: Some(|_| Some(Benefit::RezFree)),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "friends_in_high_places",
        &Definition {
            play: &[order(Orders::InstallSeveral {
                origin: Origin::Archives,
                left: 2,
            })],
            order_rule: Some(&Rule::Install(Install {
                purpose: false,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "interns",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::HandOrArchives))],
            order_rule: Some(&Rule::Install(Install {
                price: crate::orders::InstallPrice::WaiveCredits,
                optional: false,
                quote: true,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "lateral_growth",
        &Definition {
            play: &[Effect::Gain(4), order(Orders::InstallFrom(Origin::Hand))],
            order_rule: Some(&Rule::Install(Install {
                quote: true,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "priority_construction",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Hand))],
            order_rule: Some(&Rule::Install(Install {
                filter: Filter::Ice,
                price: crate::orders::InstallPrice::FreeAfterSelection,
                remote: true,
                destination: Some("Choose a server"),
                prompt: "Choose ice",
                optional: false,
                purpose: false,
                after: Some(|_| Some(Benefit::Advance(3))),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "shipment_from_mirrormorph",
        &Definition {
            play: &[order(Orders::InstallSeveral {
                origin: Origin::Hand,
                left: 3,
            })],
            order_rule: Some(&Rule::Install(Install {
                quote: true,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "24_7_news_cycle",
        &Definition {
            pay_requires: &[Condition::CanForfeit],
            pay_extra: &[Effect::Forfeit(crate::Forfeit::Cost(Side::Corp))],
            play: &[Effect::Corp(CorpEffect::RepeatScore { optional: false })],
            ..Definition::EMPTY
        },
    ),
    (
        "aggressive_negotiation",
        &Definition {
            requires: &[Condition::ScoredThisTurn],
            play: &[Effect::Corp(CorpEffect::ToHq(Search::Deck))],
            ..Definition::EMPTY
        },
    ),
    (
        "anonymous_tip",
        &Definition {
            ai: &[Hint::Refill],
            play: &[Effect::Draw(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "archived_memories",
        &Definition {
            play: &[Effect::Corp(CorpEffect::ToHq(Search::Archives))],
            ..Definition::EMPTY
        },
    ),
    (
        "ark_lockdown",
        &Definition {
            triggers: &[when(Event::Played, |_| Decision::Name {
                hint: Naming::Heap,
                historical: true,
                then: |g, named| {
                    g.remove_from_heap(Some(named));
                    Ok(())
                },
            })],
            ..Definition::EMPTY
        },
    ),
    ("back_channels", &back_channels::<3>()),
    ("beanstalk_royalties", &fixed_income::<3>()),
    (
        "best_defense",
        &Definition {
            order_rule: Some(&Rule::Target(Pick::trash(|t| {
                t.faceup && t.card.cost.unwrap_or(0) <= crate::tag_amount(t.tags)
            }))),
            play: &[selection(Selection::Installed { margin: 0 })],
            ..Definition::EMPTY
        },
    ),
    (
        "big_brother",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Tag(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "biotic_labor",
        &Definition {
            play: &[Effect::GainClicks(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "blue_level_clearance",
        &Definition {
            play: &[Effect::gain_and_draw(5, 2)],
            ..Definition::EMPTY
        },
    ),
    (
        "boom",
        &Definition {
            requires: &[Condition::MinimumTags(2, "Requires 2 tags.")],
            play: &[Effect::Damage(Damage::Meat, 7)],
            ..Definition::EMPTY
        },
    ),
    (
        "closed_accounts",
        &Definition {
            ai: &[crate::ai::Hint::DrainTaggedCredits],
            requires: &[Condition::RunnerTagged],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    g.queue(&[Effect::Corp(CorpEffect::LoseRunnerCredits(
                        g.context().stats.runner_credits,
                    ))])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "commercialization",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Choose ice",
                purpose: "",
                owner: Some(Side::Corp),
                destination: Destination::AdvancementCredits {
                    per: 1,
                    trash: false,
                },
                ..Pick::trash(|t| t.card.kind == trace7_catalog::Kind::Ice)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_shuffle",
        &Definition {
            play: &[Effect::ShuffleHandBack, Effect::Draw(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "cyberdex_trial",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Purge)],
            ..Definition::EMPTY
        },
    ),
    (
        "diversified_portfolio",
        &Definition {
            ai: &[Hint::IncomeCount(PORTFOLIO_INCOME)],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, g.count(PORTFOLIO_INCOME)))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "economic_warfare",
        &Definition {
            requires: &[Condition::SuccessfulLastTurn],
            triggers: &[when(Event::Played, |ctx| {
                if ctx.stats.runner_credits < 4 {
                    Decision::Done
                } else {
                    Decision::Apply(|g| g.queue(&[Effect::Corp(CorpEffect::LoseRunnerCredits(4))]))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "election_day",
        &Definition {
            requires: &[Condition::OtherCardInHq],
            play: &[Effect::TrashHand, Effect::Draw(5)],
            ..Definition::EMPTY
        },
    ),
    ("enforcing_loyalty", &trace::ENFORCING_LOYALTY),
    (
        "fast_track",
        &Definition {
            play: &[Effect::Corp(CorpEffect::ToHq(Search::Agenda))],
            ..Definition::EMPTY
        },
    ),
    ("foxfire", &trace::FOXFIRE),
    (
        "freelancer",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Corp(freelancer(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "game_changer",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let n =
                        u8::try_from(g.count(Count::RunnerAgendas)).map_err(|_| "Click limit")?;
                    g.gain_clicks(Side::Corp, n)?;
                    g.remove_from_game(crate::Removal::Cleanup)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "green_level_clearance",
        &Definition {
            ai: &[Hint::Refill],
            play: &[Effect::gain_and_draw(3, 1)],
            ..Definition::EMPTY
        },
    ),
    ("hard_hitting_news", &trace::HARD_HITTING_NEWS),
    ("hatchet_job", &trace::HATCHET_JOB),
    ("hellion_alpha_test", &trace::hellion_alpha_test::<2>()),
    (
        "heritage_committee",
        &Definition {
            play: &[Effect::Draw(3), selection(Selection::ReturnTop)],
            ..Definition::EMPTY
        },
    ),
    (
        "high_profile_target",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[crate::combat::Instruction::Deal(crate::combat::Hit(
                Damage::Meat,
                crate::combat::Amount::PerTag { each: 2, cap: None },
            ))
            .on(Event::Played)],
            ..Definition::EMPTY
        },
    ),
    (
        "hunter_seeker",
        &Definition {
            requires: &[Condition::StoleLastTurn(
                "Requires an agenda stolen last turn.",
            )],
            order_rule: Some(&Rule::Target(Pick {
                owner: None,
                ..Pick::trash(|_| true)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "ipo",
        &Definition {
            play: &[Effect::Gain(13)],
            ..Definition::EMPTY
        },
    ),
    (
        "load_testing",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.lose_clicks_at_start(trace7_catalog::Side::Runner, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "market_forces",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let stats = g.context().stats;
                    let n = crate::tag_amount(stats.effective_tags)
                        .saturating_mul(3)
                        .min(stats.runner_credits);
                    g.queue(&[
                        Effect::Corp(CorpEffect::LoseRunnerCredits(n)),
                        Effect::Gain(n),
                    ])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mass_commercialization",
        &Definition {
            ai: &[Hint::NetIncome, Hint::AdvancedIncome(ADVANCED_RATE)],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    g.gain(Side::Corp, ADVANCED_RATE * g.count(Count::AdvancedCards))
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "medical_research_fundraiser",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    g.gain(Side::Corp, 8)?;
                    g.gain(Side::Runner, 3)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "midseason_replacements",
        &trace::midseason_replacements::<6>(),
    ),
    (
        "neural_emp",
        &Definition {
            requires: &[Condition::RanLastTurn(
                "The Runner must have run last turn.",
            )],
            play: &[Effect::Damage(Damage::Net, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "peak_efficiency",
        &Definition {
            ai: &[Hint::IncomeCount(EFFICIENCY_INCOME)],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, g.count(EFFICIENCY_INCOME)))
            })],
            ..Definition::EMPTY
        },
    ),
    ("power_grid_overload", &trace::POWER_GRID_OVERLOAD),
    (
        "product_recall",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Side::Corp),
                destination: Destination::TrashForCost,
                ..Pick::trash(|t| {
                    t.rezzed
                        && matches!(
                            t.card.kind,
                            trace7_catalog::Kind::Asset | trace7_catalog::Kind::Upgrade
                        )
                })
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    ("punitive_counterstrike", &trace::PUNITIVE_COUNTERSTRIKE),
    ("restructure", &fixed_income::<15>()),
    (
        "rework",
        &Definition {
            play: &[Effect::Corp(CorpEffect::ShuffleFromHand(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "scorched_earth",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Damage(Damage::Meat, 4)],
            ..Definition::EMPTY
        },
    ),
    ("sea_source", &trace::SEA_SOURCE),
    (
        "self_growth_program",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Corp(CorpEffect::ReturnToGrip(2))],
            ..Definition::EMPTY
        },
    ),
    ("snatch_and_grab", &trace::snatch_and_grab::<3>()),
    (
        "special_report",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(Batch::ShuffleHand {
                max: None,
                announce_count: true,
            }))],
            batch: Some(|_| Plan {
                after: |result, _| {
                    Ok((result.moved > 0)
                        .then_some(Effect::Draw(result.count()?))
                        .into_iter()
                        .collect())
                },
                ..Plan::DEFAULT
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "stock_buy_back",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, 3 * g.count(Count::RunnerAgendas)))
            })],

            ..Definition::EMPTY
        },
    ),
    (
        "successful_demonstration",
        &Definition {
            requires: &[Condition::UnsuccessfulLastTurn],
            ..fixed_income::<7>()
        },
    ),
    (
        "sweeps_week",
        &Definition {
            triggers: &[SWEEPS.on_play()],
            ..Definition::EMPTY
        },
    ),
    ("threat_level_alpha", &trace::THREAT_LEVEL_ALPHA),
    (
        "too_big_to_fail",
        &Definition {
            requires: &[Condition::CreditsBelow(10)],
            play: &[Effect::gain_and_take_publicity(7, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "traffic_accident",
        &Definition {
            requires: &[Condition::MinimumTags(2, "Requires 2 tags.")],
            play: &[Effect::Damage(Damage::Meat, 2)],
            ..Definition::EMPTY
        },
    ),
    ("trojan_horse", &trace::TROJAN_HORSE),
    (
        "under_the_bus",
        &Definition {
            requires: &[Condition::AccessedLastTurn],
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Trash a connection",
                purpose: "",
                ..Pick::trash(|t| {
                    t.faceup
                        && t.card.kind == trace7_catalog::Kind::Resource
                        && t.card.has_subtype("connection")
                })
            })),
            play: &[
                selection(Selection::Installed { margin: 0 }),
                Effect::BadPublicity(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "violet_level_clearance",
        &Definition {
            play: &[Effect::gain_and_draw(8, 4)],
            ..Definition::EMPTY
        },
    ),
    (
        "surveillance_sweep",
        &Definition {
            modifiers: &[Modifier::ReverseTraceDuringRun],
            ..Definition::EMPTY
        },
    ),
    (
        "witness_tampering",
        &Definition {
            amount: Some(
                &crate::orders::Amount::remove_publicity::<2>(|_| {
                    Some(Number("Remove up to {0} bad publicity", 2))
                })
                .confirm_zero(),
            ),
            play: &[order(Orders::ChooseAmount)],
            ..Definition::EMPTY
        },
    ),
    (
        "sacrifice",
        &Definition {
            pay_requires: &[Condition::CanForfeitOrReplace],
            pay_extra: &[Effect::Corp(CorpEffect::ForfeitCost)],
            after_payment: Some(crate::payment::AfterPayment::Amount(
                crate::payment::Value::ForfeitedPoints,
                |points| Effect::Corp(CorpEffect::RemovePublicityForCredits(points)),
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "success",
        &Definition {
            pay_requires: &[Condition::CanForfeitOrReplace],
            pay_extra: &[Effect::Corp(CorpEffect::ForfeitCost)],
            after_payment: Some(crate::payment::AfterPayment::Amount(
                crate::payment::Value::ForfeitedRequirement,
                |count| {
                    Effect::Corp(CorpEffect::AdvanceTimes {
                        target: None,
                        count,
                    })
                },
            )),
            ..Definition::EMPTY
        },
    ),
    ("patch", &patch::<2>()),
    (
        "sub_boost",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Attach(Host::RezzedIce {
                prompt_host: false,
            }))],
            modifiers: &[Modifier::HostGrantsSubtype(Class::Barrier)],
            granted: Some(Row {
                label: RowLabel::Granted(Key("End the run.")),
                instruction: Subroutine::EndRun,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "wetwork_refit",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Attach(Host::RezzedBioroid))],
            modifiers: &[Modifier::PrefixOnHost],
            granted: Some(Row {
                label: RowLabel::Granted(Number("{0} core damage", 1)),
                instruction: Subroutine::Damage(Hit::core(1)),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "rover_algorithm",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Attach(Host::RezzedIce {
                prompt_host: true,
            }))],
            modifiers: &[Modifier::HostStrengthPerPower(1)],
            triggers: &[on(
                Event::HostPassed,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "eavesdrop",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Attach(Host::Ice))],
            triggers: &[on(
                Event::HostEncountered,
                Effect::Trace(crate::trace::Bid::ABILITY),
            )],
            trace: Some(&crate::trace::Trace::new(
                3,
                Key("Give 1 tag"),
                &[Effect::Tag(1)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "oversight_ai",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Attach(Host::RezFree {
                bioroid: false,
            }))],
            triggers: &[on(
                Event::FullBreak,
                Effect::Corp(CorpEffect::TrashHost(Side::Corp)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "bioroid_efficiency_research",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Attach(Host::RezFree {
                bioroid: true,
            }))],
            triggers: &[when(Event::FullBreak, |_| {
                Decision::Apply(|g| {
                    if g.queue_on_host(Effect::DerezTarget)? {
                        g.trash_source()?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "transparency_initiative",
        &Definition {
            requires: &[Condition::FacedownAgenda],
            play: &[Effect::Corp(CorpEffect::Attach(Host::FacedownAgenda))],
            modifiers: &[Modifier::HostSubtype("public")],
            triggers: &[crate::Trigger::ordered(
                &Reaction::agenda_op_income(Event::Advanced),
                Effect::Gain(1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "casting_call",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Hand))],
            order_rule: Some(&Rule::Install(Install {
                filter: Filter::Agenda,
                prompt: "Choose an agenda",
                optional: false,
                purpose: false,
                faceup: true,
                after: Some(|_| Some(Benefit::Attach)),
                ..Install::DEFAULT
            })),
            triggers: &[on(Event::HostAccessed, Effect::Tag(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "mca_informant",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Attach(Host::Connection))],
            modifiers: &[Modifier::HostedTags(1), Modifier::RunnerHostedActions],
            abilities: &[action(
                Cost::ClickThenPay(2),
                &[Effect::Corp(CorpEffect::TrashHost(Side::Runner))],
                |_| Offer {
                    cost: Some(Number("Pay {0}₡", 2)),
                    ..Offer::new(Key("Trash a resource"))
                },
            )
            .usable_by(crate::ability::Activator::Runner)],
            ..Definition::EMPTY
        },
    ),
];
