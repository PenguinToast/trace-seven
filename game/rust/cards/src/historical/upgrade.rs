use crate::behavior::{
    Branch, Choice, Confirmation, Count, Damage, Decision, Label as Answer, Prompt, when,
};
use crate::eligibility::{EncounterRez, Timing};
use crate::shared::prelude::*;
use crate::trace::{Bid, Trace};

pub(crate) const fn self_destruct<const N: u8>() -> Definition {
    const {
        Definition {
            timing: THREATENED,
            modifiers: &[Modifier::RemoteOnly],
            abilities: &[action(
                Cost::TrashAndPay(0),
                const { &[selection(Selection::DestroyServer)] },
                |_| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::new(Key("Trash this server and trace"))
                },
            )
            .requires(Requirement::DuringLocalRun)],
            trace: Some(
                const {
                    &Trace::new(
                        0,
                        Number("{0} net damage", N as i32),
                        &[Effect::Damage(Damage::Net, N as u16)],
                    )
                },
            ),
            ..Definition::EMPTY
        }
    }
}

const PASS_ALL: Timing = Timing {
    encounter_rez: Some(EncounterRez::Root(|ice| ice.innermost)),
    smart_rez: Some(|w| {
        w.at_server
            && ((w.paid == PaidWindow::Initiation && !w.has_ice_ahead)
                || (w.paid == PaidWindow::ApproachIce && w.innermost_ice))
    }),
    ..Timing::DEFAULT
};

const AT_ICE: Timing = Timing {
    encounter_rez: Some(EncounterRez::Root(|_| true)),
    smart_rez: Some(|w| w.at_server && w.paid == PaidWindow::ApproachIce),
    ..Timing::DEFAULT
};

const AT_ICE_OR_SERVER: Timing = Timing {
    smart_rez: Some(|w| {
        w.at_server && matches!(w.paid, PaidWindow::ApproachIce | PaidWindow::ApproachServer)
    }),
    ..AT_ICE
};

pub(crate) const EXPERIENTIAL_DATA: Definition = Definition {
    timing: AT_ICE,
    modifiers: &[Modifier::IceStrengthHere(1)],
    ..Definition::EMPTY
};

pub(crate) const RUTHERFORD_GRID: Definition = Definition {
    timing: AT_ICE_OR_SERVER,
    modifiers: &[Modifier::TraceStrengthHere(2)],
    ..Definition::EMPTY
};

pub(crate) const THREATENED: Timing = Timing {
    smart_rez: Some(|w| w.at_server && w.paid == PaidWindow::ApproachServer),
    ..Timing::DEFAULT
};

const ACCESS_TRACE: Definition = Definition {
    modifiers: &[Modifier::RevealFromRd],
    triggers: &[on(
        Event::AccessedOutsideArchives,
        Effect::Trace(Bid::ABILITY),
    )],
    ..Definition::EMPTY
};

const SUCCESS_TRACE: Definition = Definition {
    timing: THREATENED,
    triggers: &[on(Event::SuccessfulRun, Effect::Trace(Bid::ABILITY))],
    ..Definition::EMPTY
};

