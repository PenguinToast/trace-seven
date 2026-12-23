//! A click for a card can dilute a winning steal in HQ. Keep the
//! known prefix separate from the unseen pool when valuing that draw.
use super::*;

impl Seat<'_> {
    fn hq_win(&self, wall: defense::Guard, removed: Option<&Seen>, drawn: Option<usize>) -> f64 {
        let hq = self.server("hq");
        let runs = self.funded_breaches(hq, wall);
        if runs != 0 {
            return self.hq_odds(runs, removed, drawn).1;
        }
        // A face-down grip is a probability, never a known breaker.
        // Pay once for the strongest useful program the Runner may have.
        let Some(list) = self.opponent else { return 0. };
        if !wall.stop && !wall.click_required {
            return 0.;
        }
        let r = &self.view.runner;
        if r.hand_size == 0 {
            return 0.;
        }
        let mut alternatives = Vec::new();
        let mut floor: f64 = 0.;
        for &id in list.keys() {
            if definition(id).is_none_or(|d| d.breaker.is_none())
                || i64::from(id.card().memory.unwrap_or_default()) > r.max_memory - r.memory
            {
                continue;
            }
            let setup = i64::from(id.card().cost.unwrap_or_default());
            if setup > self.contest_bank(2) {
                continue;
            }
            let tool = Seen {
                id: Some(id),
                installed_this_turn: true,
                ..Default::default()
            };
            let route = self.price_defense(hq, self.credits, defense::Layer::Current, Some(&tool));
            let count = self.breaches_after_install(hq, route, Some(setup));
            if count == 0 {
                continue;
            }
            let win = self.hq_odds(count, removed, drawn).1;
            if self.memory.knowledge.held(id.name()) {
                floor = floor.max(win)
            } else {
                alternatives.push((
                    win,
                    self.memory.knowledge.possible(self.opponent, id.name()) as usize,
                ));
            }
        }
        alternatives.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let mut chance = 0.;
        let mut copies = 0;
        let mut expected = floor;
        for (win, n) in alternatives {
            if win <= floor {
                break;
            }
            copies += n;
            let total = r.hand_size + r.deck.max(0) as usize;
            let next = horizon::sample(total, copies, r.hand_size as f64);
            expected += (win - floor) * (next - chance);
            chance = next;
        }
        expected
    }

    fn drawn_win(&self, wall: defense::Guard) -> Option<f64> {
        let risk = |points| self.hq_win(wall, None, Some(points));
        if let Some(top) = self.memory.knowledge.top() {
            return Some(risk(prize(top, false).unwrap_or_default()));
        }
        let mut pool = self.remaining_corp_deck()?;
        let mut unseen = self.view.corp.deck;
        for id in self.memory.knowledge.depths().iter().flatten() {
            let n = pool.get_mut(id)?;
            *n = n.checked_sub(1)?;
            unseen -= 1;
        }
        if unseen <= 0 {
            return None;
        }
        let blank = risk(0);
        let mut total = blank;
        for (id, n) in pool {
            if n > 0
                && let Some(points) = prize(id, false)
            {
                total += f64::from(n) / unseen as f64 * (risk(points) - blank);
            }
        }
        Some(total)
    }

    pub(in crate::corp) fn keep_cover(&self, best: &Offer, score: f64) -> Option<usize> {
        let c = &self.view.corp;
        if self.opponent.is_none()
            || self.clicks != 1
            || self.credits < 5
            || score >= 7.5
            || self.hand.len() as i64 > c.limit
            || self.view.servers.iter().any(|s| s.root.iter().any(agenda))
            || !self.hand.iter().any(|p| {
                p.id.and_then(|id| prize(id, false))
                    .is_some_and(|n| n >= self.needed())
            })
        {
            return None;
        }
        let ice = match best.kind {
            "play"
                if !matches!(best.server.as_deref(), Some("hq" | "archives") | None)
                    && printed(best)?.kind == Kind::Ice =>
            {
                Some(
                    self.hand
                        .iter()
                        .find(|p| Some(&p.uid) == best.card.as_ref())?,
                )
            }
            "credit" => None,
            _ => return None,
        };
        let credit = self.view.offers.iter().position(|a| a.kind == "credit")?;
        let draw = self
            .view
            .offers
            .iter()
            .position(|a| a.kind == "draw" && (self.hand.len() as i64) < c.limit && c.deck > 3);
        let hq = self.server("hq");
        let wall = self.guard(hq, self.credits);
        if self.hq_win(wall, None, None) < 0.15 {
            return None;
        }
        let funded = self.hq_win(self.guard(hq, self.credits + 1), None, None);
        let current = if ice.is_some() {
            self.hq_win(wall, ice, None)
        } else {
            funded
        };
        let known = self.memory.knowledge.depths();
        let exposes = known
            .get(1)
            .and_then(|&p| p)
            .is_some_and(|id| prize(id, false).is_some())
            && !self.guard(self.server("rd"), self.credits).stop;
        let expected = if draw.is_some() && funded > 0. && !exposes {
            self.drawn_win(wall).unwrap_or(1.)
        } else {
            1.
        };
        let take_draw = funded - expected >= 0.02;
        let relief = current - if take_draw { expected } else { funded };
        if relief < if ice.is_some() { 0.04 } else { 0.02 } {
            return None;
        }
        if let Some(ice) = ice
            && best.server.as_deref() == Some("rd")
        {
            let rd = self.server("rd");
            let before = self.central_odds(rd, self.guard(rd, self.credits), None)?.1;
            let after = self.coverage_after(rd, self.credits - rd.ice.len() as i64, Some(ice));
            if before - self.central_odds(rd, after, Some(ice))?.1 >= relief {
                return None;
            }
        }
        if take_draw { draw } else { Some(credit) }
    }

    pub(in crate::corp) fn exposes_hq(&self) -> bool {
        if self.opponent.is_none()
            || self.hand.iter().filter(agenda).count() < 2
            || self.view.servers.iter().any(|s| s.root.iter().any(agenda))
        {
            return false;
        }
        let hq = self.server("hq");
        let risk = self.hq_win(self.guard(hq, self.credits), None, None);
        risk >= 0.75
            && !self
                .hand
                .iter()
                .filter(|p| printed(*p).is_some_and(|c| c.kind == Kind::Ice))
                .any(|p| {
                    let wall = self.coverage_after(hq, self.credits - hq.ice.len() as i64, Some(p));
                    self.hq_win(wall, Some(p), None) < risk
                })
    }
}
