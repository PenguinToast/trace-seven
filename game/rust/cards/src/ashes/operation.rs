use crate::behavior::{Damage, Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[(
    "complete_image",
    &Definition {
        requires: &[Condition::SuccessfulLastTurn, Condition::RunnerPoints(3)],
        triggers: &[when(Event::Played, |_| Decision::Name {
            hint: Side::Runner,
            then: |game, named| {
                if game.deal_damage(1, Damage::Net)?.hit(named) {
                    game.repeat();
                }
                Ok(())
            },
        })],
        play: &[Effect::EndActionPhase],
        ..Definition::EMPTY
    },
)];
