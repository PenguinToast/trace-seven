use crate::behavior::{
    Branch, Choice, Count, Damage, Decision, Label as Answer, Price, Prompt, when,
};
use crate::selection::{GripInstall, Instead, RunnerPile, ToGrip};
use crate::shared::prelude::*;

const fn trash_first_broken(class: Class) -> Definition {
    const TRIGGERS: &[crate::Trigger] = &[crate::on_subject(
        Event::OwnFirstMatchingBreak,
        Effect::TrashBrokenIce,
    )];
    Definition {
        run_notes: crate::RunNotes {
            first_matching_break: Some(class),
            ..crate::RunNotes::CHOOSE
        },
        play: &[Effect::StartRun(Run::ANY)],
        triggers: TRIGGERS,
        ..Definition::EMPTY
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "demolition_run",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            modifiers: &[Modifier::FreeAccessTrash { first_hq: false }],
            play: &[Effect::StartRun(Run {
                target: Target::HqOrRd,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "trade_in",
        &Definition {
            requires: &[Condition::TrashInstalled(
                trace7_catalog::Kind::Hardware,
                "Trash 1 hardware",
            )],
            pay_extra: &[Effect::RunnerPile(RunnerPile::TrashForPrice(
                trace7_catalog::Kind::Hardware,
            ))],
            play: &[
                Effect::Runner(RunnerEffect::GainHalfPrice),
                Effect::Runner(RunnerEffect::SearchStack(
                    crate::selection::StackChoice::Hardware,
                )),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "scavenge",
        &Definition {
            requires: &[Condition::TrashInstalled(
                trace7_catalog::Kind::Program,
                "Trash 1 installed program",
            )],
            pay_extra: &[Effect::RunnerPile(RunnerPile::TrashForPrice(
                trace7_catalog::Kind::Program,
            ))],
            play: &[Effect::Runner(RunnerEffect::ReinstallProgram)],
            ..Definition::EMPTY
        },
    ),
    (
        "hostage",
        &Definition {
            play: &[Effect::Runner(RunnerEffect::SearchStack(
                crate::selection::StackChoice::Connection,
            ))],
            ..Definition::EMPTY
        },
    ),
    (
        "eureka",
        &Definition {
            play: &[Effect::Runner(RunnerEffect::InstallTopOrTrash(10))],
            ..Definition::EMPTY
        },
    ),
    (
        "employee_strike",
        &Definition {
            modifiers: &[Modifier::BlankOpponentIdentity],
            ..Definition::EMPTY
        },
    ),
    (
        "rumor_mill",
        &Definition {
            modifiers: &[Modifier::BlankUniqueNonRegion],
            ..Definition::EMPTY
        },
    ),
    (
        "quest_completed",
        &Definition {
            requires: &[Condition::EachCentral],
            play: &[Effect::RunnerPile(RunnerPile::AccessRoot)],
            ..Definition::EMPTY
        },
    ),
    (
        "queens_gambit",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::AdvanceRemote {
                limit: 3,
                reward: 2,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "recon",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[crate::on(
                Event::OwnFirstEncounter,
                Effect::OfferJackOut { named: false },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "drive_by",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::ExposeRemote)],
            triggers: &[crate::on_subject(
                Event::OwnExposure,
                Effect::TrashExposedAsset,
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "careful_planning",
        &Definition {
            requires: &[Condition::FirstAction],
            play: &[Effect::RunnerPile(RunnerPile::BlockRemoteRez)],
            ..Definition::EMPTY
        },
    ),
    (
        "social_engineering",
        &Definition {
            requires: &[Condition::FirstAction],
            play: &[Effect::RunnerPile(RunnerPile::WatchRez)],
            triggers: &[crate::on_subject(
                Event::ChosenIceRezzed,
                Effect::GainPrintedCost,
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "forged_activation_orders",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::ForceRez)],
            ..Definition::EMPTY
        },
    ),
    (
        "kraken",
        &Definition {
            requires: &[Condition::StoleThisTurn],
            play: &[Effect::Runner(RunnerEffect::ChooseServerForIceTrash)],
            ..Definition::EMPTY
        },
    ),
    (
        "leverage",
        &Definition {
            requires: &[Condition::SuccessfulHq],
            triggers: &[when(Event::Played, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::new(Answer::AnswerWith(Number("{0} bad publicity", 2)), |g| {
                        g.queue(&[Effect::BadPublicity(2)])
                    }),
                    no: Branch::new(Answer::AnswerWith(Key("Prevent all damage")), |g| {
                        g.queue(&[Effect::PreventDamageUntilRunnerTurn])
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "the_noble_path",
        &Definition {
            run_notes: crate::RunNotes {
                deferred_target: true,
                ..crate::RunNotes::CHOOSE
            },
            play: &[Effect::TrashHand, Effect::StartRun(Run::ANY)],
            modifiers: &[Modifier::PreventDamageCosts],
            prevention: Some(|f| {
                Some(crate::prevention::Offer {
                    choice: crate::prevention::Choice::Automatic,
                    cost: crate::prevention::Cost::Free,
                    limit: f.remaining,
                })
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "surge",
        &Definition {
            requires: &[Condition::ProgramGainedVirus],
            play: &[Effect::RunnerPile(RunnerPile::VirusOnGains(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "tinkering",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::AddPrimarySubtypes)],
            ..Definition::EMPTY
        },
    ),
    (
        "mass_install",
        &Definition {
            play: &[Effect::Runner(RunnerEffect::DiscountInstall {
                cards: GripInstall::ProgramsUpTo(3),
                amount: 0,
                review_target: false,
            })],
            ..Definition::EMPTY
        },
    ),
    ("forked", &trash_first_broken(Class::Sentry)),
    ("knifed", &trash_first_broken(Class::Barrier)),
    ("spooned", &trash_first_broken(Class::CodeGate)),
    (
        "feint",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                automatic: Some(crate::BypassAt::First(2)),
                ..crate::RunNotes::STANDARD
            },
            triggers: &[on(Event::OwnTargetSuccessful, Effect::PreventBreach)],
            ..Definition::EMPTY
        },
    ),
    (
        "injection_attack",
        &Definition {
            run_notes: crate::RunNotes {
                deferred_target: true,
                ..crate::RunNotes::CHOOSE
            },
            play: &[
                Effect::Runner(RunnerEffect::RunBoost(crate::selection::RunBoost::NextRun(
                    2,
                ))),
                Effect::StartRun(Run::ANY),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "lean_and_mean",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[when(Event::OwnRunStarted, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::InstalledRunnerKind(trace7_catalog::Kind::Program)) <= 3 {
                        g.queue(&[Effect::StrengthenBreakers(2)])?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "pushing_the_envelope",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[when(Event::OwnRunStarted, |ctx| {
                if ctx.stats.grip <= 2 {
                    Decision::Apply(|g| g.queue(&[Effect::StrengthenBreakers(2)]))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "system_seizure",
        &Definition {
            modifiers: &[Modifier::RetainFirstBoost],
            ..Definition::EMPTY
        },
    ),
    (
        "independent_thinking",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::TrashForDraw {
                limit: 5,
                double_for: crate::selection::DoubleFor::Directive,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "divide_and_conquer",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Archives,
                ..Run::ANY
            })],
            triggers: &[
                on(
                    Event::AfterAttackedBreach,
                    Effect::AdditionalBreach(crate::Central::Hq),
                ),
                on(
                    Event::AfterAttackedBreach,
                    Effect::AdditionalBreach(crate::Central::Rd),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "exploit",
        &Definition {
            requires: &[Condition::AllCentrals],
            play: &[Effect::RunnerPile(RunnerPile::DerezMany(3))],
            ..Definition::EMPTY
        },
    ),
    (
        "contaminate",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::VirusOnEmpty(3))],
            ..Definition::EMPTY
        },
    ),
    (
        "en_passant",
        &Definition {
            requires: &[Condition::SuccessfulRun],
            play: &[Effect::RunnerPile(RunnerPile::TrashPassedIce)],
            ..Definition::EMPTY
        },
    ),
    (
        "run_amok",
        &Definition {
            play: &[Effect::StartRun(Run::ANY)],
            run_notes: crate::RunNotes::CHOOSE,
            triggers: &[on(
                Event::OwnRunEnded,
                Effect::RunnerPile(RunnerPile::TrashNewIce),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "leave_no_trace",
        &Definition {
            play: &[Effect::StartRun(Run::ANY)],
            run_notes: crate::RunNotes::CHOOSE,
            triggers: &[on(Event::OwnRunEnded, Effect::DerezNewIce)],
            ..Definition::EMPTY
        },
    ),
    (
        "syn_attack",
        &Definition {
            triggers: &[when(Event::Played, |ctx| {
                if ctx.stats.hq < 2 {
                    return Decision::Apply(|g| g.queue(&[Effect::DrawFor(Side::Corp, 4)]));
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::new(Answer::AnswerWith(Number("Draw {0} cards", 4)), |g| {
                        g.queue(&[Effect::DrawFor(Side::Corp, 4)])
                    }),
                    no: Branch::new(Answer::AnswerWith(Number("Discard {0} cards", 2)), |g| {
                        g.queue(&[Effect::Corp(CorpEffect::Batch(
                            crate::orders::Batch::DiscardHq(2),
                        ))])
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "inject",
        &Definition {
            play: &[Effect::RevealStackSplit {
                count: 4,
                trash: trace7_catalog::Kind::Program,
                per: 1,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "office_supplies",
        &Definition {
            modifiers: &[Modifier::LinkDiscount(1)],
            triggers: &[when(Event::Played, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(Answer::Choice(Number("Gain {0} credits", 4)), |g| {
                        g.queue(&[Effect::Gain(4)])
                    }),
                    no: Branch::new(Answer::Choice(Number("Draw {0} cards", 4)), |g| {
                        g.queue(&[Effect::Draw(4)])
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "white_hat",
        &Definition {
            requires: &[Condition::AnyCentral(
                "Requires a successful run on a central server this turn.",
            )],
            trace: Some(&crate::trace::Trace {
                failure: &[Effect::Inspect(crate::selection::Inspection::RevealHq(2))],
                ..crate::trace::Trace::new(3, Key("Prevent"), &[])
            }),
            play: &[Effect::Trace(crate::trace::Bid::ABILITY)],
            ..Definition::EMPTY
        },
    ),
    (
        "credit_kiting",
        &Definition {
            requires: &[Condition::AnyCentral(
                "Requires a successful run on a central server this turn.",
            )],
            play: &[
                Effect::Runner(RunnerEffect::DiscountInstall {
                    cards: GripInstall::Discounted,
                    amount: 8,
                    review_target: false,
                }),
                Effect::Tag(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "escher",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::SwapPairs(None)),
                ..crate::RunNotes::STANDARD
            },
            ..Definition::EMPTY
        },
    ),
    (
        "fear_the_masses",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::RevealToMill(1)),
                ..crate::RunNotes::STANDARD
            },
            ..Definition::EMPTY
        },
    ),
    (
        "mining_accident",
        &Definition {
            requires: &[Condition::AnyCentral("Successful run")],
            triggers: &[
                when(Event::Played, |_| Decision::Apply(|g| g.remove_from_game())),
                when(Event::Activated, |ctx| {
                    let take =
                        |g: &mut dyn crate::behavior::Actions| g.queue(&[Effect::BadPublicity(1)]);
                    if ctx.stats.corp_credits < 5 {
                        return Decision::Apply(take);
                    }
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Source,
                        yes: Branch::new(Answer::AnswerWith(Number("Pay {0}₡", 5)), |_| Ok(()))
                            .paying(Price::credits(5)),
                        no: Branch::new(Answer::AnswerWith(Number("{0} bad publicity", 1)), take),
                    })
                }),
            ],
            play: &[Effect::Resolve(Event::Activated)],
            ..Definition::EMPTY
        },
    ),
    (
        "cbi_raid",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::OrderHand),
                ..crate::RunNotes::STANDARD
            },
            ..Definition::EMPTY
        },
    ),
    (
        "exploratory_romp",
        &Definition {
            play: &[Effect::StartRun(Run::ANY)],
            run_notes: crate::RunNotes {
                instead: Some(Instead::RemoveAdvancement {
                    limit: 3,
                    target: None,
                }),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "insight",
        &Definition {
            play: &[Effect::OfferOrderRd(4), Effect::RevealRd(4)],
            ..Definition::EMPTY
        },
    ),
    (
        "falsified_credentials",
        &Definition {
            play: &[Effect::PredictExposure(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "account_siphon",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::Transfer {
                    limit: 5,
                    multiplier: 2,
                    tags: 2,
                }),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "diversion_of_funds",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::Transfer {
                    limit: 5,
                    multiplier: 1,
                    tags: 0,
                }),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "wanton_destruction",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::TrashPerClick),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "vamp",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::PayToDrain),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "because_i_can",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Remote,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::ShuffleRoot),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "singularity",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Remote,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::TrashRoot),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "retrieval_run",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Archives,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::HeapProgram),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "indexing",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::OrderRd(5)),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "embezzle",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::RevealAndTrash {
                    count: 2,
                    reward: 4,
                }),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "glut_cipher",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Archives,
                ..Run::ANY
            })],
            run_notes: crate::RunNotes {
                instead: Some(Instead::RestoreAndTrash(5)),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "power_to_the_people",
        &Definition {
            requires: &[Condition::FirstAction],
            play: &[Effect::DelayUntilTurnEnd],
            triggers: &[on(Event::DelayedAgendaAccess, Effect::Gain(7))],
            ..Definition::EMPTY
        },
    ),
    (
        "three_steps_ahead",
        &Definition {
            requires: &[Condition::FirstAction],
            play: &[Effect::DelayUntilTurnEnd],
            triggers: &[when(Event::DelayedTurnEnd, |_| {
                Decision::Apply(|g| {
                    g.gain(
                        Side::Runner,
                        g.count(Count::SuccessfulRuns).saturating_mul(2),
                    )
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "populist_rally",
        &Definition {
            requires: &[Condition::InstalledSubtype(
                "seedy",
                "Requires a seedy card",
            )],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.change_next_clicks(-1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "peace_in_our_time",
        &Definition {
            requires: &[Condition::FirstAction, Condition::NoScoreLastTurn],
            play: &[
                Effect::Gain(10),
                Effect::GainFor(Side::Corp, 5),
                Effect::PreventRuns,
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "encore",
        &Definition {
            requires: &[Condition::AllCentrals],
            remove_after_play: true,
            play: &[Effect::ExtraRunnerTurn],
            ..Definition::EMPTY
        },
    ),
    (
        "running_interference",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                add_printed_rez: true,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "scrubbed",
        &Definition {
            modifiers: &[Modifier::FirstEncounterStrength(-2)],
            ..Definition::EMPTY
        },
    ),
    (
        "freedom_through_equality",
        &Definition {
            triggers: &[when(Event::Stolen, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Runner, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "government_investigations",
        &Definition {
            modifiers: &[Modifier::NoSecretTwo],
            ..Definition::EMPTY
        },
    ),
    (
        "interdiction",
        &Definition {
            modifiers: &[Modifier::NoRootRezDuringRunnerTurn],
            ..Definition::EMPTY
        },
    ),
    (
        "itinerant_protesters",
        &Definition {
            modifiers: &[Modifier::CorpHandPerBadPublicity(-1)],
            ..Definition::EMPTY
        },
    ),
    (
        "traffic_jam",
        &Definition {
            modifiers: &[Modifier::RequirementPerCorpCopy(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "unscheduled_maintenance",
        &Definition {
            modifiers: &[Modifier::NoFurtherIceInstalls],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_scandal",
        &Definition {
            modifiers: &[Modifier::ExtraBadPublicity(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_grant",
        &Definition {
            triggers: &[on(
                Event::FirstRunnerInstall,
                Effect::GainFor(Side::Corp, -1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "system_outage",
        &Definition {
            triggers: &[on(Event::FurtherCorpDraw, Effect::GainFor(Side::Corp, -1))],
            ..Definition::EMPTY
        },
    ),
    (
        "net_celebrity",
        &Definition {
            bonuses: crate::bonuses::Bonuses::recurring(1, |spend| {
                matches!(spend, crate::bonuses::Spend::Run { .. })
            }),
            play: &[Effect::Load(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "labor_rights",
        &Definition {
            remove_after_play: true,
            play: &[
                Effect::TrashStack(3),
                Effect::RunnerPile(RunnerPile::Recycle(3)),
                Effect::Draw(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "freelance_coding_contract",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::TrashPrograms {
                limit: 5,
                gain: 2,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "frame_job",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::Forfeit)],
            ..Definition::EMPTY
        },
    ),
    (
        "executive_wiretaps",
        &Definition {
            play: &[Effect::RevealHq],
            ..Definition::EMPTY
        },
    ),
    (
        "infiltration",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(Answer::Choice(Number("Gain {0}₡", 2)), |g| {
                        g.gain(Side::Runner, 2)
                    }),
                    no: Branch::new(Answer::Choice(Key("Expose")), |g| {
                        g.queue(&[Effect::RunnerPile(RunnerPile::Expose)])
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "satellite_uplink",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::ExposeMany(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "spot_the_prey",
        &Definition {
            run_notes: crate::RunNotes {
                deferred_target: true,
                ..crate::RunNotes::CHOOSE
            },
            play: &[
                Effect::RunnerPile(RunnerPile::ExposeRoot),
                Effect::StartRun(Run::ANY),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "emergency_shutdown",
        &Definition {
            requires: &[Condition::SuccessfulHq],
            play: &[Effect::RunnerPile(RunnerPile::DerezIce)],
            ..Definition::EMPTY
        },
    ),
    (
        "lawyer_up",
        &Definition {
            play: &[
                Effect::ChooseTags(crate::selection::TagOffer::Remove(2)),
                Effect::Draw(3),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mad_dash",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[when(Event::OwnRunEnded, |_| {
                Decision::Apply(|g| {
                    if g.context().stole_during_run {
                        g.add_to_score(Side::Runner, 1)
                    } else {
                        g.damage(1, Damage::Meat)
                    }
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "blackmail",
        &Definition {
            requires: &[Condition::BadPublicity],
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                ice_rez_limit: Some(0),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "deep_data_mining",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                extra_access: AccessCount::UnusedMemory(4),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mars_for_martians",
        &Definition {
            requires: &[Condition::FirstAction],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let n = g.count(Count::InstalledResourceSubtype("clan"));
                    g.queue(&[Effect::Draw(n as u8), Effect::GainPerTag])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "high_stakes_job",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                target: Target::WithUnrezzedIce,
                gain_after_success: 12,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "inside_job",
        &Definition {
            run_notes: crate::RunNotes {
                automatic: Some(crate::run::BypassAt::First(1)),
                ..crate::RunNotes::CHOOSE
            },
            play: &[Effect::StartRun(Run::ANY)],
            ..Definition::EMPTY
        },
    ),
    (
        "spear_phishing",
        &Definition {
            run_notes: crate::RunNotes {
                automatic: Some(crate::run::BypassAt::Innermost),
                ..crate::RunNotes::CHOOSE
            },
            play: &[Effect::StartRun(Run::ANY)],
            ..Definition::EMPTY
        },
    ),
    (
        "showing_off",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                extra_access: AccessCount::Bottom,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "ive_had_worse",
        &Definition {
            play: &[Effect::Draw(3)],
            triggers: &[on(Event::NetOrMeatDamageTrash, Effect::Draw(3))],
            ..Definition::EMPTY
        },
    ),
    (
        "data_breach",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                follow_up: Some(crate::FollowUp::RepeatRd { gain: 0 }),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mobius",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                follow_up: Some(crate::FollowUp::RepeatRd { gain: 4 }),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "amped_up",
        &Definition {
            play: &[Effect::GainClicks(3), Effect::DamageCost(Damage::Core, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "black_hat",
        &Definition {
            trace: Some(&crate::trace::Trace {
                failure: &[Effect::ExtraCentralAccess(2)],
                ..crate::trace::Trace::new(4, Key("Prevent"), &[])
            }),
            play: &[Effect::Trace(crate::trace::Bid::ABILITY)],
            ..Definition::EMPTY
        },
    ),
    (
        "build_script",
        &Definition {
            play: &[Effect::Gain(1), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "calling_in_favors",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Runner, g.count(Count::Connections)))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "career_fair",
        &Definition {
            play: &[Effect::Runner(RunnerEffect::DiscountInstall {
                review_target: false,
                cards: GripInstall::Resources,
                amount: 3,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "day_job",
        &Definition {
            extra_play_clicks: 3,
            ai: &[Hint::credits(10)],
            play: &[Effect::Gain(10)],
            ..Definition::EMPTY
        },
    ),
    (
        "deja_vu",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Heap { first_virus: None })],
            ..Definition::EMPTY
        },
    ),
    (
        "diesel",
        &Definition {
            play: &[Effect::Draw(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "dirty_laundry",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                gain_after_success: 5,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "early_bird",
        &Definition {
            requires: &[Condition::FirstAction],
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::GainClicks(1), Effect::StartRun(Run::ANY)],
            ..Definition::EMPTY
        },
    ),
    (
        "easy_mark",
        &Definition {
            ai: &[Hint::credits(3)],
            play: &[Effect::Gain(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "exclusive_party",
        &Definition {
            triggers: &[
                on(Event::Played, Effect::Draw(1)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, g.count(Count::CopiesInHeap)))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "express_delivery",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Top { count: 4, max: 1 })],
            ..Definition::EMPTY
        },
    ),
    (
        "fisk_investment_seminar",
        &Definition {
            requires: &[Condition::FirstAction],
            play: &[Effect::DrawTogether(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "game_day",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let n =
                        (g.count(Count::GripLimit) as usize).saturating_sub(g.context().stats.grip);
                    g.queue(&[Effect::Draw(u8::try_from(n).map_err(|_| "Draw limit")?)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "guinea_pig",
        &Definition {
            play: &[Effect::TrashHand, Effect::Gain(10)],
            ..Definition::EMPTY
        },
    ),
    (
        "hot_pursuit",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            triggers: &[
                on(Event::OwnRunSuccessful, Effect::Gain(9)),
                on(Event::OwnRunSuccessful, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "legwork",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                extra_access: AccessCount::Extra(2),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "levy_ar_lab_access",
        &Definition {
            triggers: &[
                on(Event::Played, Effect::ShuffleHandAndDiscard),
                on(Event::Played, Effect::Draw(5)),
                when(Event::Played, |_| Decision::Apply(|g| g.remove_from_game())),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "lucky_find",
        &Definition {
            ai: &[Hint::credits(9)],
            play: &[Effect::Gain(9)],
            ..Definition::EMPTY
        },
    ),
    (
        "modded",
        &Definition {
            play: &[Effect::Runner(RunnerEffect::DiscountInstall {
                review_target: false,
                cards: GripInstall::Equipment,
                amount: 3,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "networking",
        &Definition {
            triggers: &[
                on(
                    Event::Played,
                    Effect::Runner(RunnerEffect::Response(Response::RemoveTags(1))),
                ),
                when(Event::Played, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Return a card to the grip")),
                        yes: Branch::new(Answer::AnswerWith(Number("{0}₡", 1)), |g| {
                            g.return_to_hand()
                        })
                        .paying(Price::credits(1)),
                        no: Branch::new(Answer::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "notoriety",
        &Definition {
            requires: &[Condition::AllCentrals],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Runner, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "paper_tripping",
        &Definition {
            requires: &[Condition::FirstAction],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.remove_tags(g.context().stats.tags))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "power_nap",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Runner, 2 + g.count(Count::DoublesInHeap)))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "process_automation",
        &Definition {
            play: &[Effect::Gain(2), Effect::Draw(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "quality_time",
        &Definition {
            play: &[Effect::Draw(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "special_order",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Breaker)],
            ..Definition::EMPTY
        },
    ),
    (
        "stimhack",
        &Definition {
            play: &[Effect::StartRun(Run {
                credits: 9,
                ..Run::ANY
            })],
            triggers: &[on(Event::OwnRunEnded, Effect::DamageCost(Damage::Core, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "the_makers_eye",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                extra_access: AccessCount::Extra(2),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "uninstall",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Installed {
                max: 1,
                optional: false,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "windfall",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let Some(print) = g.shuffle_and_top(Side::Runner) else {
                        return Ok(());
                    };
                    let value = match print.card().kind {
                        trace7_catalog::Kind::Event => 0,
                        _ => print.card().cost.unwrap_or_default(),
                    };
                    g.queue(&[Effect::TrashTop, Effect::Gain(value)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
];
