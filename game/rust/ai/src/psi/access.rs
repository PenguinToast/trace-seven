use super::*;
use crate::encounter::LayerCost;
use crate::runner::RouteFunds;
use trace7_rules::cards::combat::AccessSite;

#[derive(Default)]
pub(crate) struct Taxes {
    pub(crate) pool: i64,
    pub(crate) clicks: i64,
    pub(crate) grip: i64,
    pub(crate) points: i64,
    pub(crate) advancement: i64,
}

impl Taxes {
    /// Forecast a fresh agenda from public information. At the actual
    /// decision the rules quote the physical copy, including its counters.
    pub(crate) fn steal_points(&self, id: PrintId, origin: AccessSite, suppressed: bool) -> i64 {
        let points = prizes::entry_points(
            id,
            trace7_rules::Side::Runner,
            origin == AccessSite::Archives,
            suppressed,
        );
        i64::from(points) - self.points
    }
}

#[derive(Default)]
pub(super) struct Obstacle {
    pub(super) paid: i64,
    pub(super) risk: f64,
    pub(super) lethal: bool,
}

impl Seat<'_> {
    pub(crate) fn steal_taxes(&self, site: &Server) -> Taxes {
        self.taxes_with_local(prizes::SiteTax::active(site))
    }

    pub(crate) fn taxes_with_local(&self, local: prizes::SiteTax) -> Taxes {
        let mut tax = Taxes {
            pool: local.credits,
            clicks: local.clicks,
            grip: local.grip + local.net,
            ..Default::default()
        };
        let cards = self
            .view
            .servers
            .iter()
            .flat_map(|site| site.root.iter().filter(|p| p.rezzed))
            .chain(&self.view.corp.scored)
            .chain(self.rig())
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .chain(self.view.corp.active_current)
            .chain(self.view.runner.active_current);
        for modifier in cards.filter_map(definition).flat_map(|d| d.modifiers) {
            match *modifier {
                Modifier::StealTax(n) => tax.pool += i64::from(n),
                Modifier::StealTaxPerAdvancement(n) => tax.advancement += i64::from(n),
                Modifier::RunnerPointTax(n) => tax.points += i64::from(n),
                _ => (),
            }
        }
        tax
    }

    fn can_avoid(&self) -> bool {
        self.rig()
            .any(|f| !f.suppressed && rules(f).is_some_and(|d| d.prevention.is_some()))
    }

    /// Value only disclosed prints. Even a registered deck does not associate
    /// a particular unknown root or the opponent's grip slot with a card.
    pub(super) fn access_value(
        &self,
        site: &Server,
        credits: i64,
        source: &str,
        only: bool,
    ) -> Outcome {
        let v = self.view;
        if v.run.as_ref().is_some_and(|r| r.no_access) {
            return Value(0.);
        }
        let c = &v.corp;
        let r = &v.runner;
        let hq = site.id == "hq";
        let rd = site.id == "rd";
        let archives = site.id == "archives";
        let central = !only && ((hq && c.hand_size > 0) || (rd && c.deck > 0));
        let single = if central && hq && c.hand_size == 1 {
            if self.corp() {
                self.hand.first().and_then(Visible::print)
            } else {
                c.visible_hand.first().and_then(Visible::print).or_else(|| {
                    self.opponent?
                        .keys()
                        .copied()
                        .find(|p| self.memory.knowledge.held(p.name()))
                })
            }
        } else if central && rd && !v.run_bottom_access {
            self.memory.knowledge.top()
        } else {
            None
        };
        let roots = site.root.iter().filter(|f| (f.uid == source) == only);
        let archived = c.discard.iter().filter(|_| archives && !only);
        let total = roots.clone().count() + archived.clone().count() + usize::from(central);
        let top = Seen {
            id: single,
            ..Seen::default()
        };
        let fees = self.steal_taxes(site);
        let credits = credits - self.root_entry_fee(site);
        if credits < 0 {
            return Value(0.);
        }
        let no_steal = v.run.as_ref().is_some_and(|r| r.no_steal);
        let mut value = 0.;
        let mut unknown = false;
        for (p, installed) in roots
            .map(|f| (f, true))
            .chain(archived.map(|f| (f, false)))
            .chain(single.map(|_| (&top, false)))
        {
            let Some(id) = p
                .print()
                .or_else(|| self.memory.knowledge.known_root(&p.uid))
            else {
                unknown |= installed;
                continue;
            };
            let Some(rule) = definition(id) else { continue };
            let card = id.card();
            let adv = p.counters.advancement;
            let place = if installed {
                AccessSite::Installed
            } else {
                AccessSite::pile(&site.id)
            };
            let hit = rule.ambush(place).filter(|_| !p.suppressed);
            let damage = hit
                .and_then(|h| h.affordable_damage(c.credits, adv))
                .unwrap_or_default();
            let mandatory = hit.is_some_and(|h| h.cost == 0);
            let bonus = rule
                .ai
                .iter()
                .find_map(|hint| match *hint {
                    Hint::TrashPoints(n) => Some(i64::from(n)),
                    _ => None,
                })
                .unwrap_or_default();
            if damage > r.hand_size as i64 {
                if total == 1 && mandatory && !self.can_avoid() {
                    return Flatline;
                }
                continue;
            }
            if card.kind == Kind::Agenda {
                if no_steal
                    || !p.suppressed && self.steal_rig_shortfall(rule) > 0
                    || credits < fees.pool + adv * fees.advancement + i64::from(rule.steal_fee)
                    || r.clicks < fees.clicks + i64::from(rule.steal_clicks)
                    || (r.hand_size as i64) < damage + fees.grip + crate::prizes::steal_cards(rule)
                {
                    continue;
                }
                let points = fees.steal_points(id, place, p.suppressed);
                let contested =
                    !installed && stakes(id) == Some(Stakes::StealUninstalled) && c.credits > 0;
                if !contested && near_win(r, points) {
                    return Win;
                }
                value += if near_win(c, i64::from(card.points.unwrap_or_default())) {
                    20.
                } else {
                    4. * points as f64
                };
            } else if (installed || !archives)
                && card.trash.is_some_and(|n| i64::from(n) <= credits)
            {
                if near_win(r, bonus) {
                    return Win;
                }
                value += 2.;
            }
        }
        if only || single.is_some() || no_steal || credits < fees.pool {
            return Value(value);
        }
        let pressure = r.points.max(c.points) >= 4;
        if central {
            value += if pressure { 6. } else { 3. };
        } else if !hq && !rd && !archives && unknown {
            value += 1. + if pressure { 9. } else { 4. };
        }
        Value(value)
    }

    pub(super) fn contest_value(&self, site: &Server, funds: i64, source: &str) -> Outcome {
        match self.access_value(site, funds, source, false) {
            Flatline => Value(0.), // still able to abandon the breach
            result => result,
        }
    }

    pub(super) fn obstacle(&self, ice: &[Seen], credits: i64, forced: bool) -> Obstacle {
        let mut cost = Obstacle::default();
        // The post-bid balance already includes ordinary run accounts.
        // Credits spent on the bid or an earlier toll cannot power a pump.
        let pool = if self.view.psi.as_ref().is_some_and(|p| p.pool_locked) {
            0
        } else {
            self.view.runner.credits.min(credits)
        };
        let held = self.view.run.as_ref().map_or_else(Default::default, |run| {
            self.runner_funds(self.server(&run.server)).program
        });
        let mut funds = RouteFunds::new(pool, credits - pool, held);
        let stopped = || Obstacle {
            risk: f64::INFINITY,
            paid: credits + 1,
            lethal: false,
        };
        let grip = self.view.runner.hand_size as i64;
        for f in ice.iter().rev() {
            if !f.rezzed || f.suppressed || f.id.and_then(stakes) == Some(Stakes::ForceEncounter) {
                continue;
            }
            // A forced or repeated encounter starts again at entry.
            // Inability to pay ends the run before damage can fire.
            let Some(fee) = funds.pay(LayerCost::enter(f)) else {
                return stopped();
            };
            cost.paid += fee;
            cost.risk += fee as f64;
            let price = self.funded_rows(f, &funds.held);
            let damage = self.unbroken_damage(f);
            if forced
                && damage > grip
                && self
                    .survival_price(f, grip, &funds.held)
                    .is_none_or(|n| n > funds.available())
                && !self.can_avoid()
            {
                return Obstacle {
                    lethal: true,
                    risk: f64::INFINITY,
                    paid: 0,
                };
            }
            let blocks = f
                .subs
                .iter()
                .any(|row| row.effect.end == Some("run") || row.effect.no_steal);
            if blocks {
                let Some(n) = price.and_then(|p| funds.pay(p)) else {
                    return stopped();
                };
                cost.paid += n;
            }
            cost.risk += price.map(LayerCost::total).unwrap_or(damage * 2) as f64;
        }
        cost
    }

    /// The Corp can guarantee a mismatch by bidding more than the
    /// Runner can pay. Program-only credits cannot match that bid.
    pub(crate) fn corp_bid_ceiling(&self, corp: i64) -> i64 {
        let limited = self
            .view
            .runner
            .active_current
            .into_iter()
            .chain(self.view.corp.active_current)
            .filter_map(definition)
            .any(|d| d.modifiers.contains(&Modifier::NoSecretTwo));
        corp.min(if limited { 1 } else { 2 })
    }

    /// Price every known outer stop before a possible forced encounter.
    /// If the Corp can exceed the Runner's highest legal bid, the Runner
    /// must be able to survive the strongest available target at bid zero.
    pub(crate) fn forced_loss(
        &self,
        site: &Server,
        ahead: usize,
        cash: i64,
        temporary: i64,
        grip: i64,
    ) -> bool {
        let layers = &site.ice[..ahead.min(site.ice.len())];
        let forces = |p: &Seen| {
            p.rezzed && !p.suppressed && p.id.and_then(stakes) == Some(Stakes::ForceEncounter)
        };
        if !layers.iter().any(forces) || self.can_avoid() {
            return false;
        }
        let ceiling = self.corp_bid_ceiling(self.view.corp.credits);
        let accounts = self.runner_accounts(site);
        let mut funds = RouteFunds::new(cash, temporary + accounts.ordinary, accounts.program);
        for layer in layers.iter().rev().filter(|p| p.rezzed && !p.suppressed) {
            if funds.pay(LayerCost::enter(layer)).is_none() {
                return false;
            }
            if forces(layer)
                && funds.available() < ceiling
                && self.view.servers.iter().flat_map(|s| &s.ice).any(|p| {
                    let mut forced = funds.clone();
                    p.uid != layer.uid
                        && forced.pay(LayerCost::enter(p)).is_some()
                        && self
                            .survival_price(p, grip, &forced.held)
                            .is_none_or(|n| n > forced.available())
                })
            {
                return true;
            }
            let stops = layer
                .subs
                .iter()
                .filter(|row| row.effect.end == Some("run"))
                .count();
            if stops == 0 {
                continue;
            }
            let strength = layer
                .strength
                .or_else(|| printed(layer)?.strength.map(i64::from))
                .unwrap_or(0);
            let Some(fee) = self
                .rig()
                .filter_map(|p| {
                    let q = self.breaker_quote_at(p, layer, strength, stops)?;
                    Some(LayerCost::ability(layer, p, q))
                })
                .filter(|q| q.eligible(&funds.held))
                .min_by_key(|q| (q.ordinary(&funds.held), q.total()))
            else {
                return false;
            };
            if funds.pay(fee).is_none() {
                return false;
            }
        }
        false
    }

    pub(super) fn redirect_risk(&self, site: &Server, funds: i64) -> f64 {
        let value = self.contest_value(site, funds, "");
        let repeats = site
            .ice
            .iter()
            .any(|p| !p.suppressed && p.id.and_then(stakes) == Some(Stakes::Redirect));
        match value {
            Value(n) => n + if repeats { 0.1 } else { 0. },
            _ => f64::INFINITY,
        }
    }

    pub(crate) fn psi_follow_up(&self, action: &Offer) -> Option<i64> {
        let v = self.view;
        if v.psi.is_some() {
            return None;
        }
        let aim = stakes(v.focus.as_ref()?.id?)?;
        let run = v.run.as_ref()?;
        let site = v.servers.iter().find(|s| s.id == run.server)?;
        let credits = self.runner_funds(site).ordinary;
        match aim {
            Stakes::Redirect => {
                let name = action.server.as_deref().or(action.mode.as_deref())?;
                let target = v.servers.iter().find(|s| s.id == name)?;
                Some((100. / (1. + self.redirect_risk(target, credits))) as i64)
            }
            Stakes::ForceEncounter => {
                let uid = action.card.as_deref()?;
                let ice = v
                    .servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .find(|p| p.uid == uid && p.rezzed)?;
                let cost = self.obstacle(std::slice::from_ref(ice), credits, true);
                Some(if cost.lethal {
                    300
                } else {
                    (10. * cost.risk.min(15.)) as i64
                })
            }
            Stakes::RepeatIce => {
                let retry = self.obstacle(&site.ice, credits, false).risk > 0.;
                Some(if action.answer? == retry { 80 } else { 0 })
            }
            _ => None,
        }
    }
}
