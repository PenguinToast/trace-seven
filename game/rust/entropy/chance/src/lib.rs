//! The stream is entirely described by its seed and counter. Resuming a
//! position never consumes a sample. Copy handles use an independent counter.
mod deal;
pub use deal::Piles;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// Match.random uses one stream for both seats. Handle assignment is a
/// separate stream in the TypeScript engine and never consumes a sample.
#[derive(Clone, Debug)]
pub struct Chance {
    prefix: Hmac<Sha256>,
    counter: u64,
}

impl Chance {
    pub fn new(seed: &str) -> Self {
        Self::resume(seed.as_bytes(), 0)
    }

    pub fn resume(seed: &[u8], counter: u64) -> Self {
        let mut prefix = Hmac::new_from_slice(seed).expect("HMAC accepts any key length");
        prefix.update(b"sample");
        Self { prefix, counter }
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
        for i in (1..cards.len()).rev() {
            cards.swap(i, self.random(i + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
