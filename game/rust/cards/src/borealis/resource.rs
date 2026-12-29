use super::CORE_COST;
use crate::ability::PassCoverage;
use crate::behavior::{Decision, when};
use crate::eligibility::Timing;
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "asmund_pudlat",
        &Definition {
            storage: Some(crate::selection::Storage {
                distinct: true,
                limit: 2,
                batch: Some(crate::selection::StorageBatch {
                    area: crate::selection::BatchArea::Stack,
                    limit: usize::MAX,
                    prompt: crate::ability::Text::Source("Host a virus or weapon on {0}?"),
                    hint: |first| {
                        Some(first.map_or(
                        Key("Choose up to 2 different titles. You can take 1 into your grip each turn."),
                        |p|crate::ability::Text::Card("Already chosen · {0}",p)))
                    },
                    decline: |n| {
                        if n > 0 {
                            Key("Keep 1")
                        } else {
                            Key("Host none")
                        }
                    },
                    group: None,
                    focus: false,
                    resolve: |set| {
                        set.shuffle();
                        set.host()
                    },
                }),
                accepts: |_, child| {
                    child.card().has_subtype("virus") || child.card().has_subtype("weapon")
                },
                ..crate::selection::Storage::RUNNER
            }),
            triggers: &[
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::SelectForStorage),
                ),
                crate::Trigger::question_effect(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::TakeHeld),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_twinning",
        &Definition {
            ai: &[Hint::ExtraAccess],
            modifiers: &[Modifier::InstalledSpendReward],
            turn_limits: &[crate::limits::TurnLimit::new(
                "Power gain",
                crate::limits::Usage::InstalledSpend,
            )],
            power_choice: crate::PowerChoice::Amount,
            access_amounts: Some(&crate::AccessAmounts {
                prompt: "Spend power counters for extra accesses from {0}? You have {1}.",
                amounts: &[
                    "Keep counters",
                    "Spend 1 · +1 access",
                    "Spend 2 · +2 accesses",
                ],
            }),
            reactions: &[
                Reaction::fixed(Event::FirstInstalledSpend),
                Reaction::optional(Event::HqBreach, |g| g.power() > 0),
                Reaction::optional(Event::RdBreach, |g| g.power() > 0),
            ],
            triggers: &[
                on(
                    Event::FirstInstalledSpend,
                    Effect::Runner(RunnerEffect::Power(1)),
                ),
                on(
                    Event::HqBreach,
                    Effect::Runner(RunnerEffect::ExtraAccessForPower(2)),
                ),
                on(
                    Event::RdBreach,
                    Effect::Runner(RunnerEffect::ExtraAccessForPower(2)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "info_bounty",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Mark payout",
                crate::limits::Usage::MarkRunEnded,
            )],
            reactions: &[
                Reaction::identify_mark(),
                Reaction::new(Event::FirstMarkRunEnded, |g| {
                    use crate::reactions::{Group, Hint};
                    Some(Hint {
                        group: (!g.breached_target()).then_some(Group::Inert),
                        ..Hint::FIXED
                    })
                }),
            ],
            triggers: &[
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::IdentifyMark),
                ),
                when(Event::FirstMarkRunEnded, |g| {
                    if g.breached_target {
                        Decision::Apply(|ctx| ctx.gain(Side::Runner, 2))
                    } else {
                        Decision::Done
                    }
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "avgustina_ivanovskaya",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Sabotage",
                crate::limits::Usage::InstalledVirus,
            )],
            triggers: &[on(
                Event::FirstVirusInstalled,
                Effect::Runner(RunnerEffect::Response(crate::Response::Sabotage(1))),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "daeg_first_net_cat",
        &Definition {
            reactions: &[
                Reaction::optional(Event::Scored, |g| g.can_charge()),
                Reaction::optional(Event::Stolen, |g| g.can_charge()),
            ],
            triggers: &[
                on(
                    Event::Scored,
                    Effect::Runner(RunnerEffect::Charge { optional: true }),
                ),
                on(
                    Event::Stolen,
                    Effect::Runner(RunnerEffect::Charge { optional: true }),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "environmental_testing",
        &Definition {
            reactions: &[
                Reaction::new(Event::EquipmentInstalled, |g| {
                    (g.power() < 3).then_some(crate::reactions::Hint::FIXED)
                }),
                Reaction::when(Event::PowerAdded, |g| g.power() >= 4),
            ],
            triggers: &[
                on(
                    Event::EquipmentInstalled,
                    Effect::Runner(RunnerEffect::Power(1)),
                ),
                on(Event::PowerAdded, Effect::TrashSelf),
                on(Event::PowerAdded, Effect::Gain(9)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "tsakhia_bankhar_gantulga",
        &Definition {
            reactions: &[Reaction::new(Event::TurnStarted, |_| {
                Some(OrderHint::ASSIGNMENT)
            })],
            triggers: &[crate::Trigger::preview(
                Event::TurnStarted,
                crate::TurnQuestion::AssignServer,
                |_| Decision::AssignServer,
            )],
            assignment: Some(&crate::ice::Assignment {
                prompt: "Choose a server. On the first ice you encounter there this turn, each unbroken subroutine does 1 net damage instead.",
                preview: "First encounter here this turn. Each subroutine resolves as 1 net damage.",
                alias: "Bankhar",
                label: "{0} · 1 net damage instead.",
                replacement: "1 net damage",
                net: 1,
            }),
            turn_limits: &[crate::limits::TurnLimit::new(
                "Subroutine replacement",
                crate::limits::Usage::ServerAssignment,
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "backstitching",
        &Definition {
            reactions: &[Reaction::identify_mark()],
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::IdentifyMark),
            )],
            bypass: Some(crate::ice::Bypass {
                decline: Some(crate::ice::JointDecline::Quoted(|_| {
                    crate::ability::Text::Key("Trash this resource to bypass the ice.")
                })),
                subtypes: &[],
                target: crate::ice::BypassTarget::MarkedServer,
                once: false,
                cost: crate::ice::BypassCost::Trash,
                prompt: crate::ice::BypassPrompt::Source("Trash {0} to bypass this ice?"),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "no_free_lunch",
        &Definition {
            timing: Timing {
                smart_stop: Some(|w| {
                    if w.mode == Some("remove-tag") {
                        w.remove_tag()
                    } else {
                        w.runner.emergency_credits(w.paid, w.source, 3)
                    }
                }),
                on_pass: Some(|w| w.pass_removal()),
                ..Timing::DEFAULT
            },
            abilities: &[
                action(Cost::TrashAndPay(0), &[Effect::Gain(3)], |_| Offer {
                    cue: Some("credits"),
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Hidden,
                    ..Offer::gain(3)
                })
                .mode("gain", 0)
                .keep_pass(PassCoverage::EmergencyCredits)
                .identified(0),
                action(Cost::TrashAndPay(0), &[Effect::RemoveTags(1)], |_| Offer {
                    cue: Some("tag"),
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Remove {0} tag", 1))
                })
                .requires(Requirement::Tagged)
                .mode("remove-tag", 1)
                .keep_pass(PassCoverage::TagRemoval)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dr_nuka_vrolyck",
        &Definition {
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(2))),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[action(Cost::ClickPower(1), &[Effect::Draw(3)], |_| Offer {
                detail: Some(Key("Trashed after the last power counter")),
                cue: Some("draw"),
                badge: Badge::Hidden,
                dynamic: Some("resource-action"),
                ..Offer::new(Number("Draw {0} cards", 3))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "light_the_fire",
        &Definition {
            run_notes: crate::RunNotes {
                commitment: Some(crate::ability::Text::Plus(
                    &Key("Trash this card"),
                    &CORE_COST.label,
                )),
                server_prompt: "Run a remote",
                ..crate::RunNotes::STANDARD
            },
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[Effect::StartRun(Run {
                    target: Target::Remote,
                    suppress_root: true,
                    ..Run::ANY
                })],
                |_| Offer {
                    cue: Some("run"),
                    dynamic: Some("resource-action"),
                    detail: Some(Key("Root cards lose abilities · Trash them on success")),
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Run a remote"))
                },
            )
            .pay_extra(&CORE_COST)],
            triggers: &[when(Event::OwnRunSuccessful, |_| {
                Decision::Apply(|g| g.trash_attacked_root())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "stoneship_chart_room",
        &Definition {
            timing: Timing {
                smart_stop: Some(|w| match w.paid {
                    PaidWindow::Start if w.active == Side::Runner => {
                        w.mode == Some("charge") && w.runner.charge_at_start()
                    }
                    PaidWindow::Start => {
                        w.mode == Some("draw") && w.stack > 0 && w.runner.turn_start_threat()
                    }
                    PaidWindow::End => w.active == Side::Runner && w.stack > 0,
                    PaidWindow::Response => w.stack > 0,
                    PaidWindow::ApproachIce => w.stack > 0 && w.runner.encounter_effect(),
                    PaidWindow::ApproachServer => w.mode == Some("charge") || w.stack > 0,
                    _ => false,
                }),
                ..Timing::DEFAULT
            },
            abilities: &[
                action(Cost::TrashAndPay(0), &[Effect::Draw(2)], |_| Offer {
                    cue: Some("draw"),
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Draw {0} cards", 2))
                })
                .mode("draw", 0)
                .keep_pass(PassCoverage::BeforeDraw)
                .identified(0),
                action(
                    Cost::TrashAndPay(0),
                    &[Effect::Runner(RunnerEffect::Charge { optional: false })],
                    |_| Offer {
                        cue: Some("charge"),
                        cost: Some(Key("Trash this card")),
                        badge: Badge::Hidden,
                        ..Offer::new(Key("Charge an installed card"))
                    },
                )
                .requires(Requirement::CanCharge)
                .mode("charge", 1)
                .keep_pass(PassCoverage::BeforeDraw)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
];
