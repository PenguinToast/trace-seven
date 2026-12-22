use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "clean_getaway",
        &Definition {
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(6))],
            ..Definition::EMPTY
        },
    ),
    (
        "maintenance_access",
        &Definition {
            play: &[ARCHIVES],
            modifiers: &[Modifier::RedirectArchivesToHq],
            ..Definition::EMPTY
        },
    ),
];

const ARCHIVES: Effect = Effect::StartRun(Run {
    target: Target::Archives,
    ..Run::ANY
});
