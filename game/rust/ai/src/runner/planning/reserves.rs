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
    fn crossing_cost(&self, site: &Server, layers: &[Seen]) -> Option<Spend> {
        self.price_inner(site, layers, false)
    }

    fn price_inner(&self, site: &Server, layers: &[Seen], accept_damage: bool) -> Option<Spend> {
        let mut spend = Spend::default();
        for ice in layers {
            if !ice.rezzed {
                return None;
            }
            // The root toll and damage on passing survive a paid break.
            spend.credits += tolls::passing(site);
            spend.cards += tolls::layer_damage(ice);
            let mut pass = self.encounter_cost(ice, None, true, None)?;
            // If all the damage rows can be bought off, fund them before
            // paying a steal fee, rather than counting the same grip twice.
            if pass.cards > 0
                && let Some(price) = Self::damage_toll(ice)
            {
                pass.credits += price;
                pass.cards = 0;
            }
            // If a full click break is out of reach, the stops can
            // still be paid when the remaining damage is survivable.
            if accept_damage && pass.clicks > 0 {
                let safe_hits = ice
                    .subs
                    .iter()
                    .filter(|r| {
                        r.unresolved()
                            && !r.effect.safe_to_fire
                            && r.effect.damage.is_some()
                            && r.effect.end.is_none()
                            && !r.effect.no_steal
                            && !r.loses_clicks
                    })
                    .count();
                let remaining = self.breaks_needed(ice).saturating_sub(safe_hits);
                if safe_hits > 0
                    && let Some((clicks, 0)) = self.native_break(ice, remaining)
                {
                    pass.clicks = clicks;
                    pass.cards += self.unbroken_damage(ice);
                }
            }
            spend.credits += pass.credits;
            spend.cards += pass.cards;
            spend.clicks += pass.clicks;
        }
        Some(spend)
    }

    /// After buying the outer stops, keep the clicks needed to cross the
    /// remaining revealed layers before buying off incidental effects.
    pub(crate) fn reserve_inner_clicks(&self, ice: &Seen, cost: i64) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        if self.level != ARCHITECT
            || run.temporary
            || ice.subs.iter().any(|row| {
                row.unresolved()
                    && (row.effect.end.is_some()
                        || row.effect.no_steal
                        || row.effect.no_spend
                        || row.loses_clicks)
            })
        {
            return false;
        }
        let site = self.server(&run.server);
        let mut cash = self.view.runner.credits + run.credits;
        if ice
            .subs
            .iter()
            .any(|r| r.unresolved() && r.effect.damage.is_some())
        {
            let Some(price) = super::super::trace_passage::TraceBudget::new(self, site)
                .and_then(|mut t| t.pay_damage_trace(ice))
            else {
                return false;
            };
            cash -= price;
        }
        self.needs_inner_clicks(site, ice, cost, cash, self.clicks, self.hand.len() as i64)
    }

    pub(in crate::runner) fn needs_inner_clicks(
        &self,
        site: &Server,
        ice: &Seen,
        cost: i64,
        cash: i64,
        clicks: i64,
        grip: i64,
    ) -> bool {
        let Some(index) = site.ice.iter().position(|p| p.uid == ice.uid) else {
            return false;
        };
        if index == 0 {
            return false;
        }
        [false, true]
            .into_iter()
            .filter_map(|accept| self.price_inner(site, &site.ice[..index], accept))
            .find(|inner| inner.affordable(cash, clicks, grip))
            .is_some_and(|inner| inner.clicks > clicks - cost)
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
        let Some(price) = self.row_price(ice).filter(|&p| p > 0 && p <= cash) else {
            return false;
        };
        let site = self.server(&run.server);
        let Some(index) = site.ice.iter().position(|p| p.uid == ice.uid) else {
            return false;
        };
        let Some(inner) = self.crossing_cost(site, &site.ice[..index]) else {
            return false;
        };
        let credits = cash - inner.credits - tolls::passing(site);
        let clicks = self.clicks - inner.clicks;
        let hand = self.hand.len() as i64 - inner.cards - tolls::layer_damage(ice);
        if need <= 0 || clicks < need || credits < 0 || hand < 0 {
            return false;
        }
        let advantage = |id| {
            let cost = self.steal_cost(site, id);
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
                .position(|a| a.kind == OfferKind::Play && rules(a).is_some_and(host))
        {
            return Some(i);
        }
        if self.view.phase == "action" {
            return self
                .view
                .offers
                .iter()
                .position(|a| a.kind == OfferKind::Ability && rules(a).is_some_and(host));
        }
        let focus = self.view.focus.as_ref()?;
        if !host(rules(focus)?) {
            return None;
        }
        let prize = self.view.accessing.as_ref()?;
        let id = prize.id?;
        let run = self.view.run.as_ref()?;
        let site = self.server(self.view.access_server.as_deref().unwrap_or(&run.server));
        let agenda = prize::Agenda::candidate(self, site, id);
        // Hosting is offered after paying to reveal this card, before
        // the Corp's access effects. Only the hit and theft remain.
        let hold = self
            .quote_agenda(site, agenda, prizes::SiteTax::active(site), false)
            .is_none_or(|price| {
                let spend = price.after_reveal();
                let cash = self.view.runner.credits + run.credits;
                let expensive = spend != Spend::default() || self.first_agenda_damage() > 0;
                !spend.affordable(cash, self.clicks, self.hand.len() as i64)
                    || !near_win(&self.view.runner, price.points) && expensive
            });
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
        let payable = |id: PrintId| {
            self.projected_trash_price(id, Some(site))
                .is_some_and(|n| n <= cash)
        };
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
            if a.kind != OfferKind::Run || a.id.is_some() {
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
            let Some(route) = self.crossing_cost(site, &site.ice) else {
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
                let Some(credit) = self
                    .view
                    .offers
                    .iter()
                    .position(|a| a.kind == OfferKind::Credit)
                else {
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
