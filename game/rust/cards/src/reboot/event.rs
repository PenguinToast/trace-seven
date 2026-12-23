use crate::behavior::{Count, Decision, when};
use crate::selection::{GripInstall, RunnerPile, StackChoice, ToGrip};
use crate::shared::prelude::*;

const TRAIL_PAYOUT: i16 = 3;
const TRAIL_REVERSE: &str = "reboot_moment_of_truth";
const FUTURE_REVERSE: &str = "reboot_epiph4ny";

fn lose_credit(g: &mut dyn crate::behavior::Actions) -> crate::behavior::Result {
    g.lose_credits(Side::Corp, 1);
    Ok(())
}

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_by_popular_demand",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run::ANY); 4],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_cloudburst",
        &Definition {
            stack_target: Some(|id| {
                id.card().has_subtype("cloud") && id.card().has_subtype("icebreaker")
            }),
            play: &[Effect::Runner(RunnerEffect::SearchStack(
                StackChoice::InstallMatching {
                    discount: 0,
                    attach: true,
                },
            ))],
            modifiers: &[Modifier::HostStrength(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_reverse_engineering",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                ..Run::ANY
            })],
            stack_target: Some(|id| id.card().kind == trace7_catalog::Kind::Hardware),
            reactions: &[Reaction::when(Event::OwnRunEnded, |g| g.successful_run())],
            triggers: &[when(Event::OwnRunEnded, |_| {
                Decision::Apply(|g| {
                    let discount = g.context().rd_accessed;
                    g.queue(&[Effect::Runner(RunnerEffect::SearchStack(
                        StackChoice::InstallMatching {
                            discount,
                            attach: false,
                        },
                    ))])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_multitasking",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                target: Target::HqOrRd,
                ..Run::ANY
            })],
            reactions: &[Reaction::when(Event::OwnRunEnded, |g| g.successful_run())],
            triggers: &[on(
                Event::OwnRunEnded,
                Effect::Runner(RunnerEffect::DiscountInstall {
                    cards: GripInstall::HardwareOrResourcesUpTo(2),
                    amount: 2,
                    review_target: false,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_on_the_trail",
        &Definition {
            ai: &[crate::ai::Hint::FirstCentralPayout {
                amount: TRAIL_PAYOUT,
                reverse: TRAIL_REVERSE,
            }],
            triggers: &[when(Event::FirstCentralSuccess, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::SourceCredits) == TRAIL_PAYOUT - 1 {
                        let back = trace7_catalog::id(TRAIL_REVERSE)
                            .map_err(|_| "Missing current reverse")?;
                        g.queue(&[
                            Effect::Load(1),
                            Effect::Take(TRAIL_PAYOUT),
                            Effect::FlipTo(back),
                        ])
                    } else {
                        g.queue(&[Effect::Load(1)])
                    }
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_moment_of_truth",
        &Definition {
            modifiers: &[Modifier::FrontPrint("reboot_on_the_trail")],
            triggers: &[when(Event::Stolen, |_| {
                Decision::Apply(|g| g.queue(&[Effect::TrashSelf, Effect::Gain(7)]))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_code_siphon",
        &crate::historical::event::discounted_stack_run(5),
    ),
    (
        "reboot_for_the_laughs",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            modifiers: &[Modifier::FreeAccessTrash { first_hq: true }],
            triggers: &[crate::on(Event::ScoreFromHeap, Effect::RecoverSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_smashing_spree",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.create_events("reboot_demolition_run", 3))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_connect_the_dots",
        &Definition {
            play: &[
                Effect::Draw(1),
                Effect::StartRun(Run {
                    target: Target::Rd,
                    ..Run::ANY
                }),
            ],
            triggers: &[
                on(Event::ScoreFromHeap, Effect::RecoverSelf),
                when(Event::OwnRunEnded, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, g.context().rd_accessed))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_stakeout",
        &Definition {
            ai: &[crate::ai::Hint::PayForRevealedPrograms],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    g.offer_revealed_stack(5, 1, |id| {
                        let card = id.card();
                        card.kind == trace7_catalog::Kind::Event && card.has_subtype("run")
                    })
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_company_mixer",
        &Definition {
            play: &[
                Effect::Draw(1),
                crate::selection::batch::Movement::BottomGrip.select(None),
            ],
            after_runner_batch: Some(|batch| {
                let count = u8::try_from(batch.moved).map_err(|_| "Draw limit")?;
                Ok((count > 0).then_some(Effect::Draw(count)))
            }),
            triggers: &[on(Event::ScoreFromHeap, Effect::RecoverSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_stolen_contacts",
        &Definition {
            ai: &[crate::ai::Hint::FillGripWithIncome {
                copies: 3,
                credits: 3,
            }],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.create_events("easy_mark", 3))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_blue_monday",
        &Definition {
            ai: &[crate::ai::Hint::ResetBank(3)],
            triggers: &[
                when(Event::Played, |_| {
                    Decision::Apply(|g| {
                        g.lose_credits(Side::Runner, g.context().stats.runner_credits);
                        g.gain(Side::Runner, 3)
                    })
                }),
                on(Event::BrokeAtStartFromHeap, Effect::RecoverSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_repurpose",
        &Definition {
            pay_requires: &[Condition::TrashInstalledCards(3)],
            pay_extra: &[Effect::RunnerPile(RunnerPile::TrashAsCost(3))],
            play: &[Effect::Draw(7)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_fuzzing",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.create_events("tinkering", 3))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_downsizing",
        &Definition {
            triggers: &[
                when(Event::Advanced, |_| Decision::Apply(lose_credit)),
                when(Event::Purged, |_| Decision::Apply(lose_credit)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_bad_seed",
        &Definition {
            play: &[Effect::Gain(4), Effect::RunnerPile(RunnerPile::VirusOnCorp)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_futureproofing",
        &Definition {
            ai: &[crate::ai::Hint::InstallOnSuccess(FUTURE_REVERSE)],
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                target: Target::HqOrRd,
                ..Run::ANY
            })],
            reactions: &[Reaction::when(Event::OwnRunEnded, |g| g.successful_run())],
            triggers: &[when(Event::OwnRunEnded, |_| {
                Decision::Apply(|g| {
                    let reverse =
                        trace7_catalog::id(FUTURE_REVERSE).map_err(|_| "Missing Epiph4ny print")?;
                    g.queue(&[Effect::InstallReverse(reverse)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_power_to_the_people",
        &Definition {
            requires: &[Condition::FirstAction],
            play: &[Effect::DelayUntilTurnEnd],
            triggers: &[on(Event::DelayedAgendaAccess, Effect::Gain(9))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_freelance_coding_contract",
        &crate::historical::event::coding_contract::<2>(),
    ),
    (
        "reboot_satellite_uplink",
        &Definition {
            play: &[Effect::RunnerPile(RunnerPile::ExposeMany(3))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_blackmail",
        &Definition {
            requires: &[Condition::BadPublicity],
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                ice_rez_limit: Some(1),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    ("reboot_build_script", &super::refill::<2, 2>()),
    (
        "reboot_express_delivery",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Top { count: 6, max: 2 })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_uninstall",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Installed {
                max: 2,
                optional: true,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_day_job",
        &Definition {
            extra_play_clicks: 3,
            ai: &[Hint::credits(11)],
            play: &[Effect::Gain(11)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_exclusive_party",
        &Definition {
            triggers: &[
                on(Event::Played, Effect::Draw(1)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, 1 + g.count(Count::CopiesInHeap)))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_market_disruption",
        &Definition {
            ai: &[Hint::credits(2)],
            triggers: &[
                on(Event::Played, Effect::Gain(2)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| g.gain(Side::Corp, -g.context().stats.corp_credits.min(2)))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    ("reboot_process_automation", &super::refill::<3, 1>()),
];
