use crate::behavior::Damage;
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "djupstad_grid",
    &Definition {
        triggers: &[on(Event::ScoredFromServer, Effect::Damage(Damage::Core, 1))],
        ..Definition::EMPTY
    },
)];
