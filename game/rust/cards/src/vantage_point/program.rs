use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "baker",
    &Definition {
        abilities: &[click(&[ARCHIVES]).once()],
        modifiers: &[Modifier::RedirectArchivesWithStealth(1)],
        ..Definition::EMPTY
    },
)];

const ARCHIVES: Effect = Effect::StartRun(Run {
    target: Target::Archives,
    ..Run::ANY
});
