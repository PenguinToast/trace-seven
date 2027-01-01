//! A print describes a card. Borrowing changes the text on its owner,
//! and losing abilities applies to that owner, even when the donor is live.
//! The caller selects the eligible zone (including cards that explicitly
//! work outside play). An instruction already earned uses its binding.
use crate::{Game, Piece};
use trace7_cards::{Definition, Modifier};

#[cfg(test)]
mod tests;

pub(crate) fn accepts_hosted_program(text: Option<&Definition>) -> bool {
    !text.is_some_and(|d| d.modifiers.contains(&Modifier::CannotHost))
}

impl Game {
    pub(crate) fn live_text(&self, owner: &Piece) -> Option<&'static Definition> {
        let text = self.ability_text(owner)?;
        (!self.suppressed(owner.uid)).then_some(text)
    }

    pub(crate) fn rezzed_text(&self, owner: &Piece) -> Option<&'static Definition> {
        if !owner.rezzed {
            return None;
        }
        self.live_text(owner)
    }

    /// Unrezzed ice cannot forbid an install or a later transfer.
    pub(crate) fn accepts_hosted_program(&self, ice: &Piece) -> bool {
        accepts_hosted_program(self.rezzed_text(ice))
    }

    pub(crate) fn cannot_lower(&self, ice: &Piece) -> bool {
        self.rezzed_text(ice)
            .is_some_and(|d| d.modifiers.contains(&Modifier::CannotLower))
    }

    pub(crate) fn fixed_installation(&self, p: &Piece) -> bool {
        self.rezzed_text(p)
            .is_some_and(|d| d.modifiers.contains(&Modifier::FixedInstallation))
    }

    pub(crate) fn immune_to_trash(&self, p: &Piece) -> bool {
        self.rezzed_text(p)
            .is_some_and(|d| d.modifiers.contains(&Modifier::ImmuneToTrash))
    }
}

impl crate::observation::Card {
    /// Only the text visible to this seat, including a remembered print
    /// while its handle is still valid. This alone grants no abilities.
    pub fn ability_print(&self) -> Option<crate::PrintId> {
        self.borrowed_print.or(self.id).or(self.seen_id)
    }

    /// As for Game::live_text, the caller chooses the appropriate zone.
    /// A forecast can consider a future rez without treating the card as
    /// rezzed when checking an install restriction now.
    pub fn live_text(&self) -> Option<&'static Definition> {
        if self.suppressed {
            return None;
        }
        trace7_cards::definition(self.ability_print()?)
    }

    pub fn rezzed_text(&self) -> Option<&'static Definition> {
        if !self.rezzed {
            return None;
        }
        self.live_text()
    }
}
