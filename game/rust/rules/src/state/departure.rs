//! Consequences of leaving a pile belong to extraction. The instruction
//! still chooses the destination, disclosure and checkpoint. In particular,
//! sample order and placement order need not agree.
use super::*;

impl Game {
    pub(super) fn left_pile(&mut self, card: Source, from: &Location) {
        if *from == Location::Hand {
            self.leave_draw(card);
        }
        if card.print.card().side == Side::Runner {
            match from {
                // Check at the next checkpoint, after the entire instruction.
                Location::Hand => self.runner_state.check_grip |= self.runner.hand.is_empty(),
                // A later return of this physical copy is a new destination.
                Location::Discard => self.runner_state.retire_heap_target(card.uid),
                _ => {}
            }
        }
        self.lose_observer(card, crate::triggers::Loss::LeftZone);
    }

    fn left_batch(&mut self, cards: &[Piece], from: Location) {
        for card in cards {
            self.left_pile(card.into(), &from);
        }
    }

    pub(crate) fn take_resolving(&mut self, seat: Side, uid: Uid) -> Option<Piece> {
        let pile = &mut self.player_mut(seat).resolving;
        let index = pile.iter().position(|p| p.uid == uid)?;
        let card = pile.remove(index);
        self.left_pile((&card).into(), &Location::Resolving);
        Some(card)
    }

    pub(crate) fn take_hand_at(&mut self, seat: Side, index: usize) -> Piece {
        let card = self.player_mut(seat).hand.remove(index);
        self.left_pile((&card).into(), &Location::Hand);
        card
    }

    /// Sample without replacement. Costs must establish affordability first.
    pub(crate) fn sample_grip(&mut self, count: u8) -> Vec<Piece> {
        (0..usize::from(count).min(self.runner.hand.len()))
            .map(|_| {
                let index = self.random(self.runner.hand.len());
                self.take_hand_at(Side::Runner, index)
            })
            .collect()
    }

    pub(crate) fn extract_grip(&mut self, take: impl Fn(&Piece) -> bool) -> Vec<Piece> {
        let cards: Vec<_> = self.runner.hand.extract_if(.., |p| take(p)).collect();
        self.left_batch(&cards, Location::Hand);
        cards
    }

    pub(crate) fn extract_discard(
        &mut self,
        seat: Side,
        take: impl Fn(&Piece) -> bool,
    ) -> Vec<Piece> {
        let cards: Vec<_> = self
            .player_mut(seat)
            .discard
            .extract_if(.., |p| take(p))
            .collect();
        self.left_batch(&cards, Location::Discard);
        cards
    }

    /// Changing order invalidates known positions without leaving the deck.
    pub(crate) fn reorder_deck(&mut self, seat: Side) -> &mut [Piece] {
        self.edit_deck(seat)
    }

    pub(crate) fn take_deck_at(&mut self, seat: Side, index: usize) -> Piece {
        let card = self.edit_deck(seat).remove(index);
        self.left_pile((&card).into(), &Location::Deck);
        card
    }

    pub(crate) fn take_top(&mut self, seat: Side, count: usize) -> Vec<Piece> {
        let n = count.min(self.player(seat).deck.len());
        if n == 0 {
            return Vec::new();
        }
        let cards: Vec<_> = self.edit_deck(seat).drain(..n).collect();
        self.left_batch(&cards, Location::Deck);
        cards
    }

    /// A mulligan replaces the opening deal before play begins.
    pub(super) fn return_opening(&mut self, seat: Side, fixed: usize) {
        let cards = self.player_mut(seat).hand.split_off(fixed);
        self.prepend_for_shuffle(seat, cards, Location::Hand);
    }

    pub(super) fn return_hand(&mut self, seat: Side, fixed: usize) {
        let cards = self.player_mut(seat).hand.split_off(fixed);
        self.left_batch(&cards, Location::Hand);
        self.prepend_for_shuffle(seat, cards, Location::Hand);
    }

    pub(crate) fn shuffle_hand_and_discard(&mut self, seat: Side) {
        self.return_hand(seat, 0);
        if seat != Side::Runner || !self.heap_locked() {
            let mut cards = self.extract_discard(seat, |_| true);
            for card in &mut cards {
                card.faceup = false;
            }
            self.prepend_for_shuffle(seat, cards, Location::Discard);
        }
        self.shuffle(seat);
    }

    // Prepending each reversed batch preserves the seeded shuffle input.
    fn prepend_for_shuffle(&mut self, seat: Side, mut cards: Vec<Piece>, from: Location) {
        if cards.iter().any(|p| p.created) {
            cards = cards
                .into_iter()
                .filter_map(|p| self.deck_entry(p, from.clone()))
                .collect();
        }
        self.next_handle += cards.len() as u64;
        self.player_mut(seat)
            .deck
            .splice(0..0, cards.into_iter().rev());
    }
}
