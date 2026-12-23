use crate::behavior::{Decision, Scoring, when};
use crate::shared::prelude::*;

fn award(_: &crate::behavior::Context) -> Decision {
    Decision::Apply(|g| {
        g.mark_scored_this_turn(true)?;
        g.queue(&[Effect::BadPublicity(1)])
    })
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "witch_hunt",
        &Definition {
            scoring: Some(&Scoring {
                pending_this_turn: true,
                ..Scoring::DEFAULT
            }),
            triggers: &[
                when(Event::Scored, award),
                when(Event::Stolen, award),
                when(Event::ScoredActionPhaseEnded, |_| {
                    Decision::Apply(|g| {
                        g.remove_tags(g.context().stats.tags)?;
                        g.mark_scored_this_turn(false)?;
                        g.tag(3)
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "melies_city_luxury_line",
        &Definition {
            steal_clicks: 1,
            triggers: &[on(Event::Scored, Effect::GainClicks(1))],
            reactions: &[Reaction::fixed(Event::Scored)],
            ..Definition::EMPTY
        },
    ),
];
