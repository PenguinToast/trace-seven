use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "fujii_asset_retrieval",
        &Definition {
            triggers: &[
                on(
                    Event::Scored,
                    Effect::Damage(crate::behavior::Damage::Net, 2),
                ),
                on(
                    Event::Stolen,
                    Effect::Damage(crate::behavior::Damage::Net, 2),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "salvo_testing",
        &Definition {
            triggers: &[when(Event::AgendaScored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Text("Do 1 core damage?"),
                    yes: Branch::new(Label::Answer, |game| game.damage(1, Damage::Core)),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "stoke_the_embers",
        &Definition {
            triggers: &[
                on(Event::Scored, order(Orders::Place(1))),
                on(Event::Scored, Effect::Gain(3)),
                on(
                    Event::InstalledOutsideHq,
                    order(Orders::RevealAndAdvance(2)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
];
