use crate::eligibility::{Timing, Window};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "project_yagi_uda",
        &Definition {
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
];

fn approach(w: &Window<'_>) -> bool {
    matches!(w.name, "approach-ice" | "approach-server")
}
