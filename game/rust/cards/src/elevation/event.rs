use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "clean_getaway",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(6))],
            ..Definition::EMPTY
        },
    ),
    (
        "maintenance_access",
        &Definition {
            play: &[ARCHIVES],
            run_notes: crate::RunNotes {
                redirect: Some(&crate::Redirect::Forced {
                    from: crate::Central::Archives,
                    to: crate::Central::Hq,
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
