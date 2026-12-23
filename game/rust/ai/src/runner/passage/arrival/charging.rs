//! A paid or successful run may charge a tool needed later this turn.
//! Carry the actual accounts forward. Each break consumes its own charges.
use super::*;

impl<'a> Route<'a> {
    fn clear_to_access(mut self) -> Option<Self> {
        while self.ahead > 0 {
            if !self.site.ice[self.ahead - 1].rezzed {
                return None;
            }
            let mut steps = self.step(None);
            if steps.len() != 1 {
                return None;
            }
            self = steps.pop()?;
            if self.stopped {
                return None;
            }
        }
        self.arrivals()
            .into_iter()
            .find(|a| a.kind == End::Access && a.tags == 0)?
            .close()
    }

    fn can_claim(self, bill: planning::Spend) -> bool {
        let Some(route) = self.clear_to_access() else {
            return false;
        };
        route.left.cash >= bill.credits
            && route.left.hand >= bill.cards
            && route.left.clicks >= bill.clicks
    }
}

impl Seat<'_> {
    pub(in crate::runner) fn charging_visits(
        &self,
        site: &Server,
        bill: planning::Spend,
    ) -> Option<(usize, u8)> {
        if !self
            .rig()
            .any(|card| !card.suppressed && boundary::virus_on_central(card) > 0)
        {
            return None;
        }
        let mut best = None;
        for (index, offer) in self.view.offers.iter().enumerate() {
            let Some(server) = offer.server.as_deref() else {
                continue;
            };
            if offer.kind != "run"
                || offer.early_answer
                || !matches!(server, "hq" | "rd" | "archives")
                || site.id == server
            {
                continue;
            }
            let central = self.server(server);
            let Some(mut leg) = Route::launch(self, central, None) else {
                continue;
            };
            for n in 1..=2 {
                let Some(success) = leg.clear_to_access() else {
                    break;
                };
                if success
                    .follow_up(site)
                    .is_some_and(|next| next.can_claim(bill))
                {
                    if n == 1 {
                        return Some((index, n + 1));
                    }
                    best.get_or_insert((index, n + 1));
                    break;
                }
                if best.is_some() || n == 2 {
                    break;
                }
                let Some(next) = success.retry() else {
                    break;
                };
                leg = next;
            }
        }
        best
    }
}
