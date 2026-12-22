use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "buffer_drive",
        &Definition {
            paid: Some(|_, g| g.has_heap()),
            modifiers: &[Modifier::RecycleTrashed],
            triggers: &[on(
                Event::FirstGripOrStackTrash,
                Effect::Runner(RunnerEffect::Response(Response::Recycle)),
            )],
            abilities: &[action(
                Cost::RemoveSelf,
                &[Effect::Runner(RunnerEffect::TopFromHeap)],
            )],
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
