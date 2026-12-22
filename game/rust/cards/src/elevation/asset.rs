use crate::behavior::{Decision, when};
use crate::shared::prelude::*;

const ANTHILL_PAYOUT: i16 = 4;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "anthill_excavation_contract",
        &Definition {
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                if g.credits() <= ANTHILL_PAYOUT {
                    return None;
                }
                OrderHint::draw(g, Side::Corp, 1)
            })],
            ai: &[Hint::DeferredIncome],
            triggers: &[
                on(Event::Rezzed, Effect::Load(8)),
                on(Event::TurnStarted, Effect::Take(ANTHILL_PAYOUT)),
                on(Event::TurnStarted, Effect::Draw(1)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "public_access_plaza",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(1)),
                when(Event::TrashedRezzedByRunner, |ctx| {
                    if ctx.stats.threat >= 2 {
                        Decision::Apply(|game| game.tag(1))
                    } else {
                        Decision::Done
                    }
                }),
            ],
            ..Definition::EMPTY
        },
    ),
];
