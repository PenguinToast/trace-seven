use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "vulture_fund",
    &Definition {
        play: &[Effect::Gain(14), Effect::BadPublicity(1)],
        ..Definition::EMPTY
    },
)];
