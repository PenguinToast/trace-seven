//! Opening hands use the same stream in the live match and simulator.
//! A live slot identifies one physical copy, even in a deck with duplicates.
use crate::Chance;

#[derive(Clone, Debug)]
pub struct Piles<T> {
    /// Element zero is the next card to draw.
    pub deck: Vec<T>,
    pub hand: Vec<T>,
}

impl<T> Piles<T> {
    pub fn new(deck: Vec<T>) -> Self {
        Self {
            deck,
            hand: Vec::with_capacity(8),
        }
    }

    /// The first deal starts with an empty hand. For a mulligan, return each
    /// card to the top of its deck in hand order before shuffling. Preset
    /// cards held out of a redraw stay outside these piles.
    pub fn deal(
        &mut self,
        chance: &mut Chance,
        corp: bool,
        size: usize,
    ) -> Result<usize, &'static str> {
        let returned = self.hand.len();
        if returned > 0 {
            self.deck.extend(self.hand.drain(..).rev());
            self.deck.rotate_right(returned);
        }
        chance.shuffle(&mut self.deck);
        self.draw(corp, size)
    }

    pub fn draw(&mut self, corp: bool, size: usize) -> Result<usize, &'static str> {
        // A failed multi-draw from R&D ends the game before any cards move.
        // A short Stack gives the Runner every remaining card.
        if corp && size > self.deck.len() {
            return Err("exhaustion");
        }
        let drawn = size.min(self.deck.len());
        self.hand.extend(self.deck.drain(..drawn));
        Ok(drawn)
    }
}
