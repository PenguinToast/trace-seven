//! Engine-owned barriers to a free rewind. The persisted counter is shared
//! by all automatic continuations of an action. A branch can compare signed
//! parent and child positions without reconstructing offers or seat views.
use crate::{Action, Effect, Game, Uid, cards::CorpEffect, runner::Choice};

impl Game {
    pub fn disclosure(&self) -> u64 {
        self.disclosure
    }

    pub fn reversible_since(&self, previous: u64) -> bool {
        self.winner.is_none() && self.disclosure == previous
    }

    pub fn disclose(&mut self) {
        self.disclosure = self.disclosure.wrapping_add(1);
    }

    /// Both wagers reveal at the same boundary, before payment can prompt.
    /// The Runner wins when the Corp guessed incorrectly.
    pub(crate) fn reveal_wager(&mut self, bid: i16, guess: crate::WagerGuess) -> bool {
        self.disclose();
        self.record_occurrence(crate::Occurrence::Wager { bid, guess });
        match guess {
            crate::WagerGuess::Parity { odd } => (bid % 2 != 0) != odd,
            crate::WagerGuess::Exact(value) => bid != value,
        }
    }

    /// A private selection by the opponent can disclose whether their
    /// hand, deck, or face-down board contains valid targets.
    pub(crate) fn hidden_selection(&self, actor: crate::Side, menu: &[Action]) -> bool {
        self.side != actor
            && menu.iter().any(|a| {
                let Some(uid) = self.announced_pick(a) else {
                    return false;
                };
                self.piece(uid)
                    .is_some_and(|p| p.id.card().side != actor && !p.faceup && !p.rezzed)
            })
    }

    /// A chosen tutor card, or the focus of a previous private question,
    /// was already identified before this command. Moving that copy is not
    /// the same as sampling an unknown card from the top of a deck.
    pub(super) fn announced_pick(&self, action: &Action) -> Option<Uid> {
        match action {
            Action::Select(uid)
            | Action::Play { uid, .. }
            | Action::Install { uid, .. }
            | Action::Runner(
                Choice::Pick(uid)
                | Choice::Order(uid)
                | Choice::OrderPart(uid, _)
                | Choice::Reveal(uid),
            ) => Some(*uid),
            Action::Answer(true)
                if self
                    .prompt
                    .is_some_and(|p| p.effect == Effect::Corp(CorpEffect::OptionalTrashTopRd)) =>
            {
                self.corp.deck.first().map(|p| p.uid)
            }
            _ => None,
        }
    }
}
