//! Deterministic chance and opening piles for ordinary two-player matches.
//! The caller expands registered counts in lexical print-ID order once per
//! list. A deal never filters cards by format or by the current ban list.

use hmac::{Hmac, Mac};
use sha2::Sha256;

pub type CardId = u16;

/// Match.random uses one stream for both seats. Handle assignment is a
/// separate stream in the TypeScript engine and never consumes a sample.
#[derive(Clone, Debug)]
pub struct Chance {
    prefix: Hmac<Sha256>,
    counter: u64,
}

impl Chance {
    pub fn new(seed: &str) -> Self {
        let mut prefix =
            Hmac::new_from_slice(seed.as_bytes()).expect("HMAC accepts any key length");
        prefix.update(b"sample");
        Self { prefix, counter: 0 }
    }

    pub fn counter(&self) -> u64 {
        self.counter
    }

    fn word(&mut self) -> u32 {
        // The suffix is a decimal string, including a single zero at index 0.
        // Keep it on the stack and reuse the keyed prefix across the shuffle.
        let mut digits = [0; 20];
        let mut start = digits.len();
        let mut index = self.counter;
        self.counter += 1;
        loop {
            start -= 1;
            digits[start] = b'0' + (index % 10) as u8;
            index /= 10;
            if index == 0 {
                break;
            }
        }
        let mut mac = self.prefix.clone();
        mac.update(&digits[start..]);
        let hash = mac.finalize().into_bytes();
        u32::from_le_bytes(hash[..4].try_into().unwrap())
    }

    pub fn random(&mut self, n: usize) -> usize {
        const DOMAIN: u64 = 1 << 32;
        let n = n as u64;
        assert!((1..=DOMAIN).contains(&n), "Invalid random domain");
        let limit = DOMAIN - DOMAIN % n;
        loop {
            let v = u64::from(self.word());
            if v < limit {
                return (v % n) as usize;
            }
        }
    }

    pub fn shuffle<T>(&mut self, cards: &mut [T]) {
        self.shuffle_tracking(cards, None);
    }

    /// Follow one physical piece through the same swaps, without extra
    /// samples or a search by print after the shuffle.
    pub(crate) fn shuffle_tracking<T>(&mut self, cards: &mut [T], mut slot: Option<&mut usize>) {
        for i in (1..cards.len()).rev() {
            let j = self.random(i + 1);
            cards.swap(i, j);
            if let Some(k) = slot.as_deref_mut() {
                if *k == i {
                    *k = j;
                } else if *k == j {
                    *k = i;
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Piles {
    /// As in Match, element zero is the next card to draw.
    pub deck: Vec<CardId>,
    pub hand: Vec<CardId>,
}

impl Piles {
    fn opening(cards: &[CardId], chance: &mut Chance, corp: bool) -> Result<Self, &'static str> {
        let mut piles = Self {
            deck: cards.to_vec(),
            hand: Vec::with_capacity(8),
        };
        chance.shuffle(&mut piles.deck);
        piles.draw(corp, 5)?;
        Ok(piles)
    }

    fn draw(&mut self, corp: bool, n: usize) -> Result<usize, &'static str> {
        // A failed multi-draw from R&D ends the game before any cards move.
        // A short stack gives the Runner every remaining card.
        if corp && n > self.deck.len() {
            return Err("exhaustion");
        }
        let count = n.min(self.deck.len());
        self.hand.extend(self.deck.drain(..count));
        Ok(count)
    }
}

#[derive(Clone, Debug)]
pub struct Deal {
    pub corp: Piles,
    pub runner: Piles,
    pub chance: Chance,
    next_mulligan: Option<bool>,
    // Draw interrupts apply even to draws deep inside a resolving card.
    pub(crate) runner_drawn: bool,
    pub(crate) class_act: bool,
}

impl Deal {
    pub fn new(seed: &str, corp: &[CardId], runner: &[CardId]) -> Result<Self, &'static str> {
        let mut chance = Chance::new(seed);
        let corp = Piles::opening(corp, &mut chance, true)?;
        let runner = Piles::opening(runner, &mut chance, false)?;
        Ok(Self {
            corp,
            runner,
            chance,
            next_mulligan: Some(true),
            runner_drawn: false,
            class_act: false,
        })
    }

    /// Corp decides first. Completing the second decision leaves setup,
    /// start-of-turn triggers and the mandatory Corp draw to the turn engine.
    pub fn mulligan(&mut self, corp: bool, redraw: bool) -> Result<(), &'static str> {
        if self.next_mulligan != Some(corp) {
            return Err("unexpected mulligan decision");
        }
        if redraw {
            let piles = if corp {
                &mut self.corp
            } else {
                &mut self.runner
            };
            // Match.move unshifts each returned card in hand order. Recreate
            // that exact permutation before Fisher-Yates without reallocating.
            let n = piles.hand.len();
            piles.deck.extend(piles.hand.drain(..).rev());
            piles.deck.rotate_right(n);
            self.chance.shuffle(&mut piles.deck);
            piles.draw(corp, 5)?;
        }
        self.next_mulligan = corp.then_some(false);
        Ok(())
    }

    pub fn draw(&mut self, corp: bool, n: usize) -> Result<usize, &'static str> {
        if !corp && n > 0 {
            if self.class_act && !self.runner_drawn {
                return Err("Unsupported Class Act interrupt during another effect");
            }
            self.runner_drawn = true;
        }
        let piles = if corp {
            &mut self.corp
        } else {
            &mut self.runner
        };
        piles.draw(corp, n)
    }

