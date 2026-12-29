use crate::behavior::{Branch, Choice, Decision, Label, Prompt, RevealBy, when};
use crate::eligibility::Timing;
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const CHARM_REDUCTION: i16 = 6;
const MASTERWORK_DRAW: u8 = 1;
const SWAP_DISCOUNT: i16 = 3;
const MATCHING_POOLS: &str = "Gain 2 credits if your credit pools match?";
pub(crate) const CARDS: crate::Definitions = &[
    (
        "gachapon",
        &Definition {
            timing:Timing{smart_stop:Some(|w|w.runner.hidden_install_window(w.paid)),..Timing::DEFAULT},
                        abilities:&[action(Cost::TrashAndPay(0),&[
                            Effect::Runner(RunnerEffect::ReserveTop{count:6,discount:2,keep:3})
                        ],|_|Offer{
                            cue:Some("install"),badge:Badge::Verb(Key("See top 6")),
                            detail:Some(crate::ability::Text::Numbers(
                                "You may install 1 program or virtual resource for {0}₡ less. Shuffle {1} back. Remove the rest from the game.",2,3)),
                            ..Offer::new(Number("Set aside the top {0} stack cards faceup",6))
                        }).requires(Requirement::Stack).keep_pass(crate::ability::PassCoverage::TopInstall)],
            ..Definition::EMPTY
        },
    ),
    (
        "flip_switch",
        &Definition {
            timing:Timing {
                smart_stop:Some(|w| match w.mode {
                    Some("remove-tag")=>w.remove_tag(),
                    _=>match w.paid{
                        PaidWindow::ApproachIce=>w.runner.encounter_effect(),
                        PaidWindow::ApproachServer=>w.runner.revealed_run_threat(),
                        _=>false,
                    },
                }),
                on_pass:Some(|w|w.pass_removal()),
                ..Timing::DEFAULT
            },
            abilities:&[
                action(Cost::TrashAndPay(0), &[Effect::Runner(RunnerEffect::JackOut)], |_| Offer {
                    cue:Some("return"),
                    cost:Some(Key("Trash this card")),
                    badge:Badge::Hidden,
                    ..Offer::new(Key("Jack out"))
                }).requires(Requirement::OwnRun).mode("jack-out",0).identified(0),
                action(Cost::TrashAndPay(0), &[Effect::RemoveTags(1)], |_| Offer {
                    cue:Some("tag"),
                    cost:Some(Key("Trash this card")),
                    badge:Badge::Hidden,
                    ..Offer::new(Number("Remove {0} tag",1))
                }).requires(Requirement::OwnTagged).mode("remove-tag",1).identified(1),
            ],
            reactions:&[Reaction::when(Event::BeforeTrace, |g|g.own_turn() && g.pending_trace()>0 && g.first_active_copy())],
            triggers:&[on(Event::BeforeTrace,Effect::Interrupt(crate::selection::Interrupt::TrashToReduce))],
            ..Definition::EMPTY
        },
    ),
    (
        "lucky_charm",
        &Definition {
            reactions:&[Reaction {
                quote:Some(|_|crate::reactions::Quote::text("May remove from the game to continue.")),
                ..Reaction::when(Event::WouldEndRun,|g|g.successful_hq())
            }],
            triggers:&[on(Event::WouldEndRun,Effect::Interrupt(crate::selection::Interrupt::RemoveToContinue))],
            ..Definition::EMPTY
        },
    ),
    (
        "prognostic_q_loop",
        &Definition {
            turn_limits:&[
                TurnLimit::new("Stack preview",Usage::RunStarted),
                TurnLimit::new("Reveal and install",Usage::Source)
            ],
            timing:Timing{smart_stop:Some(|w|w.runner.hidden_install_window(w.paid)),..Timing::DEFAULT},
            reactions:&[Reaction::optional(Event::FirstRunStarted,|g|g.has_stack())],
            triggers:&[when(Event::FirstRunStarted,|g| if !g.available {
                Decision::Done
            } else { Decision::runner_confirm(
                Key("Privately look at the top 2 cards of your stack?"),
                |g|g.queue(&[Effect::LookTop{pile:Side::Runner,count:2,public_count:false,revealed:true}])
            ) }),
            when(Event::Activated, |_| {
                Decision::Apply(|g| {
                    use trace7_catalog::Kind::{Hardware, Program};
                    if let Some((uid, print)) = g.reveal_top(Side::Runner, RevealBy::Controller)
                        && matches!(print.card().kind, Hardware | Program)
                    {
                        g.queue(&[Effect::InstallRevealedTop(uid)])?;
                    }
                    Ok(())
                })
            })],
            abilities:&[action(Cost::Pay(1),&[Effect::Resolve(Event::Activated)],|_|Offer{
                badge:Badge::Verb(Key("Reveal 1₡")),
                cost:Some(Number("Pay {0}₡",1)),quote_credits:false,
                detail:Some(Key("If it’s a program or hardware, you may pay to install it.")),
                ..Offer::new(Key("Reveal the top card of your stack"))
            }).requires(Requirement::Stack).once()
                .keep_pass(crate::ability::PassCoverage::TopInstall)],
            ..Definition::EMPTY
        },
    ),
    (
        "masterwork_v37",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            turn_limits: &[TurnLimit::new("Draw on hardware install", Usage::HardwareInstall)],
            reactions: &[Reaction::new(Event::RunStarted, |g| {
                (g.grip_size() == 0).then_some(OrderHint::FIXED)
            })],
            triggers: &[
                crate::Trigger::ordered(
                    &Reaction::new(Event::FirstHardwareInstalled, |g| {
                        OrderHint::draw(g, Side::Runner, MASTERWORK_DRAW)
                    }),
                    Effect::Draw(MASTERWORK_DRAW),
                ),
                on(Event::RunStarted, Effect::Runner(RunnerEffect::DiscountInstall { review_target:false,
                    cards: crate::selection::GripInstall::Hardware,
                    amount: -1,
                })),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "devil_charm",
        &Definition {
            ai: &[crate::ai::Hint::RemoveToWeaken(CHARM_REDUCTION)],
            triggers: &[when(Event::EncounteredIce, |_| Decision::Choose(Choice {
                side: Side::Runner,
                prompt: Prompt::Message(Source("Remove {0} to reduce ice strength by 6 this run?")),
                yes: Branch::new(Label::Answer, |g| {
                    g.remove_from_game(crate::Removal::Cleanup)?;
                    g.change_ice_strength(-CHARM_REDUCTION)
                }),
                no: Branch::new(Label::Answer, |_| Ok(())),
            }))],
            ..Definition::EMPTY
        },
    ),
    ("keiko", &Definition {
        modifiers: &[Modifier::Memory(2),Modifier::CompanionReward],
        turn_limits: &[TurnLimit::new("Companion credit", Usage::Companion)],
        reactions: &[Reaction::fixed(Event::FirstCompanion).only_if(|g| !g.used())],
        triggers: &[when(Event::FirstCompanion, |_| {
            Decision::Apply(|g| {
                g.gain(Side::Runner, 1)?;
                g.mark_used()
            })
        })],
        ..Definition::EMPTY
    }),
    ("boomerang",&Definition{
        warning:Some(Warning::NoIceToMark),
        reactions: &[Reaction::new(Event::Installed, |g| {
            Some(if g.has_unrezzed_ice() || g.rezzed_ice_count() > 0 {
                OrderHint::ASSIGNMENT
            } else {
                OrderHint::FIXED
            })
        })],
        triggers:&[
            on(Event::Installed,Effect::Runner(RunnerEffect::MarkIce)),
            on(Event::SuccessfulRunAfterActivation,Effect::Runner(RunnerEffect::ShuffleCopy)),
        ],
        abilities:&[encounter(Cost::TrashAndPay(0),Encounter::Break{count:2,host_only:false,repeatable:false},|_|Offer{
            label:crate::ability::Label::Custom(Source("Trash {0} to break up to 2 subroutines")),
            badge:Badge::Verb(Key("Trash")),
            detail:Some(Key("If this run succeeds, you may shuffle a copy from your heap into your stack when it ends.")),
            ..Offer::new(Number("Break up to {0} subroutines",2))
        }).requires(Requirement::MarkedIce("Trash to break up to 2 subroutines on this ice."))],
        ..Definition::EMPTY
    }),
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
                smart_stop: Some(|w| {
                    w.runner.heap_install_window(w.paid, w.new_runner_install_at_end())
                }),
                ..Timing::DEFAULT
            },
            heap_install: Some(&crate::ability::HeapInstall {
                accepts: |id| id.card().kind==trace7_catalog::Kind::Program,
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
            .requires(Requirement::ProgramTrade)
            .keep_pass(crate::ability::PassCoverage::ProgramTrade)],
            ..Definition::EMPTY
        },
    ),
    (
        "demolisher",
        &Definition {
            ai: &[crate::ai::Hint::TrashPayoff],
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
            .quoted(|_| crate::reactions::Quote::text(MATCHING_POOLS))],
            triggers: &[crate::Trigger::optional_preview(
                Event::DiscardEnded,
                crate::TurnQuestion::EqualCreditsReward(2),
                Some(MATCHING_POOLS),
                || Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Gain 2 credits?")),
                    yes: Branch::steps(Label::Preview(Key("Gain 2 credits")), &[Effect::Gain(2)]),
                    no: Branch::steps(Label::Preview(Key("Decline")), &[]),
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "buffer_drive",
        &Definition {
            timing: Timing {
                smart_stop: Some(|w| {
                    ((w.paid == PaidWindow::Start && w.active == Side::Runner)
                        || w.paid == PaidWindow::ApproachServer)
                        && w.runner.stack_read(w.paid)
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
