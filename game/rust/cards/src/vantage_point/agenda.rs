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
        "lotus_haze",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| {
                    (w.name == "initiation" && w.has_ice_ahead) || w.name == "approach-server"
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| g.add_agenda_counters(Side::Corp, 3))
            })],
            abilities: &[
                action(Cost::Agenda(1), &[order(Orders::ChooseUpgrade)], |_| {
                    Offer {
                        badge: Badge::Verb(Key("Move")),
                        cue: Some("move"),
                        ..Offer::new(Key("Move 1 rezzed upgrade to the root of another server"))
                    }
                })
                .requires(Requirement::MoveUpgrade),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "let_them_dream",
        &Definition {
            scoring: Some(&Scoring {
                active: |side, _| side == Side::Runner,
                points: |printed, _| printed - 1,
                score_effect: Some(Side::Runner),
                ..Scoring::DEFAULT
            }),
            triggers: &[on(Event::Scored, order(Orders::ChooseCentral))],
            ..Definition::EMPTY
        },
    ),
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
