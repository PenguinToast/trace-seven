//! A breaker's activation and its survival have different prices.
//! A final disposable activation closes one more encounter, never two.
use super::*;
use trace7_rules::cards::{Event, ability::Encounter, effects};

#[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
pub(super) enum Ending {
    #[default]
    Keep,
    Trash,
    Virus,
    LastPower,
}

impl Ending {
    pub(super) fn of(tool: &Seen) -> Self {
        let Some(id) = tool.id else { return Self::Keep };
        let Some(d) = definition(id) else {
            return Self::Keep;
        };
        let Some(b) = d.breaker else {
            return Self::Keep;
        };
        if matches!(b.payment, BreakPayment::TrashSelf) {
            return Self::Trash;
        }
        if d.triggers
            .iter()
            .any(|t| t.on == Event::EncounterEndedAfterBreak)
        {
            if d.retains_for_virus() {
                return Self::Virus;
            }
            if effects(id, Event::EncounterEndedAfterBreak).any(|e| matches!(e, Effect::TrashSelf))
            {
                return Self::Trash;
            }
        }
        // An equal, unconditional interface can replace the last
        // power payment by trashing the source. Still pay for boosts.
        if matches!(b.payment, BreakPayment::Power(1))
            && b.break_cost == 0
            && b.pump.counter().is_none()
            && d.abilities.iter().any(|a| {
                matches!(a.encounter(), Some(Encounter::Interface(n)) if n == b.break_count)
                    && a.cost == Cost::TrashAndPay(0)
                    && !a.once
                    && a.requirement.is_none()
                    && a.extra.is_none()
            })
        {
            return Self::LastPower;
        }
        Self::Keep
    }

    /// Settle once per layer against the balances left by earlier
    /// layers. Spending the final retention counter still leaves the
    /// program in play. The following use may trash it.
    pub(super) fn settle(self, mut price: BreakCost, power: i64, virus: i64) -> BreakCost {
        match self {
            Self::Virus if virus > price.virus => price.virus += 1,
            Self::Virus | Self::Trash => price.retire = true,
            Self::LastPower if price.power == power + 1 => {
                price.power -= 1;
                price.retire = true;
            }
            _ => {}
        }
        price
    }
}

impl BreakCost {
    pub(super) fn settled(self, tool: &Seen) -> Self {
        Ending::of(tool).settle(self, tool.counters.power, tool.counters.virus)
    }
}

fn loads_counter(a: &trace7_rules::cards::Ability) -> bool {
    a.cost == Cost::Click(1)
        && a.requirement.is_none()
        && a.extra.is_none()
        && !a.once
        && matches!(a.effects(), [Effect::AddVirus(1)])
}

