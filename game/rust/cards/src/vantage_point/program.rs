use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;
use crate::{Central, Redirect, RedirectOption};

const CORSAIR_REDUCTION: i16 = 3;
const GRIP_CAPACITY: u8 = 4;
const HOLD_DRAW: Effect = Effect::Runner(RunnerEffect::SelectForStorage);

fn host_to_draw(g: &dyn crate::reactions::Facts) -> bool {
    g.held_count() < usize::from(GRIP_CAPACITY) && g.grip_size() > 0
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "read_write_share",
        &Definition {
            storage: Some(crate::selection::Storage {
                faceup: Some(false),
                limit: GRIP_CAPACITY as usize,
                batch: Some(crate::selection::StorageBatch {
                    area: crate::selection::BatchArea::Grip,
                    limit: 1,
                    prompt: Key("Host a card facedown to draw 1"),
                    hint: |_| None,
                    decline: |_| Key("Skip draw"),
                    group: None,
                    focus: true,
                    resolve: |set| {
                        if set.is_empty() {
                            return Ok(());
                        }
                        set.host()?;
                        set.draw(1)
                    },
                }),
                ..crate::selection::Storage::RUNNER
            }),
            triggers: &[
                on(Event::Installed, HOLD_DRAW),
                on(Event::TurnStarted, HOLD_DRAW),
            ],
            reactions: &[
                Reaction::new(Event::Installed, |_| Some(OrderHint::CHOICE))
                    .available_if(host_to_draw),
                Reaction::new(Event::TurnStarted, |_| Some(OrderHint::CHOICE))
                    .available_if(host_to_draw),
            ],
            timing: crate::eligibility::Timing {
                reads_stack: Some(|w| {
                    w.name == "start-window" && w.grip > 0 && w.held < usize::from(GRIP_CAPACITY)
                }),
                smart_stop: Some(|w| match w.name {
                    "start-window" if w.active == Side::Runner => {
                        w.runner.other_stack_read(w.name, Some(w.uid))
                    }
                    "approach-server" if !w.success_blocked => w.runner.stack_read(w.name),
                    _ => false,
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            abilities: &[crate::ability::Ability::shuffle_held(|_| {
                Offer::new(Key("Shuffle hosted cards into the stack"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "lampades",
        &Definition {
            triggers: &[crate::shared::fixed_install(Effect::Runner(
                RunnerEffect::Power(3),
            ))],
            modifiers: &[Modifier::StealthTrashForPower],
            ..Definition::EMPTY
        },
    ),
    (
        "sipa",
        &Definition {
            triggers: &[on(
                Event::FirstBrokenOuterPassed,
                Effect::Runner(RunnerEffect::SwapPassedIce),
            )],
            turn_limits: &[TurnLimit::new("Ice swap", Usage::BrokenOuter)],
            ..Definition::EMPTY
        },
    ),
    (
        "stowaway",
        &Definition {
            modifiers: &[Modifier::HostIce],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(2))],
            reactions: &[
                Reaction::fixed(Event::SuccessfulRun).only_if(|g| g.host_protects_attacked())
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "corsair",
        &Definition {
            timing: crate::eligibility::Timing::ice_removal(&[
                crate::eligibility::IceRemoval::ReducePerStealth {
                    subtype: "barrier",
                    amount: CORSAIR_REDUCTION,
                },
            ]),
            breaker: Some(fixed(Class::Barrier, 1, 1, 0, 0)),
            modifiers: &[Modifier::StealthPump(-CORSAIR_REDUCTION)],
            ..Definition::EMPTY
        },
    ),
    (
        "baker",
        &Definition {
            turn_limits: &[TurnLimit::new("Archives run", Usage::Source)],
            abilities: &[click(&[ARCHIVES], |_| Offer {
                detail: Some(Key(
                    "At Archives, may pay 1 stealth ₡ to switch to HQ or R&D",
                )),
                cue: Some("run"),
                ..Offer::new(Key("Run Archives"))
            })
            .once()],
            run_notes: crate::RunNotes {
                retain_source: true,
                redirect: Some(&Redirect::Optional {
                    only_on_success: false,
                    from: Central::Archives,
                    stealth: 1,
                    prompt: "Pay 1 stealth credit to redirect the run past the ice on HQ or R&D?",
                    choices: &[
                        RedirectOption {
                            destination: Central::Archives,
                            label: "Stay on Archives",
                            mode: "stay",
                        },
                        RedirectOption {
                            destination: Central::Hq,
                            label: "HQ",
                            mode: "hq",
                        },
                        RedirectOption {
                            destination: Central::Rd,
                            label: "R&D",
                            mode: "rd",
                        },
                    ],
                }),
                ..crate::RunNotes::STANDARD
            },
            ..Definition::EMPTY
        },
    ),
];

const ARCHIVES: Effect = Effect::StartRun(Run {
    target: Target::Archives,
    ..Run::ANY
});
