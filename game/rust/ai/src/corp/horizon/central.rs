//! Reprice comparable first layers on HQ and R&D. Denial uses the
//! exposed prizes, not the printed strength or cost of the ice.
use super::*;

struct Prizes {
    total: f64,
    target: Seen,
    partial: bool,
}

impl Seat<'_> {
    /// Marginal value of one breach after installing a non-agenda
    /// from HQ. A later R&D breach skips one compulsory draw. Never
    /// treat unknown draws as additional known prizes in HQ.
    fn central_stake(&self, site: &Server, later: usize) -> Option<Prizes> {
        let width = self.central_access_width(&site.id, false).max(0) as usize;
        let mut partial = false;
        let mut total = 0.;
        let mut largest = 0.;
        let mut target = Seen::default();
        let mut add = |id: PrintId, copies: f64| {
            if id.card().kind != Kind::Agenda {
                return;
            }
            // Quote the same payable prize as the Runner's pressure
            // search. Group only captures with no additional payment.
            let Some((0, value)) = self.attack_stake(site, id) else {
                partial = true;
                return;
            };
            let stake = value * copies;
            if stake > largest {
                largest = stake;
                target.id = Some(id);
            }
            total += stake;
        };
        if site.id == "hq" {
            let size = self.hand.len().saturating_sub(1) + later;
            let mass = width.min(size) as f64 / size.max(1) as f64;
            for id in self.hand.iter().filter_map(|p| p.id) {
                add(id, mass);
            }
            if later > 0
                && let Some(id) = self.memory.knowledge.top()
            {
                add(id, mass);
            }
        } else {
            let size = self.view.corp.deck.max(0) as usize;
            let draws = width.min(size.saturating_sub(later));
            let mut random = draws;
            for &id in self
                .memory
                .knowledge
                .depths()
                .iter()
                .skip(later)
                .take(draws)
                .flatten()
            {
                add(id, 1.);
                random -= 1;
            }
            if random > 0 {
                let (size, pool) = self.unseen_pool()?;
                for (id, n) in pool {
                    add(id, f64::from(n) * random as f64 / size.max(1) as f64);
                }
            }
        }
        // If this prize is already safe without ice, no proposed
        // purchase can claim the full value of defending it.
        if total > 0. && self.reveal_risk(site, Layer::Current, 0, later as i64, &target) < 1. {
            return None;
        }
        Some(Prizes {
            total,
            target,
            partial,
        })
    }

    pub(in crate::corp) fn compare_central_walls(
        &self,
        ranks: &[f64],
        first: usize,
    ) -> Option<(usize, f64)> {
        let acts = &self.view.offers;
        let is_wall = |a: &Offer| {
            legal(a)
                && a.kind == "play"
                && a.click_cost <= 1
                && cost(a) == 0
                && printed(a).is_some_and(|p| p.kind == Kind::Ice)
        };
        let a = &acts[first];
        if !is_wall(a) || self.opponent.is_none() || self.clicks == 0 {
            return None;
        }
        let site = a.server.as_deref()?;
        let other = match site {
            "hq" => "rd",
            "rd" => "hq",
            _ => return None,
        };
        let bare = |s: &str| {
            let room = self.server(s);
            room.ice.is_empty() && room.root.is_empty()
        };
        if !bare(site) {
            return None;
        }
        let replace = acts
            .iter()
            .enumerate()
            .filter(|(_, b)| is_wall(b) && b.id != a.id && b.server == a.server)
            .max_by(|(i, _), (j, _)| ranks[*i].total_cmp(&ranks[*j]).then(j.cmp(i)))
            .map(|(i, _)| i);
        // With time for both placements, preserve the selected
        // destination. This model only spends one held ice.
        let switch = if self.clicks == 1 && bare(other) && self.own.is_some() {
            acts.iter()
                .position(|b| is_wall(b) && b.card == a.card && b.server.as_deref() == Some(other))
        } else {
            None
        };
        if replace.is_none() && switch.is_none() {
            return None;
        }
        let price = |i: usize, turn: usize, stake: &Prizes| -> Option<f64> {
            if stake.total <= 0. {
                return Some(0.);
            }
            let offer = &acts[i];
            let ice = self
                .hand
                .iter()
                .find(|p| Some(&p.uid) == offer.card.as_ref())?;
            let room = self.server(offer.server.as_deref()?);
            let spare = self.clicks - 1 + 3 * turn as i64;
            let cash = self.corp_window_at(self.credits, spare, turn).bank(spare);
            if !self.payable_layer(ice, 0)
                || defense::fee(ice) > cash
                || self.breaks_reserve(cash - defense::fee(ice), Some(room))
            {
                return Some(0.);
            }
            let start = Start {
                index: i,
                room,
                first: None,
                layer: Some(ice),
                bank: self.bank(),
            };
            Some(stake.total * (1. - self.lane_risk(start, cash, turn as i64, &stake.target)))
        };
        let prize = self.central_stake(self.server(site), 0)?;
        let base = price(first, 0, &prize)?;
        let mut best = (first, base);
        if !prize.partial
            && let Some(i) = switch
            && let Some(s) = self.central_stake(self.server(other), 0)
        {
            let next = price(i, 0, &s)?;
            if next > best.1 {
                best = (i, next);
            }
        }
        if let Some(i) = replace {
            let now = price(i, 0, &prize)?;
            if now > best.1 {
                best = (i, now);
            } else if best.0 == first && now == base && self.view.corp.deck > 0 {
                // One further turn can fund an unrezable wall, but
                // also an answer. Settle a tie with the delayed
                // attack alone. Do not count today's cards twice.
                let future = self.central_stake(self.server(site), 1)?;
                let improvement = price(i, 1, &future)? - price(first, 1, &future)?;
                if improvement > 0. {
                    best = (i, base + improvement / 2.);
                }
            }
        }
        (best.0 != first).then_some((best.0, best.1 - base))
    }
}
