//! Preserve each information boundary before a move, draw or nested
//! reaction can change it. The transient policy buffers span one decision,
//! while only the immutable journal is consumed for transcripts.
use super::{EventRef, Game, Location, Occurrence, PrintId, Side};

impl Game {
    /// A private selection may disclose a prefix to its chooser without
    /// granting a separate, persistent look in the replay.
    pub(crate) fn note_prefix(&mut self, side: Side, deck: Side, n: usize) {
        let cards = match deck {
            Side::Corp => &self.corp.deck,
            Side::Runner => &self.runner.deck,
        };
        self.looks[side as usize].extend(cards.iter().take(n).map(|p| (deck, p.id)));
        if deck == Side::Runner {
            let ids = cards
                .iter()
                .take(n.min(8))
                .map(|p| p.id)
                .collect::<Vec<_>>();
            self.runner_state.stack.learn(side, &ids);
        }
    }

    pub(crate) fn inspect_hand(&mut self, side: Side, owner: Side) {
        self.disclose();
        if self.activity.is_some() {
            let ids = self.player(owner).hand.iter().map(|p| p.id).collect();
            self.record_reminder(Occurrence::InspectHand { side, owner, ids });
        }
    }

    pub(crate) fn look_at_top(&mut self, side: Side, deck: Side, n: usize, public_count: bool) {
        self.inspect_prefix(side, deck, n, public_count, false);
    }

    pub(crate) fn inspect_prefix(
        &mut self,
        side: Side,
        deck: Side,
        n: usize,
        public_count: bool,
        revealed: bool,
    ) {
        let first = self.looks[side as usize].len();
        self.note_prefix(side, deck, n);
        if deck == Side::Corp {
            self.observed.inspected_rd(
                side,
                &self.looks[side as usize][first..],
                self.corp.deck.len(),
            );
        }
        if self.activity.is_some() {
            let ids = self.looks[side as usize][first..]
                .iter()
                .map(|&(_, id)| id)
                .collect();
            self.record_occurrence(Occurrence::Look {
                side,
                deck,
                ids,
                public_count,
                revealed,
            });
        }
    }

    pub(crate) fn reveal_one(
        &mut self,
        side: Side,
        id: PrintId,
        from: Option<Location>,
    ) -> Option<EventRef> {
        self.revealed.push(id);
        self.activity.as_ref()?;
        self.record_occurrence(Occurrence::Reveal {
            side,
            ids: vec![id],
            from,
            by_source: false,
        })
    }

    pub(crate) fn reveal_group(
        &mut self,
        side: Side,
        ids: Vec<PrintId>,
        from: Option<Location>,
        by_source: bool,
    ) -> Option<EventRef> {
        if ids.is_empty() {
            return None;
        }
        self.revealed.extend_from_slice(&ids);
        self.record_occurrence(Occurrence::Reveal {
            side,
            ids,
            from,
            by_source,
        })
    }

    pub(crate) fn reveal_top(&mut self, side: Side, deck: Side, n: usize) {
        self.reveal_top_cards(side, deck, n, false);
    }

    pub(crate) fn reveal_top_cards(&mut self, side: Side, deck: Side, n: usize, by_source: bool) {
        let ids: Vec<_> = self
            .player(deck)
            .deck
            .iter()
            .take(n)
            .map(|p| p.id)
            .collect();
        // A journal origin of "deck" also describes a search result set
        // aside before a shuffle. Only disclosing the actual top can cover
        // a future pass on an ability to install that card.
        if deck == Side::Runner && !ids.is_empty() {
            self.runner_state.stack.revealed();
            self.runner_state.stack.learn(Side::Runner, &ids);
            self.runner_state.stack.learn(Side::Corp, &ids);
        }
        self.reveal_group(side, ids, Some(Location::Deck), by_source);
    }
}

#[cfg(test)]
mod decisions;

#[cfg(test)]
mod prefix;
