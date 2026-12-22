use crate::behavior::{Actions, Count, Damage, Decision, Scoring, when};
use crate::eligibility::{Timing, Window};
use crate::orders::Rule;
use crate::selection::{FollowUp, Swap};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "sting",
        &Definition {
            triggers: &[
                when(Event::Scored, |_| Decision::Apply(|g| sting(g, Side::Runner))),
                when(Event::Stolen, |_| Decision::Apply(|g| sting(g, Side::Corp))),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "megaprix_qualifier",
        &Definition {
            scoring: Some(&Scoring::COUNTER_BONUS),
            reactions: &[Reaction::optional(Event::Scored, |g| g.other_scored_copy())],
            triggers: &[when(Event::Scored, |_| Decision::Apply(|game| {
                let copies = game.count(Count::ScoredCopies(Side::Corp))
                    + game.count(Count::ScoredCopies(Side::Runner));
                if copies > 1 {
                    game.add_agenda_counters(Side::Corp, 1)?;
                }
                Ok(())
            }))],
            ..Definition::EMPTY
        },
    ),
    (
        "project_vacheron",
        &Definition {
            scoring: Some(&Scoring {
                added_counters: |entry| {
                    if entry.side == Side::Runner && !entry.from_archives {
                        4
                    } else {
                        0
                    }
                },
                active: |side, counters| side == Side::Runner && counters > 0,
                points: |_, _| 0,
                ..Scoring::DEFAULT
            }),
            // The last counter can win the game before another trigger resolves.
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                (g.agenda() > 1).then_some(OrderHint::FIXED)
            })
            .only_if(|g| g.stolen())],
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| g.remove_agenda_counters(Side::Runner, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "project_yagi_uda",
        &Definition {
            order_rule: Some(&Rule::Swap(Swap {
                outgoing: "Return which card to HQ?",
                outgoing_hint: "Next, choose its replacement from HQ. The Runner may then jack out.",
                incoming: "Choose a replacement from HQ",
                incoming_hint: "Replace {0} in {1} · {2}.",
                after: Some(FollowUp {
                    prompt: "Corp replaced {0} in {1}. Jack out?",
                    effect: |slot| selection(Selection::JackOut {
                        ice: slot.ice,
                        position: slot.position,
                        site: slot.site,
                    }),
                }),
            })),
            timing: Timing {
                smart_stop: Some(approach),
                smart_bluff: Some(|w| approach(w) && w.agenda > 0 && w.hq > 0 && w.occupied),
                ..Timing::DEFAULT
            },
            modifiers: &[Modifier::AgendaPerExcess(1)],
            abilities: &[action(
                Cost::Agenda(1),
                &[selection(Selection::Swap)],
                |_| Offer {
                    detail: Some(Key("The Runner may jack out")),
                    cue: Some("move"),
                    badge: Badge::Verb(Key("Swap")),
                    ..Offer::new(Key(
                        "Swap 1 card from HQ with 1 card in the root of or protecting the attacked server",
                    ))
                },
            ).requires(Requirement::CanSwap)],
            ..Definition::EMPTY
        },
    ),
    (
        "vulnerability_audit",
        &Definition {
            modifiers: &[Modifier::CannotScoreOnInstallTurn],
            ..Definition::EMPTY
        },
    ),
    (
        "bellona",
        &Definition {
            reactions: &[Reaction::score_credits::<5>()],
            triggers: &[on(Event::Scored, Effect::Gain(5))],
            steal_fee: 5,
            ..Definition::EMPTY
        },
    ),
];

fn approach(w: &Window<'_>) -> bool {
    matches!(w.name, "approach-ice" | "approach-server")
}

fn sting(g: &mut dyn Actions, opponent: Side) -> crate::behavior::Result {
    let copies = g.count(Count::ScoredCopies(opponent));
    g.damage(1 + copies as usize, Damage::Net)
}
