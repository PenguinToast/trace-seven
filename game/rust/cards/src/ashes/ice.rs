use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "afshar",
        &Definition {
            modifiers: &[Modifier::LimitHqBreaks(1)],
            ice: Some(ice(&[Subroutine::LoseCredits(2), Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "sandstone",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::AddVirus(1))],
            modifiers: &[Modifier::LoseStrengthPerVirus],
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "tyr",
        &Definition {
            modifiers: &[Modifier::NextClickOnClickBreak(1)],
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[
                    Subroutine::CoreDamage(2),
                    Subroutine::TrashInstalledRunnerAndGain(3),
                    Subroutine::EndRun,
                ])
            }),
            ..Definition::EMPTY
        },
    ),
];