    pub fn shuffle(&mut self, corp: bool) {
        let piles = if corp {
            &mut self.corp
        } else {
            &mut self.runner
        };
        self.chance.shuffle(&mut piles.deck);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Captured from TypeScript Match("S/0", library["spar-weyland"],
    // library.docklands) with both seats using manual timing. Map the union
    // of card IDs to zero-based lexical ranks. Each row is hand then deck.
    const CORP: &[CardId] = &[
        2, 5, 17, 13, 7, 29, 33, 33, 17, 1, 21, 5, 9, 1, 24, 21, 9, 9, 10, 15, 15, 7, 22, 19, 26,
        0, 26, 24, 24, 33, 5, 22, 6, 7, 15, 21, 19, 22, 19, 2, 1, 29, 26, 2,
    ];
    const RUNNER: &[CardId] = &[
        28, 23, 31, 14, 12, 11, 32, 14, 11, 8, 16, 8, 25, 18, 25, 27, 11, 12, 8, 23, 16, 3, 30, 3,
        28, 4, 28, 20, 18, 4, 14, 30, 25, 31, 30, 3, 27, 16, 20, 32,
    ];
    const REDRAW_CORP: &[CardId] = &[
        13, 24, 9, 5, 6, 24, 5, 29, 17, 15, 22, 26, 2, 7, 19, 10, 26, 21, 15, 9, 19, 26, 2, 22, 5,
        1, 2, 17, 33, 0, 29, 9, 19, 21, 1, 22, 33, 15, 1, 21, 7, 7, 33, 24,
    ];
    const REDRAW_RUNNER: &[CardId] = &[
        12, 11, 25, 30, 4, 14, 31, 18, 16, 3, 27, 25, 20, 28, 23, 11, 14, 4, 32, 28, 3, 23, 28, 16,
        8, 14, 30, 16, 25, 27, 8, 32, 30, 20, 3, 8, 18, 11, 31, 12,
    ];
    const REDRAW_RUNNER_AFTER_CORP: &[CardId] = &[
        23, 20, 25, 3, 14, 16, 28, 4, 30, 27, 3, 32, 4, 8, 25, 8, 20, 12, 30, 32, 18, 14, 11, 23,
        28, 16, 31, 27, 28, 25, 16, 31, 30, 18, 11, 8, 12, 11, 14, 3,
    ];

    fn opening() -> Deal {
        let mut corp = CORP.to_vec();
        let mut runner = RUNNER.to_vec();
        corp.sort_unstable();
        runner.sort_unstable();
        Deal::new("S/0", &corp, &runner).unwrap()
    }

    fn check(piles: &Piles, cards: &[CardId]) {
        assert_eq!(piles.hand, &cards[..5]);
        assert_eq!(piles.deck, &cards[5..]);
    }

    #[test]
    fn complete_piles_match_on_all_four_mulligan_paths() {
        let start = opening();
        assert_eq!(start.chance.counter(), 82);
        check(&start.corp, CORP);
        check(&start.runner, RUNNER);
        for (corp, runner, counter, grip) in [
            (false, false, 82, RUNNER),
            (false, true, 121, REDRAW_RUNNER),
            (true, false, 125, RUNNER),
            (true, true, 164, REDRAW_RUNNER_AFTER_CORP),
        ] {
            let mut deal = start.clone();
            assert!(deal.mulligan(false, true).is_err());
            deal.mulligan(true, corp).unwrap();
            assert!(deal.mulligan(true, true).is_err());
            check(&deal.runner, RUNNER);
            deal.mulligan(false, runner).unwrap();
            assert!(deal.mulligan(false, true).is_err());
            check(&deal.corp, if corp { REDRAW_CORP } else { CORP });
            check(&deal.runner, grip);
            assert_eq!(deal.chance.counter(), counter);
        }
    }

    #[test]
    fn redraw_stream_continues_through_shuffle_and_random_access() {
        let mut deal = opening();
        deal.mulligan(true, true).unwrap();
        deal.mulligan(false, true).unwrap();
        deal.shuffle(false);
        assert_eq!(deal.runner.hand, &REDRAW_RUNNER_AFTER_CORP[..5]);
        assert_eq!(&deal.runner.deck[..6], &[4, 16, 8, 14, 11, 20]);
        assert_eq!(deal.chance.random(5), 3);
        assert_eq!(deal.chance.counter(), 199);
    }

    #[test]
    fn exhaustion_is_atomic_for_corp_and_partial_for_runner() {
        let mut deal = opening();
        deal.mulligan(true, false).unwrap();
        deal.mulligan(false, false).unwrap();
        assert_eq!(deal.draw(true, 1), Ok(1));
        assert_eq!(deal.corp.hand, &CORP[..6]);
        assert_eq!(deal.draw(true, 39), Err("exhaustion"));
        assert_eq!(deal.corp.hand, &CORP[..6]);
        assert_eq!(deal.corp.deck, &CORP[6..]);
        assert_eq!(deal.draw(false, 39), Ok(35));
        assert_eq!(deal.runner.hand, RUNNER);
        assert!(deal.runner.deck.is_empty());
        assert_eq!(deal.draw(false, 1), Ok(0));
        assert_eq!(deal.chance.counter(), 82);
    }

    #[test]
    fn rejected_words_consumed_and_utf8_seed_matches_node_hmac() {
        // S/0 sample0 is 4_147_108_069 and must be rejected for this domain.
        let mut chance = Chance::new("S/0");
        assert_eq!(chance.random(2_147_483_649), 1_446_608_143);
        assert_eq!(chance.counter(), 2);
        assert_eq!(chance.random(1), 0);
        assert_eq!(chance.counter(), 3);
        let mut long_key = Chance::new(&("F".repeat(72) + "α"));
        assert_eq!(long_key.word(), 720_505_951);
        assert_eq!(long_key.word(), 4_091_099_825);
    }
}
