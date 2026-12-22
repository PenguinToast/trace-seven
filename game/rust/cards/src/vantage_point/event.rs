use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "tailgate",
    &Definition {
        play: &[Effect::StartRun(Run {
            target: Target::Hq,
            extra_access: AccessCount::Extra(2),
            ..Run::ANY
        })],
        modifiers: &[Modifier::HqIceDiscount(1)],
        ..Definition::EMPTY
    },
)];
