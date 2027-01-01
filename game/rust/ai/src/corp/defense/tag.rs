//! A pass requirement can distinguish a decoder break from an otherwise
//! equivalent break. Keep the resulting tag in the same funded route.
use super::*;

impl Seat<'_> {
    pub(super) fn decoder_tax(&self, ice: &Seen, tools: Tools<'_>) -> Option<(i64, bool)> {
        if self.opponent.is_none() || !Self::pass_without_decoder(ice) || !self.tag_payoffs() {
            return None;
        }
        let installed = match tools {
            Tools::Install(p) | Tools::Swap { tool: p, .. } => Some(p),
            _ => None,
        };
        let price=self.rig()
            .filter(|p| !matches!(tools,Tools::Without(old)|Tools::Swap{spare:old,..} if p.uid==old.uid))
            .chain(installed)
            .filter(|p|printed(*p).is_some_and(|p|p.has_subtype("decoder")))
            .filter_map(|p|self.breaker_price(p,ice)).min();
        // A basic clear costs one click and two credits. Any other
        // program, including one hosted on the ice, still gives the tag.
        Some((price.unwrap_or(3).min(3), price.is_none_or(|n| n > 3)))
    }

    pub(super) fn tag_stop_reserve(&self, site: &Server, cash: i64) -> Option<i64> {
        self.view
            .servers
            .iter()
            .filter(|s| s.id != site.id)
            .flat_map(Server::root_contents)
            .find(|p| {
                !p.suppressed
                    && fee(p) <= cash
                    && rules(*p).is_some_and(super::super::supporting_assets::end_with_tag)
            })
            .map(fee)
    }
}
