use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "barry_baz_wong_tri_maf_veteran",
    &Definition {
        triggers: &[on(
            Event::IceRezzed,
            Effect::Runner(RunnerEffect::InstallHardwareOrResource),
        )],
        ..Definition::EMPTY
    },
)];
