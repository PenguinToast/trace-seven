use crate::behavior::{Branch, Choice, Decision, Label as Answer, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "the_wizards_chest",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| w.runner.hidden_install_window(w.name)),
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
                when(Event::DiscardEnded, |_| Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Source("Score {0} as an assassination agenda?")),
                    yes: Branch::new(Answer::Answer, |g| {
                        g.add_to_score(Side::Runner, 0)?;
                        g.scored_victory(Side::Runner, 3, |id| {
                            id.name() == "jeitinho" || id.card().has_subtype("assassination")
                        }, "jeitinho");
                        Ok(())
                    }),
                    no: Branch::new(Answer::Answer, |_| Ok(())),
                })),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "airbladex_jsrf_ed",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(Event::BeforeEncounterAbility, Effect::PreventEncounter(1)),
            ],
            reactions: &[
                Reaction::fixed(Event::Installed),
                Reaction::when(Event::BeforeEncounterAbility, |g| g.power() > 0),
            ],
            prevention: Some(|f| {
                (f.kind == crate::behavior::Damage::Net && f.during_run && f.power > 0)
                    .then(|| crate::prevention::Offer::amount(f.power as usize, crate::prevention::Cost::Power))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "alarm_clock",
        &Definition {
            run_notes: crate::RunNotes {
                bypasses: &[crate::BypassLimit {
                    label: "First ice bypass",
                    threat: 0,
                    click_prompt: Some((2, "Spend 2 clicks to bypass {0}?")),
                }],
                ..crate::RunNotes::CHOOSE
            },
            triggers: &[on(Event::TurnStarted, Effect::Runner(RunnerEffect::OptionalRun(Target::Hq)))],
            ..Definition::EMPTY
        },
    ),
    (
        "amanuensis",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            ai: &[Hint::ExtraDraw],
            reactions: &[
                Reaction::fixed(Event::DiscardEnded).only_if(|g| g.tagged()),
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
                        yes: Branch::new(Answer::Answer, |g| {
                            g.queue(&[Effect::Runner(RunnerEffect::Power(-1)), Effect::Draw(2)])
                        }),
                        no: Branch::new(Answer::Answer, |_| Ok(())),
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