impl Seat<'_> {
    /// Mode questions carry no yes/no answer. The resolver offers
    /// this payment only when the counter is still present.
    pub(super) fn retain_breaker(&self) -> Option<usize> {
        if self.view.phase != "choice" || !rules(self.view.focus.as_ref()?)?.retains_for_virus() {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| a.mode.as_deref() == Some("virus"))
    }

    /// A projected charge replaces, rather than duplicates, the physical
    /// copy. Only unconditional, repeatable single-click charges qualify.
    fn after_charge<T>(
        &self,
        tool: &Seen,
        clicks: i64,
        quote: impl FnOnce(&Seat<'_>, &Seen) -> T,
    ) -> T {
        let mut ready = tool.clone();
        ready.uid = format!("charged:{}", tool.uid);
        ready.counters.virus += clicks;
        let mut funds = self.balances();
        funds.clicks -= clicks;
        self.with_rig(funds, &[tool.uid.as_str()], Some(&ready), |s| {
            quote(s, &ready)
        })
    }

    pub(crate) fn charged_reply(
        &self,
        layers: usize,
        spare: i64,
        payable: impl Fn(&Seat<'_>, i64) -> bool,
    ) -> bool {
        if spare <= 0 || layers < 2 {
            return false;
        }
        self.rig().filter(|p| !p.suppressed).any(|tool| {
            if !rules(tool)
                .is_some_and(|d| d.retains_for_virus() && d.abilities.iter().any(loads_counter))
            {
                return false;
            }
            let extra = layers as i64 - tool.counters.virus - 1;
            (1..=extra.min(spare)).any(|n| self.after_charge(tool, n, |ready, _| payable(ready, n)))
        })
    }

    /// A second breaker protects this investment only against the
    /// guards it can actually answer. Price the risk of needing to
    /// draw and buy a replacement, capped at the same two clicks as
    /// a confirmed use. Keep the blind prior without a deck list.
    fn standby_value(&self, tool: &Seen, run: &Offer, site: &Server) -> f64 {
        if !site.ice.iter().any(|p| p.print().is_none()) {
            return 0.;
        }
        if self.opponent.is_some()
            && site.ice.last().is_some_and(|p| p.print().is_none())
            && let Some(route) = passage::Route::launch(self, site, run.id)
        {
            let risk = route.retirement_risk(tool, &self.available_guards());
            if risk == 0. {
                return 0.;
            }
            let draw = i64::from(!self.hand.iter().any(|p| p.id == tool.id));
            let fee = tool.id.and_then(|id| id.card().cost).map_or(0, i64::from);
            return (risk * (1. + draw as f64 + self.cash_price(self.credits, fee))).min(2.);
        }
        if self.opening_bank() > 0
            && !self.rig().any(|q| {
                q.uid != tool.uid && !q.suppressed && rules(q).is_some_and(|d| d.breaker.is_some())
            })
        {
            1.
        } else {
            0.
        }
    }

    /// Re-price the whole attack after buying one counter per click.
    /// Do not stockpile for an unobserved future attack. The disposable
    /// last use is enough when this breach already wins.
    pub(super) fn charge_passage(&self, proposals: &mut preparation::Proposals) {
        if self.clicks < 2 {
            return;
        }
        for (first, a) in self.view.offers.iter().enumerate() {
            if a.kind != "ability"
                || a.secondary
                || a.early_answer
                || a.play_warning
                || a.click_cost != 1
                || cost(a) > 0
                || !a.direct_ability().is_some_and(loads_counter)
                || !rules(a).is_some_and(|d| d.retains_for_virus())
            {
                continue;
            }
            let Some(tool) = self.rig().find(|p| Some(&p.uid) == a.card.as_ref()) else {
                continue;
            };
            let approaches = self
                .view
                .offers
                .iter()
                .filter(|r| {
                    !r.secondary
                        && !r.early_answer
                        && !r.play_warning
                        && !rules(*r).is_some_and(|d| d.requires_first_action())
                })
                .flat_map(|run| {
                    let basic = (run.kind == "run")
                        .then_some(run.server.as_deref())
                        .flatten();
                    let others = runs::run_plan(run)
                        .into_iter()
                        .flat_map(move |plan| runs::destinations(run, plan.target));
                    basic.into_iter().chain(others).map(move |site| (run, site))
                });
            for (run, name) in approaches {
                let site = self.server(name);
                let stock = tool.counters.virus;
                let count =
                    (site.ice.len() as i64 - stock).min(self.clicks - runs::entry_clicks(run));
                for n in 1..=count {
                    self.after_charge(tool, n, |ready, charged| {
                        let mut result = None;
                        let price = ready.quote_offer(run, name, 0, Launch::Now, Some(&mut result));
                        let Some(mut visit) = result.filter(|v| v.succeeds && price > 0) else {
                            return;
                        };
                        let used = visit.spent.contains(&charged.uid);
                        let standby = if !used && stock == 0 && n == 1 {
                            self.standby_value(tool, run, site)
                        } else {
                            0.
                        };
                        if !used && standby <= 0. {
                            return;
                        }
                        let retained = visit
                            .installed
                            .as_ref()
                            .is_some_and(|q| q.uid == format!("remaining:{}", charged.uid));
                        if retained && visit.installed.as_ref().unwrap().counters.virus > 0 {
                            return; // A smaller purchase already kept this copy.
                        }
                        // A spare click preserving the working breaker can
                        // replace a later draw and install. Against unseen
                        // ice reserve at most one charge for a credible use.
                        let saved = if self.visible_win(site) {
                            0.
                        } else if retained {
                            2.
                        } else {
                            standby
                        };
                        // The standby saving already assumes this charge
                        // was spent. Leave the original zero-counter copy in
                        // the follow-up rig. A confirmed use has its own
                        // settlement (remnant or trash) from the route.
                        if used {
                            visit.spent.push(tool.uid.clone());
                        }
                        let value = self.arrival_value(
                            run,
                            &visit,
                            crate::plans::Value::new(price as f64 / 100. + saved - n as f64),
                            true,
                            0,
                        );
                        proposals.retain(preparation::Proposal {
                            first,
                            value,
                            parameter: None,
                        });
                    });
                }
            }
        }
    }
}