mod credit;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "awakening_center",
        &Definition {
            timing: PASS_ALL,
            modifiers: &[Modifier::HostIceSubtype("bioroid")],
            triggers: &[on(
                Event::PassedAllIceHere,
                selection(Selection::WakeIce(7)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "tyrs_hand",
        &Definition {
            modifiers: &[Modifier::ProtectBreakHere("bioroid")],
            ..Definition::EMPTY
        },
    ),
    (
        "hired_help",
        &Definition {
            modifiers: &[Modifier::TrashScoreUnlessSuccessfulHq],
            ..Definition::EMPTY
        },
    ),
    (
        "tori_hanzo",
        &Definition {
            timing: THREATENED,
            triggers: &[on(
                Event::FirstNetDamageHere,
                selection(Selection::ReplaceNetWithCore(2)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "midori",
        &Definition {
            timing: Timing {
                before_approach: true,
                smart_rez: Some(|w| {
                    matches!(w.paid, PaidWindow::Initiation | PaidWindow::Inward)
                        && w.at_server
                        && w.has_ice_ahead
                }),
                ..Timing::DEFAULT
            },
            reactions: &[Reaction::when(Event::ApproachIce, |f| f.unused_in_run())],
            triggers: &[on(
                Event::ApproachIce,
                selection(Selection::ReplaceOnApproach),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "daruma",
        &Definition {
            triggers: &[on(
                Event::ServerReached,
                selection(Selection::OfferRootSwap),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "bryan_stinson",
        &Definition {
            abilities: &[action(
                Cost::Click(1),
                &[selection(Selection::ArchiveOperation)],
                |_| Offer {
                    badge: Badge::Verb(Key("Play")),
                    ..Offer::new(Key("Choose a card to play."))
                },
            )
            .requires(Requirement::RunnerBelow(6))],
            ..Definition::EMPTY
        },
    ),
    (
        "overseer_matrix",
        &Definition {
            persistent_events: &[Event::RunnerTrashedContentHere],
            reactions: &[Reaction::optional(Event::RunnerTrashedContentHere, |f| {
                f.corp_credits() > 0
            })],
            decline_window: Some(crate::reactions::Decline::Trashes(
                Event::RunnerTrashedContentHere,
            )),
            triggers: &[when(Event::RunnerTrashedContentHere, |ctx| {
                if ctx.stats.corp_credits == 0 {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::impact(
                        Answer::AnswerEffect(Key("Give 1 tag")),
                        crate::combat::Impact::Tags(1),
                    )
                    .paying(crate::behavior::Price::credits(1)),
                    no: Branch::pass(Answer::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "warroid_tracker",
        &Definition {
            triggers: &[on(Event::RunnerTrashBatchHere, Effect::Trace(Bid::ABILITY))],
            trace: Some(&Trace::new(
                4,
                Key("Trash"),
                &[Effect::Corp(CorpEffect::TrashRig {
                    count: 2,
                    publicity: 0,
                })],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "port_anson_grid",
        &Definition {
            timing: THREATENED,
            triggers: &[on(
                Event::JackOutPayment,
                selection(Selection::TrashProgramToExit),
            )],
            ..Definition::EMPTY
        },
    ),
    ("self_destruct", &self_destruct::<3>()),
    (
        "marcus_batty",
        &Definition {
            timing: Timing {
                before_encounter: true,
                smart_rez: Some(|w| {
                    w.at_server
                        && matches!(
                            w.paid,
                            PaidWindow::EncounterIce | PaidWindow::ApproachServer
                        )
                }),
                ..AT_ICE
            },
            abilities: &[
                action(Cost::TrashAndPay(0), &[Effect::Psi(None)], |_| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::new(Key("Psi game"))
                })
                .requires(Requirement::DuringLocalRun),
            ],
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::FireSubroutine,
                Key("No effect"),
                Key("Choose a subroutine to resolve now"),
                &[],
                &[selection(Selection::ChooseFiringIce)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "nihongai_grid",
        &Definition {
            timing: THREATENED,
            reactions: &[Reaction::when(Event::SuccessfulRun, |f| {
                f.runner_credits() < 6 || f.grip_size() < 2
            })],
            triggers: &[on(
                Event::SuccessfulRun,
                selection(Selection::PeekForSwap(5)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "will_o_the_wisp",
        &Definition {
            timing: THREATENED,
            triggers: &[on(
                Event::SuccessfulRun,
                selection(Selection::UninstallBreaker),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_troubleshooter",
        &Definition {
            timing: Timing {
                before_encounter: true,
                smart_rez: Some(|w| w.at_server && w.paid == PaidWindow::EncounterIce),
                smart_stop: Some(|w| w.at_server && w.paid == PaidWindow::EncounterIce),
                ..AT_ICE
            },
            abilities: &[action(
                Cost::TrashAfterSelection,
                &[selection(Selection::BoostIce {
                    local: true,
                    power: 0,
                })],
                |_| Offer {
                    badge: Badge::Verb(Key("Strength")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::new(crate::ability::Text::Opaque("+{0} strength", "X"))
                },
            )
            .requires(Requirement::BoostableIce {
                local: true,
                power: 0,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "amazon_industrial_zone",
        &Definition {
            triggers: &[crate::on_subject(Event::IceInstalledHere, |uid| {
                selection(Selection::OptionalRez { uid, discount: 3 })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "shell_corporation",
        &Definition {
            abilities: &[
                action(Cost::Click(1), &[Effect::Load(3)], |_| Offer {
                    badge: Badge::Verb(Number("Place {0}₡", 3)),
                    ..Offer::new(Number("Place {0}₡", 3))
                })
                .ordered(0)
                .once()
                .identified(0),
                action(Cost::Click(1), &[Effect::TakeAll], |_| Offer {
                    badge: Badge::Verb(crate::ability::Text::Opaque("Take {0}₡", "X")),
                    ..Offer::new(crate::ability::Text::Opaque("Take {0}₡", "X"))
                })
                .mode("withdraw", 1)
                .once()
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "ryon_knight",
        &Definition {
            timing: THREATENED,
            abilities: &[action(
                Cost::TrashAndAdvance(0),
                &[Effect::Damage(Damage::Core, 1)],
                |_| Offer {
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(Number("{0} core damage", 1))
                },
            )
            .requires(Requirement::LocalRunWithoutClicks)],
            ..Definition::EMPTY
        },
    ),
    (
        "keegan_lane",
        &Definition {
            timing: THREATENED,
            abilities: &[action(
                Cost::TrashAndAdvance(0),
                &[
                    Effect::RemoveTags(1),
                    selection(Selection::Installed { margin: 0 }),
                ],
                |_| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    cost: Some(crate::ability::Text::Join(
                        &Key("Trash this card"),
                        &Key("Remove 1 tag"),
                    )),
                    ..Offer::new(Key("Trash 1 program"))
                },
            )
            .requires(Requirement::LocalRunWithTag)],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Trash a program",
                ..crate::selection::Target::trash(|c| {
                    c.faceup && c.card.kind == trace7_catalog::Kind::Program
                })
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "jinja_city_grid",
        &Definition {
            triggers: &[crate::on_printed_subject(
                Event::CorpCardDrawn,
                |uid, id| {
                    (id.card().kind == trace7_catalog::Kind::Ice)
                        .then_some(selection(Selection::InstallDrawnIce { uid, discount: 4 }))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "black_level_clearance",
        &Definition {
            timing: THREATENED,
            triggers: &[
                on(Event::SuccessfulRun, selection(Selection::JackOutOrCore(1))),
                on(Event::AfterJackOut, Effect::Gain(5)),
                on(Event::AfterJackOut, Effect::Draw(1)),
                on(Event::AfterJackOut, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mumbad_city_grid",
        &Definition {
            timing: AT_ICE,
            triggers: &[crate::on_subject(Event::PassedIceHere, |ice| {
                selection(Selection::SwapHere(ice))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "code_replicator",
        &Definition {
            triggers: &[crate::on_subject(Event::PassedHere, |ice| {
                selection(Selection::TrashToRepeat(ice))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "the_twins",
        &Definition {
            timing: THREATENED,
            triggers: &[crate::on_subject(Event::PassedHere, |ice| {
                selection(Selection::RevealCopyToEncounter(ice))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "defense_construct",
        &Definition {
            advanceable: true,
            abilities: &[crate::ability::cash_out(
                Cost::TrashAndAdvance(0),
                |p| {
                    Effect::Corp(CorpEffect::Batch(crate::orders::Batch::RecoverFacedown(
                        p.advancement.max(0) as u16,
                    )))
                },
                |_| Offer {
                    badge: Badge::Verb(Key("To HQ")),
                    ..Offer::new(Key("To HQ"))
                },
            )
            .requires(Requirement::DuringRunOn("archives"))],
            ..Definition::EMPTY
        },
    ),
    (
        "surat_city_grid",
        &Definition {
            triggers: &[on(
                Event::OtherRezzedHere,
                selection(Selection::ChooseRez(2)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "disposable_hq",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(
                Event::Accessed,
                Effect::Corp(CorpEffect::Batch(crate::orders::Batch::BottomHq)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "navi_mumbai_city_grid",
        &Definition {
            modifiers: &[Modifier::LockNonBreakerAbilities],
            timing: AT_ICE_OR_SERVER,
            ..Definition::EMPTY
        },
    ),
    (
        "oberth_protocol",
        &Definition {
            rez_cost: Some(crate::rez::Cost::Forfeit {
                discount: None,
                prompt: "Forfeit an agenda",
                verb: false,
            }),
            turn_limits: &[crate::limits::TurnLimit::new(
                "Advance",
                crate::limits::Usage::Source,
            )],
            triggers: &[on(Event::FirstAdvanceHere, Effect::AdvanceSubject(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "signal_jamming",
        &Definition {
            abilities: &[
                action(Cost::TrashAndAdvance(0), &[Effect::PreventInstall], |_| {
                    Offer {
                        badge: Badge::Verb(Key("Trash")),
                        cost: Some(Key("Trash this card")),
                        ..Offer::new(Key("This card cannot be installed."))
                    }
                })
                .requires(Requirement::DuringLocalRun),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "bamboo_dome",
        &Definition {
            modifiers: &[Modifier::RdOnly],
            abilities: &[action(
                Cost::Click(1),
                &[
                    selection(Selection::RevealToHq(3)),
                    selection(Selection::OrderTop(2)),
                ],
                |_| Offer {
                    badge: Badge::Verb(Key("Reveal")),
                    ..Offer::new(Key("Top of R&D"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "helheim_servers",
        &Definition {
            abilities: &[action(Cost::TrashGrip, &[], |_| Offer {
                cost: Some(Key("Trash 1 card from HQ")),
                ..Offer::new(Number("+{0} strength", 2))
            })
            .requires(Requirement::DuringLocalRun)],
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                optional: false,
                prompt: crate::ability::Text::Key("Trash"),
                effects: &[Effect::StrengthenAttackedServer(2)],
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "embolus",
        &Definition {
            reactions: &[
                Reaction::optional(Event::TurnStarted, |f| f.corp_credits() > 0),
                Reaction::when(Event::SuccessfulRun, |f| f.power() > 0),
                Reaction::when(Event::SuccessfulRunElsewhere, |f| f.power() > 0),
            ],
            triggers: &[
                when(Event::TurnStarted, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Source,
                        yes: Branch::steps(
                            Answer::AnswerTerms {
                                cost: &Number("Pay {0}₡", 1),
                                effect: &crate::ability::Text::Nested("+{0}", "{0} power", Some(1)),
                            },
                            &[Effect::Corp(CorpEffect::ChangePower(1))],
                        )
                        .paying_ability(1),
                        no: Branch::pass(Answer::Answer),
                    })
                }),
                on(
                    Event::SuccessfulRun,
                    Effect::Corp(CorpEffect::ChangePower(-1)),
                ),
                on(
                    Event::SuccessfulRunElsewhere,
                    Effect::Corp(CorpEffect::ChangePower(-1)),
                ),
            ],
            abilities: &[
                action(Cost::Power(1), &[Effect::Corp(CorpEffect::EndRun)], |_| {
                    Offer {
                        cost: Some(Number("{0} power", 1)),
                        ..Offer::new(Key("End the run"))
                    }
                })
                .requires(Requirement::DuringLocalRun),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mwanza_city_grid",
        &Definition {
            modifiers: &[
                Modifier::HqOrRdOnly,
                Modifier::ExtraAccessForIncome {
                    extra: 3,
                    per_access: 2,
                },
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "giordano_memorial_field",
        &Definition {
            triggers: &[when(Event::SuccessfulRun, |ctx| {
                let count = ctx.stats.runner_scored;
                if count == 0 {
                    return Decision::Done;
                }
                let cost = (count * 2) as i16;
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Number("Pay {0}₡", i32::from(cost))),
                    yes: Branch::pass(Answer::Answer).paying(crate::behavior::Price::credits(cost)),
                    no: Branch::steps(Answer::Answer, &[Effect::Corp(CorpEffect::EndRun)]),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "arella_salvatore",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                prompt: "Install",
                price: crate::orders::InstallPrice::Free,
                after: Some(|_| Some(crate::orders::Benefit::Advance(1))),
                ..crate::orders::Install::DEFAULT
            })),
            triggers: &[on(
                Event::ScoredFromServer,
                order(Orders::InstallFrom(Origin::Hand)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "henry_phillips",
        &Definition {
            modifiers: &[Modifier::TaggedBreakIncomeHere(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "k_p_lynn",
        &Definition {
            timing: PASS_ALL,
            triggers: &[when(Event::PassedAllIceHere, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Choose one effect")),
                    yes: Branch::impact(
                        Answer::Choice(Key("Take 1 tag")),
                        crate::combat::Impact::Tags(1),
                    ),
                    no: Branch::steps(
                        Answer::Choice(Key("End the run")),
                        &[Effect::Corp(CorpEffect::EndRun)],
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "caprice_nisei",
        &Definition {
            timing: PASS_ALL,
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::EndRun,
                Key("Run continues"),
                Key("End the run"),
                &[],
                &[Effect::Corp(CorpEffect::EndRun)],
            )),
            triggers: &[on(Event::PassedAllIceHere, Effect::Psi(None))],
            ..Definition::EMPTY
        },
    ),
    ("simone_diego", &credit::SIMONE_DIEGO),
    ("khondi_plaza", &credit::KHONDI_PLAZA),
    (
        "dedicated_technician_team",
        &credit::DEDICATED_TECHNICIAN_TEAM,
    ),
    (
        "neotokyo_grid",
        &Definition {
            modifiers: &[Modifier::FirstRootAdvanceIncome(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "satellite_grid",
        &Definition {
            modifiers: &[Modifier::VirtualIceAdvancement(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "midway_station_grid",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::BreakFeeHere(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "heinlein_grid",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::LoseCreditsOnRunClick],
            ..Definition::EMPTY
        },
    ),
    (
        "ruhr_valley",
        &Definition {
            timing: Timing {
                smart_rez: Some(|w| w.paid == PaidWindow::End),
                ..Timing::DEFAULT
            },
            modifiers: &[Modifier::ClickRunToll(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "mumbad_virtual_tour",
        &Definition {
            modifiers: &[Modifier::TrashRequired],
            ..Definition::EMPTY
        },
    ),
    (
        "old_hollywood_grid",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::StealRequiresCopy],
            ..Definition::EMPTY
        },
    ),
    (
        "off_the_grid",
        &Definition {
            modifiers: &[Modifier::RemoteOnly, Modifier::NoRunHere],
            triggers: &[on(Event::SuccessfulHq, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "chilo_city_grid",
        &Definition {
            timing: AT_ICE_OR_SERVER,
            triggers: &[on(Event::SuccessfulTraceHere, Effect::Tag(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "valley_grid",
        &Definition {
            timing: AT_ICE,
            triggers: &[on(Event::FullBreakHere, Effect::ReduceGripLimit(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "mason_bellamy",
        &Definition {
            reactions: &[Reaction::when(Event::BrokenIceEncounterEndedHere, |f| {
                f.runner_clicks() > 0
            })],
            triggers: &[on(
                Event::BrokenIceEncounterEndedHere,
                Effect::LoseClicks(Side::Runner, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "crisium_grid",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::SuppressSuccess],
            ..Definition::EMPTY
        },
    ),
    (
        "calibration_testing",
        &Definition {
            modifiers: &[Modifier::RemoteOnly],
            order_rule: Some(&crate::orders::Rule::AdvanceLocal {
                targets: crate::orders::LocalCards::OtherRoot,
                cost: 0,
                counters: crate::orders::LocalAdvancement::TrashThenPlace(1),
                prompt: "Place 1 advancement counter",
            }),
            abilities: &[action(
                Cost::TrashAfterSelection,
                &[order(Orders::AdvanceLocal)],
                |_| Offer {
                    label: Label::Custom(Key("Advance")),
                    ..Offer::new(Key("Place 1 advancement counter"))
                },
            )
            .requires(Requirement::OtherRoot { advanceable: false })],
            ..Definition::EMPTY
        },
    ),
    (
        "traffic_analyzer",
        &Definition {
            triggers: &[on(Event::IceRezzedHere, Effect::Trace(Bid::ABILITY))],
            trace: Some(&Trace::new(2, Number("Gain {0}₡", 1), &[Effect::Gain(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "forced_connection",
        &Definition {
            trace: Some(&Trace::new(3, Key("Take 2 tags"), &[Effect::Tag(2)])),
            ..ACCESS_TRACE
        },
    ),
    (
        "intake",
        &Definition {
            trace: Some(&Trace::new(
                4,
                Key("Return an installed card to the grip"),
                &[selection(Selection::Installed { margin: 0 })],
            )),
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                eligible: |t| {
                    t.faceup
                        && (t.card.kind == trace7_catalog::Kind::Program
                            || t.card.has_subtype("virtual"))
                },
                ..crate::selection::Target::RETURN_TO_GRIP
            })),
            ..ACCESS_TRACE
        },
    ),
    (
        "tempus",
        &Definition {
            trace: Some(&Trace::new(
                3,
                Key("Do 1 core damage"),
                &[Effect::Resolve(Event::Activated)],
            )),
            triggers: &[
                on(Event::AccessedOutsideArchives, Effect::Trace(Bid::ABILITY)),
                when(Event::Activated, |ctx| {
                    if ctx.stats.runner_clicks < 2 {
                        return Decision::Apply(|g| g.damage(1, Damage::Core));
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Source,
                        yes: Branch::pass(Answer::Choice(Number("Lose {0} clicks", 2))).paying(
                            crate::behavior::Price {
                                credits: 0,
                                clicks: 2,
                                power: 0,
                            },
                        ),
                        no: Branch::impact(
                            Answer::Choice(Key("Suffer 1 core damage")),
                            crate::combat::Impact::Damage(Damage::Core, 1),
                        ),
                    })
                }),
            ],
            ..ACCESS_TRACE
        },
    ),
    (
        "drone_screen",
        &Definition {
            reactions: &[Reaction::when(Event::RunStarted, |f| f.tagged())],
            triggers: &[on(Event::RunStarted, Effect::Trace(Bid::ABILITY))],
            trace: Some(&Trace::new(
                3,
                Number("{0} meat damage", 1),
                &[Effect::Damage(Damage::Meat, 1)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "fractal_threat_matrix",
        &Definition {
            triggers: &[on(
                Event::FullBreakHere,
                Effect::TrashStack {
                    by: Side::Corp,
                    count: 2,
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "manta_grid",
        &Definition {
            timing: THREATENED,
            reactions: &[Reaction::when(Event::SuccessfulRunEndedHere, |f| {
                f.runner_clicks() == 0 || f.runner_credits() < 6
            })],
            triggers: &[when(Event::SuccessfulRunEndedHere, |_| {
                Decision::Apply(|g| g.change_next_clicks(1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "bio_vault",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::RemoteOnly],
            abilities: &[action(
                Cost::TrashAndAdvance(2),
                &[Effect::Corp(CorpEffect::EndRun)],
                |_| Offer::new(Key("End the run")),
            )
            .requires(Requirement::DuringRun)],
            ..Definition::EMPTY
        },
    ),
    (
        "georgia_emelyov",
        &Definition {
            triggers: &[on(
                Event::FailedRunEndedHere,
                Effect::Damage(Damage::Net, 1),
            )],
            abilities: &[action(
                Cost::Pay(2),
                &[order(Orders::Move { optional: false })],
                |_| Offer {
                    cost: Some(Number("Pay {0}₡", 2)),
                    ..Offer::new(Key("Move"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "panic_button",
        &Definition {
            modifiers: &[Modifier::HqOnly],
            timing: Timing {
                smart_stop: THREATENED.smart_rez,
                ..THREATENED
            },
            abilities: &[action(Cost::Pay(1), &[Effect::Draw(1)], |_| Offer {
                cost: Some(Number("Pay {0}₡", 1)),
                ..Offer::new(Key("Draw 1 card"))
            })
            .requires(Requirement::DuringLocalRun)],
            ..Definition::EMPTY
        },
    ),
    (
        "prisec",
        &Definition {
            triggers: &[crate::combat::Access::Paid {
                credits: 2,
                steps: &[Effect::Tag(1), Effect::Damage(Damage::Meat, 1)],
            }
            .on(Event::AccessedInstalled)],
            ..Definition::EMPTY
        },
    ),
    (
        "ash_2x3zb9cy",
        &Definition {
            trace: Some(&Trace::new(
                4,
                Source("Access only {0}"),
                &[Effect::AccessOnlySource],
            )),
            ..SUCCESS_TRACE
        },
    ),
    (
        "bernice_mai",
        &Definition {
            trace: Some(&Trace {
                failure: &[Effect::TrashSelf],
                ..Trace::new(5, Number("Give {0} tag", 1), &[Effect::Tag(1)])
            }),
            ..SUCCESS_TRACE
        },
    ),
    (
        "cyberdex_virus_suite",
        &Definition {
            transcript: &crate::TranscriptStyle {
                plain_purge: true,
                ..crate::TranscriptStyle::STANDARD
            },
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Purge virus counters?")),
                    yes: Branch::steps(Confirmation::Optional, &[Effect::Corp(CorpEffect::Purge)]),
                    no: Branch::steps(Confirmation::Optional, &[]),
                })
            })],
            abilities: &[action(
                Cost::TrashAndAdvance(0),
                &[Effect::Corp(CorpEffect::Purge)],
                |_| Offer {
                    badge: Badge::Verb(Key("Purge")),
                    ..Offer::new(Key("Purge virus counters"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "red_herrings",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::StealCreditsHere(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "strongbox",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::StealClicksHere(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "ben_musashi",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::StealNetHere(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "expo_grid",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::RezzedAssetsHere) > 0 {
                        g.gain(Side::Corp, 1)?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hokusai_grid",
        &Definition {
            timing: THREATENED,
            triggers: &[on(Event::SuccessfulRun, Effect::Damage(Damage::Net, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "product_placement",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(Event::AccessedOutsideArchives, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "akitaro_watanabe",
        &Definition {
            timing: Timing {
                encounter_rez: Some(EncounterRez::Root(|ice| !ice.rezzed)),
                smart_rez: Some(|w| {
                    w.at_server && w.paid == PaidWindow::ApproachIce && w.approached.is_none()
                }),
                ..Timing::DEFAULT
            },
            modifiers: &[Modifier::IceRezDiscountHere(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "breaker_bay_grid",
        &Definition {
            modifiers: &[Modifier::RootRezDiscountHere(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "underway_grid",
        &Definition {
            timing: AT_ICE,
            modifiers: &[Modifier::NoBypassHere, Modifier::NoExposeHere],
            ..Definition::EMPTY
        },
    ),
    (
        "oaktown_grid",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::RootTrashCostHere(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "sansan_city_grid",
        &Definition {
            modifiers: &[Modifier::AdvancementHere(-1)],
            ..Definition::EMPTY
        },
    ),
    (
        "research_station",
        &Definition {
            modifiers: &[Modifier::HqOnly, Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    ("experiential_data", &EXPERIENTIAL_DATA),
    ("rutherford_grid", &RUTHERFORD_GRID),
];
