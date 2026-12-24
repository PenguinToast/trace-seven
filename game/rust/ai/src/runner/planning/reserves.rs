//! A paid break and a click break leave different choices at access.
//! Compare complete, payable steals, using the same remaining layers,
//! Runner-visible cards and alternative payments in both forecasts.
use super::*;

impl Spend {
    fn affordable(self, credits: i64, clicks: i64, grip: i64) -> bool {
        self.credits <= credits && self.clicks <= clicks && self.cards <= grip
    }
}

impl Seat<'_> {
    fn crossing_cost(&self, layers: &[Seen]) -> Option<Spend> {
        let mut spend = Spend::default();
        for ice in layers {
            if !ice.rezzed {
                return None;
            }
            let mut pass = self.cross_layer(ice, None, true)?;
            // If all the damage rows can be bought off, fund them before
            // paying a steal fee, rather than counting the same grip twice.
            if pass.cards > 0
                && let Some(price) = ice
                    .subs
                    .iter()
                    .filter(|s| !s.broken && !s.fired && s.effect.damage.is_some())
                    .map(|s| s.effect.pay_instead)
                    .sum::<Option<i64>>()
            {
                pass.credits += price;
                pass.cards = 0;
            }
            spend.credits += pass.credits;
            spend.cards += pass.cards;
            spend.clicks += pass.clicks;
        }
        Some(spend)
    }

    /// Keep enough for a known inner stop when paying for every damage
    /// row would strand the run. Re-quote the remaining rows after each
    /// activation. A possible steal never justifies a known flatline.
    pub(in crate::runner) fn reserve_inner_passage(&self) -> Option<usize> {
        use trace7_rules::observation::row::Passage;
        self.opponent?;
        let v = self.view;
        let run = v.run.as_ref()?;
        if v.phase != "encounter-ice"
            || !near_win(&v.runner, 3)
            || run.no_access
            || run.no_steal
            || run.no_spend
            || run.temporary
        {
            return None;
        }
        let current = run.ice.as_ref()?;
        let site = self.server(&run.server);
        let index = site.ice.iter().position(|p| p.uid == current.uid)?;
        let inner = &site.ice[..index];
        if !inner.iter().any(|ice| {
            ice.rezzed
                && ice
                    .subs
                    .iter()
                    .any(|row| row.unresolved() && row.effect.end == Some("run"))
        }) {
            return None;
        }
        let mut hits = Vec::new();
        for row in current.subs.iter().filter(|row| row.unresolved()) {
            match row.passage {
                Passage::Damage {
                    amount,
                    requires: None,
                    ..
                } if !row.effect.core => {
                    hits.push(i64::from(amount));
                }
                _ => return None,
            }
        }
        let crossing = self.crossing_cost(inner)?;
        let available = self.current_break_budget()? - crossing.credits;
        if hits.is_empty()
            || available < 0
            || crossing.clicks > self.clicks
            || crossing.credits == 0
        {
            return None;
        }
        if v.offers
            .iter()
            .any(|a| a.auto_break && cost(a) <= available)
        {
            return None;
        }
        let mut best = None;
        for (i, action) in v.offers.iter().enumerate() {
            let Some(q) = action.break_quote.as_deref() else {
                continue;
            };
            if q.ice != current.uid || q.rate.grip > 0 || q.rate.clicks > 0 || action.auto_break {
                continue;
            }
            for count in (1..=q.max.min(q.eligible.len()).min(hits.len())).rev() {
                let Some(payment) = q.cost(&q.eligible[..count]) else {
                    continue;
                };
                if i64::from(payment.credits) <= available {
                    best = best.max(Some((count, -payment.credits, std::cmp::Reverse(i))));
                    break;
                }
            }
        }
        let rows = best.map_or(0, |t| t.0);
        // The subroutine picker is a separate decision and may choose
        // different rows. Reserve grip for the worst surviving subset.
        hits.sort_unstable_by(|a, b| b.cmp(a));
        let damage = hits[..hits.len() - rows].iter().sum::<i64>();
        let grip = self.hand.len() as i64 - crossing.cards - damage;
        if grip < self.known_access_damage(site)
            || self.central_danger(&site.id, grip).is_some()
            || self.ambush_shortfall(site, grip)
        {
            return None;
        }
        best.map(|(_, _, std::cmp::Reverse(i))| i)
            .or_else(|| v.offers.iter().position(|a| a.kind == "continue"))
    }

    pub(crate) fn click_to_keep_steal(&self, ice: &Seen) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        let Some(list) = self.opponent else {
            return false;
        };
        if self.level != ARCHITECT
            || run.no_access
            || run.no_steal
            || run.no_spend
            || run.temporary
            || !ice
                .subs
                .iter()
                .filter(|r| !r.broken && !r.fired)
                .all(|r| r.effect.end == Some("run"))
        {
            return false;
        }
        let Some((need, 0)) = printed_break(ice, &self.view.runner) else {
            return false;
        };
        let cash = self.view.runner.credits + run.credits;
        let Some(price) = self.route_price(ice).filter(|&p| p > 0 && p <= cash) else {
            return false;
        };
        let site = self.server(&run.server);
        let Some(index) = site.ice.iter().position(|p| p.uid == ice.uid) else {
            return false;
        };
        let Some(inner) = self.crossing_cost(&site.ice[..index]) else {
            return false;
        };
        let credits = cash - inner.credits;
        let clicks = self.clicks - inner.clicks;
        let hand = self.hand.len() as i64 - inner.cards;
        if need <= 0 || clicks < need || credits < 0 || hand < 0 {
            return false;
        }
        let advantage = |id| {
            let cost = self.steal_cost(site, Some(id));
            if cost.points <= 0 {
                return 0;
            }
            let cheap = cost.spend.affordable(credits, clicks - need, hand);
            let paid = cost.spend.affordable(credits - price, clicks, hand);
            i64::from(cheap) - i64::from(paid)
        };
        let known = match run.server.as_str() {
            "rd" => self.memory.knowledge.prefix().next(),
            "hq" if self.view.corp.hand_size == 1 => self.memory.knowledge.known_hq().next(),
            _ => site
                .root
                .iter()
                .filter_map(|p| {
                    p.print()
                        .or_else(|| self.memory.knowledge.known_root(&p.uid))
                })
                .find(|p| p.card().kind == Kind::Agenda),
        };
        if let Some(id) = known {
            return advantage(id) > 0;
        }
        let central = matches!(site.id.as_str(), "rd" | "hq" | "archives");
        if !central && !site.root.iter().any(|p| p.print().is_none()) {
            return false;
        }
        let mut unseen = 0;
        let mut gain = 0;
        for &id in list.keys() {
            if !central && !matches!(id.card().kind, Kind::Agenda | Kind::Asset | Kind::Upgrade) {
                continue;
            }
            let n = i64::from(self.memory.knowledge.copies(self.opponent, id));
            unseen += n;
            if n > 0 && id.card().kind == Kind::Agenda {
                gain += n * advantage(id);
            }
        }
        if central {
            // Ordinary credits are retained at the end of the run. A
            // temporary balance only matters for an identified prize.
            let bank = self.view.runner.credits;
            gain > 0 && 2 * (bank.min(credits) - bank.min(credits - price)) >= 3 * need
        } else {
            gain > 0 && gain * 5 >= unseen
        }
    }

    /// A hosted agenda avoids every steal cost but requires a second
    /// action. Always prefer an immediate, payable win.
    pub(crate) fn agenda_host(&self) -> Option<usize> {
        let host = Self::agenda_host_card;
        if self.view.phase == "action"
            && self.level == ARCHITECT
            && self.host_value() > 0
            && !self.rig().any(|p| rules(p).is_some_and(host))
            && let Some(i) = self
                .view
                .offers
                .iter()
                .position(|a| a.kind == "play" && rules(a).is_some_and(host))
        {
            return Some(i);
        }
        if self.view.phase == "action" {
            return self
                .view
                .offers
                .iter()
                .position(|a| a.kind == "ability" && rules(a).is_some_and(host));
        }
        let focus = self.view.focus.as_ref()?;
        if !host(rules(focus)?) {
            return None;
        }
        let prize = self.view.accessing.as_ref()?;
        let id = prize.id?;
        let site = self.server(&self.view.run.as_ref()?.server);
        let price = self.steal_cost(site, Some(id));
        let cash = self.view.runner.credits + self.view.run.as_ref()?.credits;
        let wins = near_win(&self.view.runner, price.points);
        let spend = price.spend;
        let expensive = spend.credits > 0
            || spend.clicks > 0
            || spend.cards > 0
            || self.first_agenda_damage() > 0;
        let hold =
            !spend.affordable(cash, self.clicks, self.hand.len() as i64) || !wins && expensive;
        self.view.offers.iter().position(|a| a.answer == Some(hold))
    }
}

