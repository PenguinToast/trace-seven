use crate::behavior::{Damage, Decision, Naming, when};
use crate::orders::Rule;
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "complete_image",
        &Definition {
            requires: &[Condition::SuccessfulLastTurn, Condition::RunnerPoints(3)],
            triggers: &[when(Event::Played, |_| Decision::Name {
                hint: Naming::Side(Side::Runner),
                historical: false,
                then: |game, named| game.damage_and_repeat_on_hit(1, Damage::Net, named),
            })],

            ..Definition::EMPTY
        },
    ),
    (
        "scapenet",
        &Definition {
            requires: &[Condition::SuccessfulLastTurn],
            trace: Some(&crate::trace::Trace::new(
                7,
                Key("Remove 1 installed chip or virtual card from the game"),
                &[selection(Selection::Installed { margin: 0 })],
            )),
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Remove a chip or virtual card",
                purpose: "",
                focus: false,
                destination: Destination::Removed,
                ..Pick::trash(|t| {
                    t.faceup && (t.card.has_subtype("chip") || t.card.has_subtype("virtual"))
                })
            })),
            play: &[Effect::Trace(crate::trace::Bid::ABILITY)],
            ..Definition::EMPTY
        },
    ),
];
