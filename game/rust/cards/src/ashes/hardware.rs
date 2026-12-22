use crate::eligibility::Timing;
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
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
