use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;
use crate::{Central, Redirect, RedirectOption};

pub(crate) const CARDS: crate::Definitions = &[
    (
        "stowaway",
        &Definition {
            modifiers: &[Modifier::HostIce],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(2))],
            reactions: &[Reaction::when(Event::SuccessfulRun, |g| {
                g.host_protects_attacked()
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "corsair",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 0, 0)),
            modifiers: &[Modifier::StealthPump(-3)],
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
                redirect: Some(&Redirect::Optional {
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
