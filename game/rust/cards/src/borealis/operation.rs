use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, when};
use crate::orders::Rule;
use crate::shared::prelude::*;

const SHIPMENT: u8 = 4;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "distributed_tracing",
        &Definition {
            requires: &[Condition::StoleLastTurn],
            play: &[Effect::Tag(1)],
            ..Definition::EMPTY
        },
    ),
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
        "hypoxia",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[
                on(Event::Played, Effect::Damage(Damage::Core, 1)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| {
                        g.change_next_clicks(-1)?;
                        g.remove_from_game()
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "nonequivalent_exchange",
        &Definition {
            triggers: &[
                on(Event::Played, Effect::Gain(5)),
                when(Event::Played, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Number("Give both players {0} credits?", 2)),
                        yes: Branch::new(Label::Optional, |g| {
                            g.gain(Side::Runner, 2)?;
                            g.gain(Side::Corp, 2)
                        }),
                        no: Branch::new(Label::Optional, |_| Ok(())),
                    })
                }),
            ],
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
            requires: &[Condition::MinimumTags(
                2,
                "Play only if the Runner has at least 2 tags.",
            )],
            play: &[order(Orders::Distribute(SHIPMENT))],
            ..Definition::EMPTY
        },
    ),
];
