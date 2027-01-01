//! A click for a card can dilute a winning steal in HQ. Keep the
//! known prefix separate from the unseen pool when valuing that draw.
use super::*;

impl Seat<'_> {
    /// A visible multi-access engine can convert an unfunded layer into
    /// several agenda chances before we act again. Compare the current
    /// route with restoring that layer or buying one from the legal menu.
    /// Committed scores and an imminent HQ steal have priority.
    #[cfg(test)]
    pub(in crate::corp) fn deny_repeated_access(&self) -> Option<usize> {
        self.cover_repeated_access().map(|(i, _, _)| i)
    }

    pub(in crate::corp) fn cover_repeated_access(&self) -> Option<(usize, f64, f64)> {
        if !self.shared_hard_policy()
            || self.clicks <= 0
            || self.view.servers.iter().any(|s| s.root_contents().any(agenda))
            // Leave the race for a final score to the window planner.
            || self.hand.iter().any(|p| {
                agenda(p) && printed(p).and_then(|f| f.points)
                    .is_some_and(|n| near_win(&self.view.corp, i64::from(n)))
            })
        {
            return None;
        }
        let tools = tools::Tools::new(self);
        let hq = self.server("hq");
        let width = tools.width(hq, tools::Entry::direct(hq), 1, tools.power);
        let prizes: usize = self.hand.iter().filter_map(|p| prize(p.id?, false)).sum();
        let wide_hq = width > 1 || self.growth_value("hq", true) > 0;
        let mut best = None;
        if prizes > 0 && (wide_hq || prizes >= self.needed()) {
            let runs = self.funded_breaches(hq, self.guard(hq, self.credits));
            if runs > 0 {
                let (hit, win) = self.hq_odds(runs, None, None);
                if wide_hq && let Some(i) = self.fund_visible_stop(hq) {
                    best = Some((i, hit, win));
                }
                if win > 0. && best.is_none() {
                    // Leave an exposed game point to the general defense,
                    // dilution and immediate placement plans.
                    return None;
                }
            }
        }

        let rd = self.server("rd");
        let mill = self.arrival_succeeds("rd") && self.rd_trash_program(None).is_some();
        let path = tools::Entry::direct(rd);
        if self.view.corp.deck > 1
            && (mill || tools.grows(rd) || tools.width(rd, path, 1, tools.power) > 1)
        {
            let runs = self.funded_breaches(rd, self.guard(rd, self.credits));
            if runs > 0 {
                let depth = tools.width(rd, path, runs, tools.power);
                let risk = self.rd_risk(depth);
                let (hit, win) = risk.unwrap_or_default();
                if (mill || depth > 1 && (hit > 0. || risk.is_none()))
                    && best.is_none_or(|(_, h, w)| (win, hit) > (w, h))
                    && let Some(i) = self.fund_visible_stop(rd)
                {
                    // With an incomplete registration estimate exposure
                    // from the number of distinct cards reached. Milling
                    // also costs a draw even when no agenda is stolen.
                    let blind = 1. - 0.8_f64.powi(depth.min(6) as i32);
                    return Some((
                        i,
                        risk.map_or(blind, |_| hit) + f64::from(mill as u8) * 0.35,
                        win,
                    ));
                }
            }
        }
        best
    }

    /// Keep each offered install paired with the physical ice and its
    /// current surcharge, including any discount the menu quotes.
    fn central_layers<'a>(
        &'a self,
        site: &'a Server,
    ) -> impl Iterator<Item = (usize, i64, &'a Seen)> {
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(move |(i, a)| {
                if a.kind != OfferKind::Play
                    || !legal(a)
                    || a.server.as_deref() != Some(site.id.as_str())
                    || printed(a)?.kind != Kind::Ice
                {
                    return None;
                }
                let ice = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
                Some((i, cost(a), ice))
            })
    }

    fn fund_visible_stop(&self, site: &Server) -> Option<usize> {
        // Quote one currently available payout and basic credits for
        // the remaining clicks. Take income first when the install
        // surcharge would leave too little to play the operation.
        let income = self
            .view
            .offers
            .iter()
            .enumerate()
            .map(|(i, a)| (i, self.cash_gain(a)))
            .filter(|(_, gain)| *gain > 0)
            .max_by_key(|&(_, gain)| gain);
        let bank = |spare: i64| {
            self.credits
                + if spare == 0 {
                    0
                } else {
                    income.map_or(0, |(_, gain)| gain + spare - 1)
                }
        };
        let mut best = None;
        if let Some((i, _)) = income {
            let paid = self.coverage_after(site, bank(self.clicks), None);
            if paid.stop {
                best = Some((paid.paid, i));
            }
        }
        for (i, price, ice) in self.central_layers(site) {
            let paid = self.coverage_after(site, bank(self.clicks - 1) - price, Some(ice));
            let spend = price + paid.paid;
            if paid.stop && best.is_none_or(|(other, _)| spend + 1 < other) {
                let first = if spend > self.credits { income?.0 } else { i };
                best = Some((spend + 1, first));
            }
        }
        best.map(|(_, i)| i)
    }

    /// Spending an entire turn scoring a small agenda can strand a
    /// profitable operation, then consume the next turn earning back
    /// its play cost. Reverse the order when we can pay for a central
    /// defense as well as the same ordinary score next turn.
    pub(in crate::corp) fn income_before_score(&self, line: &score::Line<'_>) -> Option<usize> {
        if !self.shared_hard_policy()
            || !line.installing
            || line.wins
            || self.view.corp.deck <= 1
            || self.clicks != 3
        {
            return None;
        }
        let target = self.hand.iter().find(|p| p.uid == line.target)?;
        let id = target.id?;
        if id.card().points != Some(1)
            || left(target) != 2
            || self.score_opportunity(target) > 0
            || rules(target).is_some_and(|d| d.requirement.is_some() || !d.abilities.is_empty())
            || self
                .hand
                .iter()
                .filter_map(|p| prize(p.id?, false))
                .sum::<usize>()
                >= self.needed()
        {
            return None;
        }
        let after = schedule::Bank {
            credits: line.remaining_bank,
            clicks: 0,
            ..self.bank()
        }
        .scored(id, 0);
        let floor = after.credits + after.clicks + self.start_income();
        let (income, gain) = self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == OfferKind::Play && cost(a) >= floor + 2)
            .map(|(i, a)| (i, self.cash_gain(a)))
            .filter(|(_, gain)| *gain > 1)
            .max_by_key(|(_, gain)| *gain)?;
        let available = self.credits + gain - left(target);
        for name in ["hq", "rd"] {
            let site = self.server(name);
            let before = self.guard(site, after.credits);
            if self.funded_breaches(site, before) == 0 {
                continue;
            }
            let useful = |wall: defense::Guard| wall.stop || wall.tax > before.tax + 1.;
            if useful(self.coverage_after(site, available, None))
                || self.central_layers(site).any(|(_, fee, ice)| {
                    useful(self.coverage_after(site, available - fee, Some(ice)))
                })
            {
                return Some(income);
            }
        }
        None
    }

    fn hq_win(&self, wall: defense::Guard, removed: Option<&Seen>, drawn: Option<usize>) -> f64 {
        let hq = self.server("hq");
        let runs = self.funded_breaches(hq, wall);
        if runs != 0 {
            return self.hq_odds(runs, removed, drawn).1;
        }
        // A face-down grip is a probability, never a known breaker.
        // Pay once for the strongest useful program the Runner may have.
        let Some(list) = self.opponent else { return 0. };
        if !wall.stop && wall.forced_clicks == 0 {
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
                || self.grip_install(id).space() < 0
            {
                continue;
            }
            let Some((setup, paid)) = self.opening_install_price(id, None, None) else {
                continue;
            };
            if setup > self.contest_bank(2) {
                continue;
            }
            let tool = self.grip_install(id).program(hq);
            let route = self.with_payment(&paid, |s| {
                s.price_defense(hq, self.credits, defense::Layer::Current, Some(&tool))
            });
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

    pub(in crate::corp) fn dilution(&self, wall: defense::Guard) -> Option<f64> {
        Some(self.hq_win(wall, None, None) - self.drawn_win(wall)?)
    }

    pub(in crate::corp) fn keep_cover(&self, best: &Offer, score: f64) -> Option<usize> {
        let c = &self.view.corp;
        if self.opponent.is_none()
            || self.clicks != 1
            || self.credits < 5
            || score >= 7.5
            || self.hand.len() as i64 > c.limit
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
            || !self.hand.iter().any(|p| {
                p.id.and_then(|id| prize(id, false))
                    .is_some_and(|n| n >= self.needed())
            })
        {
            return None;
        }
        let ice = match best.kind {
            OfferKind::Play
                if !matches!(best.server.as_deref(), Some("hq" | "archives") | None)
                    && printed(best)?.kind == Kind::Ice =>
            {
                Some(
                    self.hand
                        .iter()
                        .find(|p| Some(&p.uid) == best.card.as_ref())?,
                )
            }
            OfferKind::Credit => None,
            _ => return None,
        };
        let credit = self
            .view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Credit)?;
        let draw = self.view.offers.iter().position(|a| {
            a.kind == OfferKind::Draw && (self.hand.len() as i64) < c.limit && c.deck > 3
        });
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
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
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