fn discount(id: PrintId) -> i64 {
    definition(id)
        .into_iter()
        .flat_map(|d| d.modifiers)
        .filter_map(|m| match m {
            Modifier::AdvancementHere(n) if *n < 0 => Some(-i64::from(*n)),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}
fn local_discount(id: PrintId) -> bool {
    discount(id) > 0
}

impl Seat<'_> {
    /// Weight a hidden grid by the fraction of remaining points it can
    /// move into the Corp's next install-and-score window.
    pub(in crate::runner) fn score_denial(&self, site: &Server, cash: i64) -> f64 {
        let Some(list) = self.opponent else { return 0. };
        let payable = |id: PrintId| id.card().trash.is_some_and(|n| i64::from(n) <= cash);
        if site.root.iter().any(|p| {
            p.print().is_some_and(|id| {
                local_discount(id) && self.trash_price(p, id, true).is_some_and(|fee| fee <= cash)
            })
        }) {
            return 12.;
        }
        if site
            .root
            .iter()
            .any(|p| p.print().is_none() && p.counters.advancement > 0)
        {
            return 0.;
        }
        let remaining = || {
            list.keys()
                .copied()
                .map(|p| (p, i64::from(self.memory.knowledge.copies(Some(list), p))))
        };
        let mut roots = 0;
        let mut points = 0;
        let mut denied = 0;
        for (id, n) in remaining().filter(|(_, n)| *n > 0) {
            let card = id.card();
            match card.kind {
                Kind::Asset | Kind::Upgrade => roots += n,
                Kind::Agenda => {
                    let weight = n * i64::from(card.points.unwrap_or_default());
                    points += weight;
                    if let Some(required) = card.advancement.filter(|a| *a > 2) {
                        let need = i64::from(required) - 2;
                        denied += weight
                            * remaining()
                                .filter(|(id, n)| *n > 0 && payable(*id) && discount(*id) >= need)
                                .map(|(_, n)| n)
                                .sum::<i64>();
                    }
                }
                _ => {}
            }
        }
        if roots == 0 || points == 0 {
            0.
        } else {
            12. * denied as f64 / (roots * points) as f64
        }
    }
    /// A discount stays on the table across scores. When the only
    /// alternative to a prize is this upgrade, fund both outcomes.
    pub(in crate::runner) fn disrupt_grid(&self) -> Option<usize> {
        let list = self.opponent?;
        for (index, a) in self.view.offers.iter().enumerate() {
            if a.kind != "run" || a.id.is_some() {
                continue;
            }
            let Some(name) = a.server.as_deref() else {
                continue;
            };
            if matches!(name, "rd" | "hq" | "archives") {
                continue;
            }
            let site = self.server(name);
            let [root] = site.root.as_slice() else {
                continue;
            };
            if root.suppressed || root.counters.advancement != 0 {
                continue;
            }
            let known = root
                .print()
                .or_else(|| self.memory.knowledge.known_root(&root.uid));
            let price = if let Some(id) = known {
                if !local_discount(id) {
                    continue;
                }
                self.trash_price(root, id, true)
            } else {
                let possible = || {
                    list.keys().copied().filter(|id| {
                        matches!(id.card().kind, Kind::Asset | Kind::Upgrade)
                            && self.memory.knowledge.copies(self.opponent, *id) > 0
                    })
                };
                if possible().any(|id| !local_discount(id)) {
                    continue;
                }
                possible()
                    .filter_map(|id| self.trash_price(root, id, true))
                    .max()
            };
            let Some(trash) = price else { continue };
            let Some(route) = self.crossing_cost(&site.ice) else {
                continue;
            };
            if route.cards > self.hand.len() as i64 {
                continue;
            }
            let needed = trash + route.credits + cost(a) - self.credits;
            let spare = self.clicks - a.click_cost.max(1) - route.clicks;
            if spare < 0 {
                continue;
            }
            if needed > 0 {
                let Some(credit) = self.view.offers.iter().position(|a| a.kind == "credit") else {
                    continue;
                };
                // Use the same repeatable, unconditional income as the
                // executed setup click. Finite payments can't be multiplied.
                let source = self.better_income(credit);
                let per_click = source
                    .and_then(|k| self.view.offers[k].direct_ability())
                    .map_or(1, |a| a.economy(0).credits);
                if spare * per_click >= needed {
                    return Some(source.unwrap_or(credit));
                }
                continue;
            }
            return Some(index);
        }
        None
    }
}
