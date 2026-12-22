use crate::behavior::{Damage, Decision, when};
use crate::orders::Rule;
use crate::shared::prelude::*;

const SHIPMENT: u8 = 4;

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
            order_rule: Some(&Rule::Distribution {
                total: SHIPMENT,
                prompt: "Place advancement counter {0} of 4",
                hint: "You can split the counters or keep choosing the same card.",
            }),
            requires: &[Condition::MinimumTags(2)],
            play: &[order(Orders::Distribute(SHIPMENT))],
            ..Definition::EMPTY
        },
    ),
];
