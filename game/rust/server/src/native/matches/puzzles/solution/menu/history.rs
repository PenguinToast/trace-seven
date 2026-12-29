//! Read the first-generation selectors exactly as published. The old
//! encoding used the bytes for authorizing a single offer. Never use that
//! ordering for a new recording, including when extending an old draft.
use super::Menu;
use sha2::{Digest, Sha256};

impl Menu<'_> {
    fn historical_offer(&self, i: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.game.write_offer(&self.actions()[i], &mut bytes);
        bytes
    }

    pub(super) fn historical_pick(&self, which: usize) -> Option<usize> {
        let a = &self.seat.offers[which];
        let mut copies = self
            .seat
            .offers
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                row.id == a.id
                    && row.kind == a.kind
                    && row.pick_purpose == a.pick_purpose
                    && row.credit_cost == a.credit_cost
                    && row.click_cost == a.click_cost
            })
            .map(|(i, _)| self.historical_offer(i))
            .collect::<Vec<_>>();
        copies.sort_unstable();
        if copies.len() < 2 || copies.windows(2).any(|w| w[0] == w[1]) {
            return None;
        }
        copies.binary_search(&self.historical_offer(which)).ok()
    }

    pub(super) fn historical_variant(
        &self,
        step: &super::Step,
        group: &[usize],
        variant: &str,
    ) -> Option<usize> {
        // Before private draws had a subject, selectors could record
        // only the occurrence within the whole source. Read but never
        // emit that weaker form on a draw.
        let mut legacy = group.iter().copied().filter(|&i| {
            self.draw_variant(i).is_some()
                && self.offer_variant(step, i).as_deref() == Some(variant)
        });
        if let Some(first) = legacy.next() {
            return legacy.next().is_none().then_some(first);
        }
        let mut matches = group.iter().copied().filter(|&i| {
            let id = Sha256::new()
                .chain_update(b"puzzle/variant/v1")
                .chain_update((group.len() as u64).to_be_bytes())
                .chain_update(self.historical_offer(i))
                .finalize();
            &format!("{id:x}")[..32] == variant
        });
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }
}
