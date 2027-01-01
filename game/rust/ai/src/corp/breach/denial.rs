use super::*;

impl Seat<'_> {
    /// Price a visible income source before paying to enter or remove it.
    /// The reply budget owns run money and bad publicity. Dedicated
    /// removal accounts or an available tool can reduce the cash fee.
    pub(in crate::corp) fn income_target_for_breach(&self, site: &Server) -> Option<(i64, f64)> {
        let asset = site.root_contents().find(|p| {
            p.rezzed
                && !p.trash_blocked
                && p.print().is_some_and(|id| id.card().kind == Kind::Asset)
        })?;
        let id = asset.print()?;
        let mut denied = self.remaining_bank_value(asset)?;
        if self.view.active.is_corp() || !self.view.runner.ran_this_turn {
            // The first launch pays before the Runner can remove this source.
            denied -= crate::income::opening_income(id).unwrap_or(0);
        }
        if denied <= 0 {
            return None;
        }
        let fee = self.removal_cash(asset)?;
        // Each foregone credit costs one replacement wage. Use the
        // same point scale as clicks in the two-attack comparison.
        Some((fee, denied as f64 / 20.))
    }
}
