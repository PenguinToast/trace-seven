use crate::behavior::{Branch, Choice, Decision, Label, Prompt, when};
use crate::eligibility::Timing;
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const SWAP_DISCOUNT: i16 = 3;
pub(crate) const CARDS: crate::Definitions = &[
    (
        "swift",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            turn_limits: &[TurnLimit::new("Click refund", Usage::RunEventPlayed)],
            reactions: &[Reaction::fixed(Event::FirstRunEventPlayed)],
            triggers: &[on(Event::FirstRunEventPlayed, Effect::GainClicks(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "simulchip",
        &Definition {
            timing: Timing {
                smart_stop: Some(|w| w.runner.heap_install_window(w.name)),
                ..Timing::DEFAULT
            },
            heap_install: Some(&crate::ability::HeapInstall {
                discount: SWAP_DISCOUNT,
                prompt: "Install from your heap for 3₡ less",
                trade_hint: Some(
                    "Then install a program from your heap for 3₡ less. You can pick the one you just trashed.",
                ),
            }),
            abilities: &[action(
                Cost::TrashAndPay(0),
                &[Effect::Runner(RunnerEffect::InstallProgramFromHeap)],
                |_| Offer {
                    badge: Badge::Verb(Key("Install")),
                    cue: Some("install"),
                    ..Offer::new(Number(
                        "Install a program from your heap for {0}₡ less",
                        SWAP_DISCOUNT as i32,
                    ))
                },
            )
            .requires(Requirement::ProgramTrade)],
            ..Definition::EMPTY
        },
    ),
    (
        "demolisher",
        &Definition {
            turn_limits: &[TurnLimit::new(
                "Trash refund",
                Usage::CorpCardTrashedByRunner,
            )],
            modifiers: &[Modifier::Memory(1)],
            bonuses: crate::bonuses::Bonuses::continuous(|_| crate::bonuses::Changes {
                trash_cost: -1,
                ..Default::default()
            }),
            reactions: &[Reaction::fixed(Event::FirstCorpCardTrashedByRunner)],
            triggers: &[on(Event::FirstCorpCardTrashedByRunner, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "aniccam",
        &Definition {
            turn_limits: &[TurnLimit::new("Draw on event trash", Usage::EventTrashed)],
            modifiers: &[Modifier::Memory(1)],
            reactions: &[Reaction::new(Event::FirstEventTrashed, |g| {
                OrderHint::draw(g, Side::Runner, 1)
            })],
            triggers: &[on(Event::FirstEventTrashed, Effect::Draw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "supercorridor",
        &Definition {
            modifiers: &[Modifier::Memory(2), Modifier::MaxHand(1)],
            reactions: &[Reaction::optional(Event::DiscardEnded, |g| {
                g.corp_credits() == g.runner_credits()
            })
            .quoted(|_| {
                crate::reactions::Quote::text("Gain 2 credits if your credit pools match?")
            })],
            triggers: &[when(Event::DiscardEnded, |ctx| {
                if ctx.stats.corp_credits != ctx.stats.runner_credits {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Gain 2 credits?")),
                    yes: Branch::new(Label::Preview("Gain 2 credits"), |g| {
                        g.gain(Side::Runner, 2)
                    }),
                    no: Branch::new(Label::Preview("Decline"), |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "buffer_drive",
        &Definition {
            timing: Timing {
                smart_stop: Some(|w| {
                    ((w.name == "start-window" && w.active == Side::Runner)
                        || w.name == "approach-server")
                        && w.runner.stack_read(w.name)
                }),
                ..Timing::DEFAULT
            },
            turn_limits: &[TurnLimit::new(
                "Return to stack bottom",
                Usage::GripOrStackTrash,
            )],
            observes: |change, _| change == Change::Trash,
            modifiers: &[Modifier::RecycleTrashed],
            triggers: &[on(
                Event::FirstGripOrStackTrash,
                Effect::Runner(RunnerEffect::Response(Response::Recycle)),
            )],
            abilities: &[action(
                Cost::RemoveSelf,
                &[Effect::Runner(RunnerEffect::TopFromHeap)],
                |_| Offer {
                    cost: Some(Source("Remove {0} from the game")),
                    cue: Some("remove"),
                    badge: Badge::Verb(Key("To stack")),
                    ..Offer::new(Key("Put a heap card on top of your stack"))
                },
            )
            .requires(Requirement::Heap)],
            ..Definition::EMPTY
        },
    ),
    (
        "mu_safecracker",
        &Definition {
            modifiers: &[Modifier::PayForCentralAccess { hq: 1, rd: 2 }],
            ..Definition::EMPTY
        },
    ),
];
