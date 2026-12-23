use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::sync::OnceLock;

pub const HANDLE: usize = 14;

pub(super) fn keyed(seed: &[u8]) -> Hmac<Sha256> {
    Hmac::new_from_slice(seed).expect("HMAC accepts any key length")
}

fn derive(mut mac: Hmac<Sha256>, number: u64) -> [u8; HANDLE] {
    mac.update(b"handle");
    mac.update(itoa::Buffer::new().format(number).as_bytes());
    // The first 14 encoded characters include 4 bits of the eleventh byte.
    let mut tag = [0; 16];
    URL_SAFE_NO_PAD
        .encode_slice(&mac.finalize().into_bytes()[..12], &mut tag)
        .unwrap();
    tag[..HANDLE].try_into().unwrap()
}

pub fn handles(seed: &[u8], first: u64, out: &mut [u8]) {
    let key = keyed(seed);
    for (i, handle) in out.chunks_exact_mut(HANDLE).enumerate() {
        handle.copy_from_slice(&derive(key.clone(), first + i as u64));
    }
}

// Copy handles are issued densely, rotating whenever a hidden card moves.
// Allocate only pages touched by a view. Sparse or late counters still use
// exactly the same MAC without allowing a saved counter to size an allocation.
const PAGE: usize = 32;
const PAGES: usize = 16;
type Page = [OnceLock<[u8; HANDLE]>; PAGE];

/// Runtime key and bounded memoization shared by clones of one deal.
/// No state is shared between seeds. Published cells are read without locks.
pub struct Handles {
    key: Hmac<Sha256>,
    pages: [OnceLock<Box<Page>>; PAGES],
}

impl Handles {
    pub fn new(seed: &[u8]) -> Self {
        Self {
            key: keyed(seed),
            pages: Default::default(),
        }
    }

    pub fn get(&self, number: u64) -> String {
        let bytes = if number < (PAGE * PAGES) as u64 {
            let i = number as usize;
            let page = self.pages[i / PAGE].get_or_init(Box::default);
            *page[i % PAGE].get_or_init(|| derive(self.key.clone(), number))
        } else {
            derive(self.key.clone(), number)
        };
        String::from_utf8(bytes.to_vec()).expect("base64 handle")
    }

    pub fn domain_key(&self, purpose: &[u8]) -> [u8; 32] {
        super::framed(self.key.clone(), purpose, &[])
    }
}

impl Default for Handles {
    fn default() -> Self {
        Self::new(&[])
    }
}

impl std::fmt::Debug for Handles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Handles")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_numbers_keep_their_recorded_ids_across_seeds_pages_and_late_moves() {
        let key = Handles::new(b"oracle-1");
        // Generated independently with HMAC-SHA256 and base64url.
        for (n, expected) in [
            (u64::MAX, "4mCALIiK6S6iVh"),
            (512, "yZWgtGbPnQEmBw"),
            (511, "1rj0ucf4j6oKga"),
            (32, "94VXke-tVWJ-t9"),
            (31, "zsAlvZx0gn3gZy"),
            (0, "DhwoAkyEovPwN7"),
        ] {
            assert_eq!(key.get(n), expected);
            assert_eq!(key.get(n), expected);
        }
        assert_eq!(Handles::new(b"oracle-2").get(31), "7nq2qU5z6kl14u");
        assert_eq!(key.get(31), "zsAlvZx0gn3gZy");
    }

    #[test]
    fn copy_and_journal_references_keep_separate_domains() {
        let key = Handles::new(b"oracle-1");
        for (purpose, expected) in [
            ("journal/event", "RxgV1Tn1faIMnc"),
            ("journal/invocation", "8EYgED9jXy-yzi"),
            ("journal/subroutine", "fta0CXBVqvFOcC"),
        ] {
            let mut token = [0; HANDLE];
            handles(&key.domain_key(purpose.as_bytes()), 31, &mut token);
            assert_eq!(token, expected.as_bytes());
        }
    }
}
