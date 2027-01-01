use crate::behavior::{Branch, Choice, Decision, Immediate, Label as Answer, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "cataloguer",
        &Definition {
            order_rule: Some(&crate::orders::Rule::DeferredOrder),
            triggers:&[
                            crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(2))),
                            on(Event::Emptied,Effect::TrashSelf),
                        ],
                        alternative_breach:Some(crate::AlternativeBreach::OrderTop{power:1, count:4}),
                        abilities:&[action(Cost::ClickPower(1), &[Effect::Breach{server:crate::Central::Rd,skip_root:false}], |_|Offer {
                            detail:Some(Key("Trashed after the last power counter")),
                            quick:Some(Quick::Spend),
                            ..Offer::new(Key("Breach R&D"))
                        }).requires(Requirement::SuccessfulRd)],
            ..Definition::EMPTY
        },
    ),
    (
        "capybara",
        &Definition {
            triggers: &[when(Event::BypassedRezzedIce,|g| {
                let Some((ice,id))=g.encountered else{return Decision::Done};
                Decision::Choose(Choice {
                    side:Side::Runner,
                    prompt: Prompt::CardAndSource("Remove {1} from the game to derez {0}?",id),
                    yes: Branch::resolved_steps(Answer::Answer,[
                        Effect::RemoveFromRig,
                        Effect::DerezTarget(ice),
                    ]),
                    no: Branch::pass(Answer::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hermes",
        &Definition {
            reactions: &[
                Reaction::board_target(Event::Scored),
                Reaction::board_target(Event::Stolen),
            ],
            board_target: Some(&crate::selection::BoardTarget {
                side: Side::Corp,
                filter: |p| !p.rezzed && !p.faceup,
                action: crate::selection::BoardAction::ReturnToHq,
                timing: crate::selection::BoardTiming::Any,
                prompt: "Add an unrezzed card to HQ",
                unavailable: "No eligible installed card",
            }),
            modifiers: &[Modifier::Memory(1)],
            triggers: &[
                on(Event::Scored,Effect::Runner(RunnerEffect::BoardTarget)),
                on(Event::Stolen,Effect::Runner(RunnerEffect::BoardTarget)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "solidarity_badge",
        &Definition {
            ai: &[crate::ai::Hint::TrashPayoff, crate::ai::Hint::ClearTagAtStart],
            timing: crate::eligibility::Timing {
                reads_stack: Some(|w| w.paid == PaidWindow::Start && w.active == Side::Runner && w.power > 0),
                ..crate::eligibility::Timing::DEFAULT
            },
            turn_limits: &[crate::limits::TurnLimit::new("Power gain", crate::limits::Usage::CorpCardTrashedByRunner)],
            rewards: Some(crate::selection::Rewards {
                prompt: Some("Spend 1 power counter?"),
                options: &[
                    crate::selection::Reward::decline(Some("decline")),
                    crate::selection::Reward::power(crate::modes::Key::Draw, "draw", Key("Draw 1"), Effect::Draw(1)),
                    crate::selection::Reward::power(crate::modes::Key::RemoveTags, "untag", Key("Remove 1 tag"), Effect::RemoveTags(1)).if_tagged(),
                ],
            }),
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.power() > 0)],
            triggers: &[
                crate::Trigger::ordered(
                    &Reaction::fixed(Event::FirstCorpCardTrashedByRunner),
                    Effect::Runner(RunnerEffect::Power(1)),
                ),
                crate::Trigger::question_effect(Event::TurnStarted, Effect::Runner(RunnerEffect::Reward)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_wizards_chest",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| w.runner.hidden_install_window(w.paid)),
                ..crate::eligibility::Timing::DEFAULT
            },
            abilities: &[action(Cost::TrashAndPay(0), &[Effect::Runner(RunnerEffect::SetAsideInstall(2))], |_| Offer {
                label: Label::Custom(Key("Find card")),
                cue: Some("install"),
                detail: Some(Number("Set aside stack cards faceup until {0} match. You may install 1 of them for free. Shuffle the rest back.", 2)),
                ..Offer::new(Key("Choose hardware, program or resource"))
            }).requires(Requirement::AllCentrals)],
            ..Definition::EMPTY
        },
    ),
    (
        "jeitinho",
        &Definition {
            reactions: &[
                Reaction::when(Event::DiscardEnded, |g| g.all_centrals()),
                Reaction::when(Event::BypassFromHeap, |g| g.threat() >= 3)
                    .available_if(|g| g.can_install_from_heap()),
            ],
            triggers: &[
                on(Event::BypassFromHeap, Effect::Runner(RunnerEffect::OfferHeapInstall)),
                crate::Trigger::preview(Event::DiscardEnded, crate::TurnQuestion::ScoreAsAssassination, |_| Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Source("Score {0} as an assassination agenda?")),
                    yes: Branch::immediate(Answer::Answer, Immediate::Together(&[
                        Immediate::Impact(crate::combat::Impact::AddToScore(Side::Runner, 0)),
                        Immediate::ScoredVictory {
                            side: Side::Runner,
                            count: 3,
                            matches: |id| id.name() == "jeitinho" || id.card().has_subtype("assassination"),
                            reason: "jeitinho",
                        },
                    ])),
                    no: Branch::pass(Answer::Answer),
                })),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "airbladex_jsrf_ed",
        &Definition {
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(3))),
                on(
                    Event::BeforeEncounterAbility,
                    Effect::PreventEncounter(crate::prevention::DepletePower(1)),
                ),
            ],
            reactions: &[
                Reaction::when(Event::BeforeEncounterAbility, |g| g.power() > 0),
            ],
            prevention: Some(|f| {
                (f.kind == crate::behavior::Damage::Net && f.during_run && f.power > 0)
                    .then(|| crate::prevention::Offer::depleting_power(f.power))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "alarm_clock",
        &Definition {
            reactions: &[Reaction::optional(Event::TurnStarted, |g| {
                g.can_offer_run(Target::Hq)
            })],
            run_notes: crate::RunNotes {
                bypasses: &[crate::BypassLimit {
                    label: "First ice bypass",
                    threat: 0,
                    click_prompt: Some((2, "Spend 2 clicks to bypass {0}?")),
                }],
                ..crate::RunNotes::CHOOSE
            },
            triggers: &[crate::Trigger::question_effect(Event::TurnStarted, Effect::Runner(RunnerEffect::OptionalRun(Target::Hq)))],
            ..Definition::EMPTY
        },
    ),
    (
        "amanuensis",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ai: &[Hint::ExtraDraw],
            reactions: &[
                Reaction::fixed(Event::DiscardEnded).only_if(|g| g.removable_tags() > 0),
                Reaction::new(Event::RunnerRemovedTag, |_| Some(OrderHint::CHOICE))
                    .only_if(|g| g.power() > 0),
            ],
            triggers: &[
                on(Event::DiscardEnded, Effect::Runner(RunnerEffect::Power(1))),
                when(Event::RunnerRemovedTag, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(crate::ability::Text::Numbers(
                            "Remove {0} power counter to draw {1}?",
                            1,
                            2,
                        )),
                        yes: Branch::steps(Answer::Answer, &[Effect::Draw(2)]).spending_power(1),
                        no: Branch::steps(Answer::Answer, &[]),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "lilypad",
        &Definition {
            ai: &[Hint::ExtraDraw],
            turn_limits: &[TurnLimit::new(
                "Draw on program install",
                Usage::ProgramInstall,
            )],
            modifiers: &[Modifier::Memory(2)],
            reactions: &[Reaction::new(Event::FirstProgramInstalled, |_| {
                Some(OrderHint::CHOICE)
            })],
            triggers: &[on(Event::FirstProgramInstalled, Effect::OptionalDraw(1))],
            ..Definition::EMPTY
        },
    ),
];
