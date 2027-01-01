use crate::behavior::{Decision, when};
use crate::shared::prelude::*;

const fn host_assignment(event: Event) -> Reaction {
    Reaction::new(event, |_| Some(OrderHint::ASSIGNMENT)).available_if(|g| g.has_board_target())
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "bling",
        &Definition {
            storage: Some(crate::selection::Storage::RUNNER),
            modifiers: &[Modifier::Memory(1), Modifier::HeldAsHand],
            triggers: &[
                when(Event::ZeroCreditInstall, |_| {
                    Decision::runner_offer(
                        crate::ability::Text::Source("Host the top stack card on {0}?"),
                        crate::behavior::Branch::steps(
                            crate::behavior::Label::Answer,
                            &[Effect::Runner(RunnerEffect::HostStack { count: 1 })],
                        ),
                    )
                }),
                on(Event::DiscardEnded, Effect::TrashHosted),
            ],
            reactions: &[
                Reaction::new(Event::ZeroCreditInstall, |_| Some(OrderHint::CHOICE))
                    .available_if(|g| g.has_stack()),
                Reaction::optional(Event::DiscardEnded, |g| g.held_count() > 0),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "detente",
        &Definition {
            storage: Some(crate::selection::Storage::CORP),
            modifiers: &[Modifier::Memory(1)],
            turn_limits: &[crate::limits::TurnLimit::new(
                "HQ capture",
                crate::limits::Usage::SuccessfulServer("hq"),
            )],
            triggers: &[when(Event::FirstHqSuccess, |_| {
                Decision::runner_offer(
                    crate::ability::Text::Source("Host a random HQ card faceup on {0}?"),
                    crate::behavior::Branch::steps(
                        crate::behavior::Label::Answer,
                        &[Effect::HostRandomHq],
                    ),
                )
            })],
            reactions: &[Reaction::optional(Event::FirstHqSuccess, |g| {
                g.hq_size() > 0
            })],
            abilities: &[
                action(Cost::Click(1), &[Effect::ReturnHeldHq(2)], |_| Offer {
                    badge: Badge::Verb(Key("Return")),
                    cost: Some(Number("Return {0} hosted cards to HQ", 2)),
                    ..Offer::new(Key("Runner may access 1 random card from HQ"))
                })
                .requires(Requirement::HeldCards(2))
                .usable_by(crate::ability::Activator::Either),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "madani",
        &Definition {
            storage: Some(crate::selection::Storage {
                choices: &[crate::selection::StorageChoice {
                    purpose: crate::selection::PickPurpose::Host,
                    hint: Some(Key(
                        "They stay inactive. Once per turn you can pay to install one.",
                    )),
                    repeat: Some(Key("Host another program?")),
                    ..crate::selection::StorageChoice::host(crate::ability::Text::Source(
                        "Host programs on {0}",
                    ))
                }],
                install: Some(crate::selection::StorageInstall {
                    prompt: Key("Install one this turn"),
                    mark_used: false,
                    discount: |_| 0,
                }),
                ..crate::selection::Storage::PROGRAMS
            }),
            turn_limits: &[crate::limits::TurnLimit::new(
                "Hosted install",
                crate::limits::Usage::Source,
            )],
            abilities: &[
                click(
                    &[Effect::RunnerPile(crate::selection::RunnerPile::Storage(
                        crate::selection::StorageStep::Host,
                    ))],
                    |_| Offer {
                        label: Label::Custom(Key("Spend 1 click to host programs from your grip")),
                        cue: Some("host"),
                        badge: Badge::Verb(Key("Host")),
                        detail: Some(Key(
                            "Choose any number from your grip. They stay uninstalled.",
                        )),
                        ..Offer::new(Key("Host programs faceup"))
                    },
                )
                .requires(Requirement::GripProgram)
                .mode("host", 0)
                .identified(0),
                action(
                    Cost::Pay(0),
                    &[Effect::Runner(RunnerEffect::InstallHeld)],
                    |_| Offer {
                        cue: Some("install"),
                        badge: Badge::Hidden,
                        cost: Some(Key("install cost")),
                        detail: Some(Key("Once per turn")),
                        ..Offer::new(Key("Install a hosted card"))
                    },
                )
                .requires(Requirement::InstallHeld { affordable: true })
                .once()
                .mode("install", 1)
                .keep_pass(crate::ability::PassCoverage::HostedInstall)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "gamedragon_pro",
        &Definition {
            reactions: &[
                host_assignment(Event::Installed),
                host_assignment(Event::TurnStarted),
            ],
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Runner,
                timing: crate::selection::BoardTiming::Any,
                filter: |p| {
                    p.faceup
                        && p.print
                            .is_some_and(|id| id.card().has_subtype("icebreaker"))
                },
                action: crate::selection::BoardAction::RehostNonAi { optional: true },
                prompt: "Give a non-AI icebreaker +1 strength and keep its boosts for the run?",
                unavailable: "No eligible card",
            }),
            modifiers: &[Modifier::HostRetainsBoost],
            modify_strength: Some(|p| i16::from(p.host)),
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::BoardTarget)),
                crate::Trigger::question_effect(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::BoardTarget),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "maglectric_rapid_748_mod",
        &Definition {
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Corp,
                filter: |p| p.rezzed,
                action: crate::selection::BoardAction::Derez,
                timing: crate::selection::BoardTiming::Any,
                prompt: "Derez a Corp card",
                unavailable: "No rezzed cards.",
            }),
            triggers: &[when(Event::SuccessfulHq, |_| {
                Decision::runner_offer(
                    Key("Trash this hardware to derez a Corp card?"),
                    crate::behavior::Branch::trash_to(
                        crate::behavior::Label::Answer,
                        Effect::Runner(RunnerEffect::BoardTarget),
                    ),
                )
            })],
            ..Definition::EMPTY
        },
    ),
];
