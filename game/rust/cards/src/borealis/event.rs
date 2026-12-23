use super::CORE_COST;
use crate::behavior::{Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "spark_of_inspiration",
        &Definition {
            play: &[Effect::Runner(crate::RunnerEffect::ReserveToProgram(10))],
            ..Definition::EMPTY
        },
    ),
    (
        "deep_dive",
        &Definition {
            requires: &[Condition::AllCentrals],
            play: &[Effect::Aside(crate::selection::Aside::FromTop(8))],
            ..Definition::EMPTY
        },
    ),
    (
        "concerto",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let credits = g
                        .reveal_stack_to_grip()?
                        .and_then(|print| print.card().cost)
                        .unwrap_or(0);
                    g.queue(&[
                        Effect::Load(credits),
                        Effect::StartRun(Run {
                            credits,
                            ..Run::ANY
                        }),
                    ])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "katorga_breakout",
        &Definition {
            reactions: &[Reaction::new(Event::SuccessfulRun, |g| {
                g.heap_empty().then_some(OrderHint::FIXED)
            })],
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[on(
                Event::SuccessfulRun,
                Effect::RunnerPile(crate::selection::RunnerPile::RecoverOne),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "raindrops_cut_stone",
        &Definition {
            reactions: &[Reaction::new(Event::OwnRunEnded, |g| {
                (g.power() == 0).then_some(OrderHint::FIXED)
            })],
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[
                on(
                    Event::OwnSubroutineResolved,
                    Effect::Runner(crate::RunnerEffect::Power(1)),
                ),
                on(Event::OwnRunEnded, Effect::DrawPerPower),
                on(Event::OwnRunEnded, Effect::Gain(3)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "carpe_diem",
        &Definition {
            ai: &[Hint::credits(4)],
            play: &[
                Effect::Runner(RunnerEffect::IdentifyMark),
                Effect::Gain(4),
                Effect::Runner(RunnerEffect::OptionalRunMark),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "chastushka",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            modifiers: &[Modifier::ReplaceSabotage(4)],
            ..Definition::EMPTY
        },
    ),
    (
        "finality",
        &Definition {
            run_notes: crate::RunNotes {
                commitment: Some(CORE_COST.label),
                ..crate::RunNotes::STANDARD
            },
            pay_requires: &[Condition::DamageCostAllowed],
            pay_extra: CORE_COST.effects,
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                extra_access: AccessCount::Extra(3),
                ..Run::ANY
            })],
            reactions: &[Reaction::fixed(Event::OwnTargetSuccessful)],
            triggers: &[on(
                Event::OwnTargetSuccessful,
                Effect::Runner(RunnerEffect::GrantRunAccess),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "into_the_depths",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            reactions: &[Reaction::when(Event::SuccessfulRun, |g| g.ice_passed() > 0)],
            modes: Some(&INTO_THE_DEPTHS),
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[on(
                Event::SuccessfulRun,
                Effect::Runner(RunnerEffect::ChooseModes),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "pinhole_threading",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run::ANY)],
            modifiers: &[Modifier::OtherRootAccess],
            ..Definition::EMPTY
        },
    ),
    (
        "reprise",
        &Definition {
            requires: &[Condition::StoleThisTurn],
            play: &[
                Effect::Runner(RunnerEffect::ReturnCorpCard),
                Effect::Runner(RunnerEffect::OptionalRun(crate::Target::Any)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "rigging_up",
        &Definition {
            play: &[Effect::Runner(RunnerEffect::InstallEquipment {
                discount: 3,
                charge: true,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "running_hot",
        &Definition {
            pay_requires: &[Condition::DamageCostAllowed],
            pay_extra: CORE_COST.effects,
            play: &[Effect::GainClicks(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "steelskin_scarring",
        &Definition {
            modifiers: &[crate::Modifier::GripTrashReward { gain: 0, draw: 2 }],
            play: &[Effect::Draw(3)],
            triggers: &[on(
                Event::GripOrDeckTrash,
                Effect::Runner(RunnerEffect::OptionalTrashDraw(2)),
            )],
            ..Definition::EMPTY
        },
    ),
];

const INTO_THE_DEPTHS: crate::modes::Menu = {
    use crate::modes::{Count, Label::*, Menu, OptionText, Reward, Terms};
    const CREDITS: i16 = 4;
    Menu {
        count: Count::IcePassed {
            one: "Passed 1 ice. Choose one effect.",
            many: "Passed {0} ice. Choose the first effect.",
        },
        choices: &[
            OptionText::new(
                "gain-4-credits",
                Reward::Gain(CREDITS),
                Number("Gain {0}₡", CREDITS),
            )
            .terms(Terms {
                effect: None,
                detail: None,
                cue: None,
            }),
            OptionText::new(
                "install-a-program-from-the-stack",
                Reward::Program,
                Text("Install a program from the stack"),
            )
            .terms(Terms {
                effect: None,
                detail: Some("Pay the program’s install cost."),
                cue: Some("install"),
            })
            .warn("Shuffle only"),
            OptionText::new(
                "charge-an-installed-card",
                Reward::Charge,
                Text("Charge · add 1 power counter"),
            )
            .terms(Terms {
                effect: Some("Charge an installed card"),
                detail: Some("Add 1 power counter"),
                cue: None,
            })
            .warn("No card to charge"),
        ],
    }
};
