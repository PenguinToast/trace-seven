use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "diesel",
        &Definition {
            play: &[Effect::Draw(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "dirty_laundry",
        &Definition {
            play: &[Effect::StartRun(Run {
                gain_after_success: 5,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "easy_mark",
        &Definition {
            ai: &[Hint::credits(3)],
            play: &[Effect::Gain(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "lucky_find",
        &Definition {
            ai: &[Hint::credits(9)],
            play: &[Effect::Gain(9)],
            ..Definition::EMPTY
        },
    ),
    (
        "quality_time",
        &Definition {
            play: &[Effect::Draw(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "the_makers_eye",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                extra_access: AccessCount::Extra(2),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
];
