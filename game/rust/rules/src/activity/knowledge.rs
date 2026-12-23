//! Preserve each information boundary before a move, draw or nested
//! reaction can change it. The transient policy buffers span one decision,
//! while only the immutable journal is consumed for transcripts.
use super::{EventRef, Game, Location, Occurrence, PrintId, Side};

impl Game {
    pub(crate) fn look_at_top(&mut self, side: Side, deck: Side, n: usize, public_count: bool) {
        let cards = match deck {
            Side::Corp => &self.corp.deck,
            Side::Runner => &self.runner.deck,
        };
        let seen = &mut self.looks[side as usize];
        let first = seen.len();
        seen.extend(cards.iter().take(n).map(|p| (deck, p.id)));
        if self.activity.is_some() {
            let ids = seen[first..].iter().map(|&(_, id)| id).collect();
            self.record_occurrence(Occurrence::Look {
                side,
                deck,
                ids,
                public_count,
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
        let ids = self
            .player(deck)
            .deck
            .iter()
            .take(n)
            .map(|p| p.id)
            .collect();
        self.reveal_group(side, ids, Some(Location::Deck), by_source);
    }
}
