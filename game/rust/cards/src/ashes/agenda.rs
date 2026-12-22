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
            paid: Some(|_, g| g.can_swap()),
            modifiers: &[Modifier::AgendaPerExcess(1)],
            abilities: &[action(Cost::Agenda(1), &[rule(CampaignEffect::Swap)])],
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
