//! A deal changes both streams. Each returned card enters the deck with a
//! new UID; every card is renamed again on shuffle, and again on draw. Keep
//! the three runs in event order so observers see the correct intermediate
//! handles, even though the shuffle and draw are resolved together.
use crate::keys::{self, HANDLE};
use trace7_chance::{Chance, Piles};

pub(super) struct Opening<'a> {
    seed: &'a [u8],
    pub(super) chance: Chance,
    next_uid: u64,
}

impl<'a> Opening<'a> {
    pub(super) fn resume(seed: &'a [u8], index: u64, next_uid: u64) -> Self {
        Self {
            seed,
            chance: Chance::resume(seed, index),
            next_uid,
        }
    }

    pub(super) fn deal<T>(
        &mut self,
        piles: &mut Piles<T>,
        corp: bool,
        size: usize,
        handles: &mut [u8],
    ) -> Result<usize, &'static str> {
        let returned = piles.hand.len();
        let shuffled = piles.deck.len() + returned;
        let drawn = piles.deal(&mut self.chance, corp, size);
        let issued = returned + shuffled + drawn.unwrap_or(0);
        keys::handles(self.seed, self.next_uid, &mut handles[..issued * HANDLE]);
        self.next_uid += issued as u64;
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Match("S/0", mirror, docklands). Both decks have 40 cards, so the
    // identity and deck construction runs have already issued 82 handles.
    #[test]
    fn both_seats_resume_and_redraw_with_live_copy_handles() {
        let mut game = Opening::resume(b"S/0", 0, 82);
        let mut corp = Piles::new((0..40).collect());
        let mut runner = corp.clone();
        let mut handles = [0u8; 50 * HANDLE];
        for (seat, piles, first_draw, top) in [
            (true, &mut corp, "NYJrvx8S2joeP_", "gx9bDKdJrMuyvI"),
            (false, &mut runner, "U8_JA4zlWRKC6h", "jKqIG6DlIzYOKB"),
        ] {
            assert_eq!(game.deal(piles, seat, 5, &mut handles), Ok(5));
            assert_eq!(&handles[40 * HANDLE..41 * HANDLE], first_draw.as_bytes());
            assert_eq!(&handles[5 * HANDLE..6 * HANDLE], top.as_bytes());
        }
        assert_eq!(corp.hand, [24, 34, 20, 23, 7]);
        assert_eq!(runner.hand, [6, 24, 26, 25, 7]);
        assert_eq!((corp.deck[0], runner.deck[0]), (22, 34));
        assert_eq!((game.chance.counter(), game.next_uid), (78, 172));
        let mut game = Opening::resume(b"S/0", game.chance.counter(), game.next_uid);
        for (seat, piles, first_draw, top) in [
            (true, &mut corp, "QcQBsj4s4dHAgk", "o5CtCBq286fE26"),
            (false, &mut runner, "PXc9GbiV46dq2m", "deIbQ9ffUdOlaI"),
        ] {
            assert_eq!(game.deal(piles, seat, 5, &mut handles), Ok(5));
            assert_eq!(&handles[45 * HANDLE..46 * HANDLE], first_draw.as_bytes());
            assert_eq!(&handles[10 * HANDLE..11 * HANDLE], top.as_bytes());
        }
        assert_eq!(corp.hand, [32, 10, 35, 7, 38]);
        assert_eq!(runner.hand, [15, 36, 2, 14, 23]);
        assert_eq!((corp.deck[0], runner.deck[0]), (26, 3));
        // The Corp's mandatory draw follows the mulligan decisions.
        assert_eq!((game.chance.counter(), game.next_uid), (156, 272));
    }

    #[test]
    fn exhaustion_keeps_shuffle_handles_but_never_issues_phantom_draws() {
        let mut game = Opening::resume(b"short", 0, 0);
        let mut handles = [0u8; 8 * HANDLE];
        let mut corp = Piles::new(vec![1, 1, 2, 3]);
        assert_eq!(
            game.deal(&mut corp, true, 5, &mut handles),
            Err("exhaustion")
        );
        assert!(corp.hand.is_empty());
        assert_eq!(game.next_uid, 4);
        let mut runner = Piles::new(vec![1, 2, 3, 4]);
        assert_eq!(game.deal(&mut runner, false, 9, &mut handles), Ok(4));
        assert!(runner.deck.is_empty());
        assert_eq!((game.chance.counter(), game.next_uid), (6, 12));
    }
}
