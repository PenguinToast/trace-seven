//! Retain a saved bill's order when the traversal of active cards changes.
use super::{Game, INVALID, Result, Source, validate_accounts};

impl super::Pending {
    /// Physical cards imposing an outstanding fee. This includes the
    /// printed agenda when applicable. For authenticated recovery only,
    /// it must never be projected to the other player.
    pub fn credit_fees(&self, game: &Game) -> Option<Vec<crate::Source>> {
        if self.is_steal() {
            let card = crate::run::viewed_access(game, crate::Side::Runner)?;
            return Some(game.steal_taxes(card).charging_cards(card));
        }
        crate::run::fees::credit_sources(game, self.committed_action()?)
    }
}

impl Game {
    /// Restore only the order of an authenticated payment question. Account
    /// balances, eligibility, quote and any previous commitments remain
    /// engine-owned. A live client must never supply this permutation.
    pub fn restore_funding_order(&mut self, order: &[Source]) -> Result<()> {
        let bill = self.funding.as_deref().ok_or(INVALID)?;
        if order.len() != bill.sources.len() {
            return Err(INVALID);
        }
        let mut updated = bill.clone();
        for (i, &source) in order.iter().enumerate() {
            // validate_accounts checks the fixed positions (run credits,
            // initiating event, pool). Keep the committed prefix too.
            if i < bill.assigned.len() && bill.sources[i].source != source {
                return Err(INVALID);
            }
            let offset = updated.sources[i..]
                .iter()
                .position(|a| a.source == source)
                .ok_or(INVALID)?;
            updated.sources.swap(i, i + offset);
        }
        validate_accounts(self, &updated)?;
        self.funding = Some(Box::new(updated));
        Ok(())
    }
}
