use crate::behavior::{Context, Damage, Decision, paid_trigger, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "cerebral_overwriter",
    &Definition {
        advanceable: true,
        triggers: &[when(Event::AccessedInstalled, overwriter)],
        ..Definition::EMPTY
    },
)];

fn overwriter(source: &Context) -> Decision {
    if source.advancement == 0 && source.skip_ineffective {
        return Decision::Done;
    }
    paid_trigger(Side::Corp, 3, |game| {
        game.damage(game.context().advancement, Damage::Core)
    })
}
