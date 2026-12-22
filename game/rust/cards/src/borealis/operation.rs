use crate::behavior::{Damage, Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "end_of_the_line",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|game| {
                    game.remove_tags(1)?;
                    game.damage(4, Damage::Meat)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "shipment_from_vladisibirsk",
        &Definition {
            requires: &[Condition::MinimumTags(2)],
            play: &[order(Orders::Distribute(4))],
            ..Definition::EMPTY
        },
    ),
];
