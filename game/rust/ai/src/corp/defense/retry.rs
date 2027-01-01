//! Estimate mandatory clicks independently for the first pass and a
//! second run after a stop. The first pass can ignore access locks.
//! Only visible programs and possible registered searches are considered.
use super::*;
use trace7_rules::cards::Pump;

#[derive(Default)]
struct Clicks {
    single: i64,
    first: i64,
    repeat: i64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Installation {
    None,
    Once,
    Both,
}

impl Seat<'_> {
    /// A single-use heap swap can open the encounter once. On the
    /// return visit the installed program only has its remaining pumps.
    fn install_for_retry(
        &self,
        site: &Server,
        ice: &Seen,
        strength: i64,
        rows: usize,
        bank: i64,
    ) -> Installation {
        let installed = || self.rig().filter(|p| !p.suppressed && p.id.is_some());
        let runner = &self.view.runner;
        let answer = |change: crate::runner::InstallMove<'_>, discount, fee: i64| {
            let id = change.id;
            let Some((due, paid)) = change.price(discount, None) else {
                return Installation::None;
            };
            let setup = due + fee;
            if setup > bank || change.space() < 0 {
                return Installation::None;
            }
            let Some(d) = definition(id) else {
                return Installation::None;
            };
            let tool = change.program(site);
            let Some(cost) = self.breaker_quote_at(&tool, ice, strength, rows) else {
                return Installation::None;
            };
            let bill = crate::encounter::LayerCost::ability(ice, &tool, cost);
            let accounts = self.funded_accounts(site, Some(&tool), change.retired, &paid);
            let mut funds = crate::runner::RouteFunds::new(
                bank - setup,
                accounts.ordinary + self.view.corp.bad_pub,
                accounts.program,
            );
            if funds.pay(bill).is_none() {
                return Installation::None;
            }
            // The same physical sponsor cannot be used again on the retry.
            if !bill.eligible(&funds.held) {
                return Installation::Once;
            }
            if let Some(breaker) = d.breaker
                && let Pump::Power(n) = breaker.pump
            {
                let peak =
                    tool.strength.unwrap_or_default() + i64::from(n) * (tool.counters.power / 2);
                if peak < strength {
                    return Installation::Once;
                }
            }
            Installation::Both
        };
        if runner.deck > 0
            && let Some(list) = self.opponent
            && let Some((source, fee)) = installed()
                .filter_map(|p| Some((p, rules(p)?.program_search_fee()?)))
                .min_by_key(|&(_, fee)| fee)
            && list.keys().any(|&id| {
                id.card().kind == Kind::Program
                    && self.memory.knowledge.possible(self.opponent, id.name()) > 0
                    && answer(self.new_install(id).retiring(Some(source)), 0, fee.into())
                        != Installation::None
            })
        {
            return Installation::Both;
        }
        if !installed().any(|p| printed(p).is_some_and(|c| c.kind == Kind::Program)) {
            return Installation::None;
        }
        let mut reload = false;
        for swap in installed()
            .filter_map(rules)
            .filter_map(|d| d.heap_install)
            .filter(|swap| swap.trade_hint.is_some())
        {
            let mut single = false;
            for retired in
                installed().filter(|p| printed(*p).is_some_and(|c| c.kind == Kind::Program))
            {
                // The sacrifice enters the heap before selection. The same
                // program can be reinstalled with fresh counters.
                for p in self.remaining_heap().chain([retired]) {
                    let Some(change) = self.heap_install(p).filter(|m| (swap.accepts)(m.id)) else {
                        continue;
                    };
                    match answer(change.retiring(Some(retired)), swap.discount.into(), 0) {
                        Installation::Both => return Installation::Both,
                        Installation::Once => single = true,
                        Installation::None => {}
                    }
                }
            }
            if single && reload {
                return Installation::Both;
            }
            reload |= single;
        }
        if reload {
            Installation::Once
        } else {
            Installation::None
        }
    }

    fn bioroid_clicks(&self, site: &Server, ice: &Seen, bank: i64) -> Clicks {
        let Some(ability @ trace7_rules::cards::ice::PrintedBreak::Clicks { .. }) =
            ice.printed_break(&self.view.runner)
        else {
            return Clicks::default();
        };
        let layout = ice.forecast_rows(None);
        let live = || layout.iter().filter(|row| row.unresolved());
        if self.can_bypass(ice)
            || crate::runner::paid_bypass(ice, site, live().count(), self.rig(), true)
                .is_some_and(|n| n <= bank)
        {
            return Clicks::default();
        }
        let stop = live().filter(|row| row.effect.end == Some("run")).count();
        let rows = live()
            .filter(|row| row.effect.end == Some("run") || row.effect.no_steal)
            .count();
        if rows == 0 {
            return Clicks::default();
        }
        let strength = self.guard_quote(ice, site).map_or(0, |q| q.encountered());
        if self
            .rig()
            .any(|p| self.breaker_price_at(p, ice, strength, rows).is_some())
            || self.grip_answer_risk(ice, site) >= 0.5
        {
            return Clicks::default();
        }
        let cost = |n| ability.price(n).0;
        match self.install_for_retry(site, ice, strength, rows, bank) {
            Installation::Both => Clicks::default(),
            Installation::Once => Clicks {
                repeat: cost(stop),
                ..Clicks::default()
            },
            Installation::None => Clicks {
                single: cost(rows),
                first: cost(stop),
                repeat: cost(rows),
            },
        }
    }

    /// Reserve clicks for the steal as well as the approach. If this
    /// identity forces a retry, remove the sacrificed layer on that retry.
    pub(in crate::corp) fn stops_by_clicks(
        &self,
        site: &Server,
        change: Layer<'_>,
        agenda: PrintId,
        mut budget: i64,
    ) -> bool {
        if self.opponent.is_none() {
            return false;
        }
        let payment = self.view.corp.stop_payment();
        let steal = definition(agenda).map_or(0, |d| i64::from(d.steal_clicks));
        let available = 4 + self
            .rig()
            .filter_map(|p| p.live_text())
            .flat_map(|d| d.modifiers)
            .map(|m| {
                if let Modifier::RunnerClicks(n) = *m {
                    i64::from(n)
                } else {
                    0
                }
            })
            .sum::<i64>();
        let mut once = 1 + steal;
        let mut twice = 2 + steal;
        let mut remove = payment
            .filter(|cost| {
                site.root_contents().any(|p| {
                    printed(p).is_some_and(|c| c.kind == Kind::Upgrade && cost.accepts(c, p.rezzed))
                })
            })
            .map(|_| 0);
        let bank = self.view.runner.credits + available - 1;
        for ice in change.layers(site) {
            if ice.suppressed || fee(ice) > budget || !self.payable_layer(ice, 0) {
                continue;
            }
            budget -= fee(ice);
            let clicks = self.bioroid_clicks(site, ice, bank);
            once += clicks.single;
            twice += clicks.first + clicks.repeat;
            // This forecast already charged for rezzing this layer.
            if payment.is_some_and(|cost| printed(ice).is_some_and(|c| cost.accepts(c, true)))
                && (clicks.repeat > 0 || ice.rezzed || self.install_threat(ice, site) >= 2.)
            {
                remove = Some(clicks.repeat.min(remove.unwrap_or(i64::MAX)));
            }
        }
        once > available || remove.is_some_and(|n| twice - n > available)
    }

    pub(in crate::corp) fn sacrifice_cost(&self, site: &Server, p: &Seen) -> f64 {
        let Some(face) = printed(p) else {
            return f64::INFINITY;
        };
        let replacement = f64::from(face.cost.unwrap_or(0)) / 2.;
        if face.kind != Kind::Ice {
            return replacement + 1.;
        }
        let retry = self.opponent.is_some()
            && self.view.runner.clicks > 0
            && site.root_contents().any(agenda);
        let clicks = if retry {
            self.bioroid_clicks(site, p, self.view.runner.credits + 3)
                .single
        } else {
            0
        };
        replacement + self.install_threat(p, site) + 10. * clicks as f64
    }

    fn save_breach(
        &self,
        site: &Server,
        cost: trace7_rules::cards::selection::SitePayment,
    ) -> bool {
        let runner = &self.view.runner;
        let name = site.id.as_str();
        if site.root_contents().any(agenda)
            || name == "archives" && self.view.corp.discard.iter().any(agenda)
        {
            return true;
        }
        let width = self.installed_accesses(name) as usize;
        if self.opponent.is_some()
            && match name {
                "hq" => self.hq_risk(None, width).1 >= 1.,
                "rd" => self.rd_risk(width).is_some_and(|(_, win)| win >= 1.),
                _ => false,
            }
        {
            return true;
        }
        if runner.clicks > 0
            && self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(agenda)
        {
            return false;
        }
        let remaining = runner.goal - runner.points;
        let multiple = match name {
            "hq" => {
                let goals = self.hand.iter().filter(agenda).count();
                let winning = self.hand.iter().any(|p| {
                    agenda(p)
                        && printed(p)
                            .and_then(|c| c.points)
                            .is_some_and(|n| i64::from(n) >= remaining)
                });
                if goals == 0 || !winning && (goals * 2 < self.hand.len() || width <= 1) {
                    return false;
                }
                width > 1
            }
            "rd" if remaining <= 2 && self.view.corp.deck > 0 => width >= 3,
            _ => return false,
        };
        runner.clicks == 0
            || multiple
                && site.corp_installations().any(|p| {
                    printed(p).is_some_and(|c| cost.accepts(c, p.rezzed))
                        && self.sacrifice_cost(site, p) <= 3.
                })
    }

    /// An expendable local stop can make the Runner pay for a retry
    /// after reaching the prize. A spent event's extra accesses do not
    /// carry over to that second run.
    pub(super) fn sacrifice_protects(&self, site: &Server) -> bool {
        let Some(run) = self.view.run.as_ref().filter(|r| r.server == site.id) else {
            return remote(site);
        };
        if run.no_access || run.no_steal || !self.theft_risk(site) {
            return false;
        }
        if remote(site) || self.view.runner.clicks == 0 {
            return true;
        }
        if self.level != ARCHITECT {
            return false;
        }
        let burst = run.source.is_some_and(|id| id.card().kind == Kind::Event)
            && self.initiator_bonus(&site.id, false) > 0;
        if !burst && !near_win(&self.view.runner, 3) {
            return false;
        }
        let width = self.installed_accesses(&site.id) as usize;
        let (hit, win) = match site.id.as_str() {
            "hq" => self.hq_risk(None, width),
            "rd" => self.rd_risk(width).unwrap_or_default(),
            _ => return false,
        };
        win >= 0.5 || burst && (hit >= 0.5 || win > 0.)
    }

    pub(crate) fn stop_by_trashing(&self, action: &Offer) -> Option<i64> {
        let run = self.view.run.as_ref()?;
        if action.kind == OfferKind::Ability
            && let Some(stop) = rules(action)?.abilities.iter().find(|a| {
                (matches!(a.cost, Cost::RemoveTag | Cost::TrashAndAdvance(0))
                    || matches!(a.cost, Cost::Agenda(_)) && action.ability_id == Some(a.id))
                    && matches!(
                        a.effects(),
                        [Effect::Corp(trace7_rules::cards::CorpEffect::EndRun)]
                    )
            })
        {
            let site = self.server(&run.server);
            let risk = self.theft_risk(site);
            // Let the attacking player pay for each layer. Decide
            // whether the threatened breach merits a sacrifice only
            // when all ordinary defenses have been passed.
            let worthwhile = match stop.cost {
                Cost::RemoveTag => risk,
                Cost::Agenda(_) => {
                    risk && (run.server != "rd"
                        || self.view.runner.goal - self.view.runner.points <= 2)
                }
                Cost::TrashAndAdvance(0) => self.sacrifice_protects(site),
                _ => return None,
            };
            return Some(if run.phase == "approach-server" && worthwhile {
                150
            } else {
                -10
            });
        }
        let identity = self.view.corp.active_identity?;
        if action.kind == OfferKind::Ability && action.id == Some(identity) {
            let cost = self.view.corp.stop_payment()?;
            return Some(
                if run.phase == "approach-server"
                    && self.save_breach(self.server(&run.server), cost)
                {
                    150
                } else {
                    -10
                },
            );
        }
        if action.kind == OfferKind::Select && self.view.focus.as_ref()?.id == Some(identity) {
            self.view.corp.stop_payment()?;
            let s = self.server(&run.server);
            let card = s
                .corp_installations()
                .find(|p| Some(&p.uid) == action.card.as_ref())?;
            return Some(300 - (10. * self.sacrifice_cost(s, card)).round() as i64);
        }
        None
    }
}
