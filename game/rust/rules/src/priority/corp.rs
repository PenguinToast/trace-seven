//! Advice for a newly opened choice. An explicit answer, including one
//! restored from a save, is always validated against the actual branches.
use crate::{Event, Game, Piece, Uid, definition};
use trace7_cards::{ability::Requirement, eligibility::AccessBenefit, orders::Placement};

/// Keep the window if a private card could make the ability useful. Skipping
/// must not reveal whether a facedown card has an eligible printed subtype.
pub(super) fn useful_target(g: &Game, source: &Piece, target: Requirement) -> bool {
    let concealed = match target {
        Requirement::Archives => g.corp.discard.iter().any(|p| !p.faceup),
        Requirement::TemporaryRezTarget => g.corp_targets().any(|p| !p.faceup && !p.rezzed),
        Requirement::InstallableIce => {
            !g.corp.hand.is_empty() || g.corp.discard.iter().any(|p| !p.faceup)
        }
        Requirement::AdvancementTarget(placement) => g.corp_targets().any(|p| {
            !p.rezzed
                && !p.faceup
                && (placement != Placement::PreviouslyInstalled || p.installed != g.serial)
        }),
        _ => false,
    };
    concealed || g.requirement_met(source, target)
}

/// Declining still resolves the printed no branch. In particular, the
/// mandatory part of an access can deal damage even if a purge does nothing.
pub(crate) fn decline_trigger(g: &Game, uid: Uid, event: Event) -> bool {
    let Some(card) = g.piece(uid) else {
        return false;
    };
    let benefit = definition(g.ability_print(card)).and_then(|d| d.timing.access_benefit);
    match (event, benefit) {
        (Event::AccessedInstalled, Some(AccessBenefit::PerAdvancement)) => card.advancement == 0,
        (Event::Accessed, Some(AccessBenefit::Purge)) => !g.has_purge_effect(),
        _ => false,
    }
}
