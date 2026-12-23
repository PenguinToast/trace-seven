//! Deck synergies use the acting player's registration and public identity.
//! Keep registered print IDs separate from shared executable rules.
use super::*;
use trace7_rules::{
    Event,
    cards::{Response, RunnerEffect, effects},
};

fn stealth_cost(d: &Definition) -> bool {
    d.modifiers.iter().any(|m| match m {
        Modifier::StealthPump(_)
        | Modifier::MixedStealthPump { .. }
        | Modifier::StealthTrashForPower => true,
        Modifier::ManualPump(t) | Modifier::ManualBreak(t) => t.with_stealth.is_some(),
        _ => false,
    })
}

fn sabotage(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::TrashTopRd
            | Effect::Runner(RunnerEffect::Response(
                Response::DrawSabotage { .. } | Response::PowerSabotage(_) | Response::Sabotage(_)
            ))
    )
}

fn mills(p: PrintId, event: Event) -> bool {
    effects(p, event).any(|effect| sabotage(&effect))
}

fn threatens_deck(d: &Definition) -> bool {
    d.play
        .iter()
        .chain(d.abilities.iter().flat_map(|a| a.effects()))
        .any(sabotage)
}

impl Seat<'_> {
    pub(super) fn uses_stealth(&self) -> bool {
        self.own.is_some_and(|list| {
            list.iter()
                .any(|(&id, &n)| n > 0 && definition(id).is_some_and(stealth_cost))
        })
    }

    pub(super) fn uses_sabotage(&self) -> bool {
        self.view
            .runner
            .active_identity
            .is_some_and(|p| mills(p, Event::VirusInstalled))
            || self.own.is_some_and(|list| {
                list.iter()
                    .any(|(&id, &n)| n > 0 && definition(id).is_some_and(threatens_deck))
            })
    }

    pub(super) fn synergy_priority(&self, a: &Offer) -> Option<i64> {
        let id = a.id?;
        if id.card().has_subtype("stealth") && self.uses_stealth() {
            return Some(76);
        }
        if mills(id, Event::Scored) {
            return Some(if self.uses_sabotage() { 70 } else { 30 });
        }
        None
    }
}
