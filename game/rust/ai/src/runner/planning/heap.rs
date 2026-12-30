//! A proposed heap installation names each physical payment, target,
//! and legal host. Forecasts are discarded at the next live menu.
//! They never authorize payment or reveal the identity of unrezzed ice.
use super::*;
use trace7_rules::cards::{Event, effects};
use trace7_rules::observation::Interaction;

pub(crate) struct HeapInstall<'a> {
    pub action: usize,
    pub target: &'a Seen,
    pub sacrifice: Option<&'a Seen>,
    pub credits: i64,
    paid: crate::accounts::InstallSpend,
    pub hosts: &'a [String],
}
impl HeapInstall<'_> {
    fn spare(&self, bank: i64) -> bool {
        self.credits <= bank
            && self.hosts.is_empty()
            && self.sacrifice.is_none_or(development::expendable)
    }
}

impl Seat<'_> {
    fn installed_payout(&self, id: PrintId) -> Option<i64> {
        let d = definition(id)?;
        if d.abilities.len() != 1 {
            return None;
        }
        investment::power_income(d)
            .or_else(|| economy::loaded_payout(id, || self.fresh_virus_bonus(id)))
    }

    /// Recovery is an install with an optional, physical payment. A
    /// zero-click trade can refresh spent income or deploy a useful engine
    /// before the next turn. Keep working programs for the live encounter.
    pub(crate) fn productive_recovery(&self, a: &Offer) -> Option<(i64, HeapInstall<'_>)> {
        let Some(Interaction::Recover { .. }) = &a.interaction else {
            return None;
        };
        let v = self.view;
        if self.level != ARCHITECT
            || v.run.is_some()
            || v.active.is_corp()
            || a.click_cost != 0
            || a.play_warning
            || a.secondary
        {
            return None;
        }
        let action = v.offers.iter().position(|o| std::ptr::eq(a, o))?;
        self.heap_installs()
            .into_iter()
            .filter_map(|b| {
                if b.action != action || !b.spare(self.credits) {
                    return None;
                }
                let id = b.target.id?;
                let d = definition(id)?;
                let payout = self.installed_payout(id);
                let value = if let Some(gain) = payout {
                    if gain <= b.credits || self.credits >= self.money_goal() {
                        return None;
                    }
                    65 + 5 * (gain - b.credits)
                } else {
                    // Use the same matchup and rig valuation as a grip install.
                    // Avoid spending for a speculative breaker when the choice
                    // can wait for a rez, or using the money needed to survive.
                    if d.breaker.is_some()
                        || d.modifiers.contains(&Modifier::HostIce)
                        || self.spends_response_defense(
                            (self.hand.len() as i64).min(v.runner.limit),
                            self.credits,
                            b.credits,
                            self.clicks,
                        )
                    {
                        return None;
                    }
                    let play = Offer {
                        kind: OfferKind::Play,
                        id: Some(id),
                        credit_cost: b.credits,
                        ..Default::default()
                    };
                    self.with_payment(&b.paid, |s| s.play_value(&play, id.card(), d))
                };
                (value >= 65).then_some((value, b))
            })
            .max_by_key(|(value, b)| (*value, -b.credits))
    }

    /// Cash out a spent rig slot while a recovery ability is actually on
    /// the menu. A run may consume the same hardware or close the paid
    /// window. Never include a hypothetical recovery in its approach funds.
    pub(crate) fn reply_income(&self) -> Option<(usize, Option<HeapInstall<'_>>)> {
        let v = self.view;
        if self.level != ARCHITECT || self.opponent.is_none() || v.active.is_corp() {
            return None;
        }
        let last = match (&v.run, v.phase) {
            (None, "response" | "action") => None,
            (Some(run), "movement") if run.ice_ahead == 0 && !run.no_spend => {
                Some(self.server(&run.server))
            }
            _ => return None,
        };
        let quick = |a: &Offer| {
            a.kind == OfferKind::Ability
                && a.click_cost == 0
                && !a.secondary
                && !a.play_warning
                && !a.early_answer
        };
        let liquid = v.offers.iter().position(|a| {
            quick(a)
                && (self.local_virus_income(a)
                    || rules(a).is_some_and(|d| {
                        d.abilities.len() == 1 && investment::power_income(d).is_some()
                    }))
        });
        let offer = if let Some(i) = liquid {
            (i, None)
        } else {
            let (_, binding) = self
                .heap_installs()
                .into_iter()
                .filter_map(|b| {
                    if !quick(&v.offers[b.action]) || !b.spare(self.credits) {
                        return None;
                    }
                    let payout = self.installed_payout(b.target.id?)?;
                    (payout > b.credits).then_some((payout - b.credits, b))
                })
                .max_by_key(|(gain, _)| *gain)?;
            (binding.action, Some(binding))
        };
        let grip = (self.hand.len() as i64).min(v.runner.limit);
        let threat = v.corp.points.max(v.runner.points);
        // Before launch, prepare only for a credible hit the grip cannot
        // absorb if the approach spends our bank. Stop if cash alone
        // covers it. At the final ice, defer to the live escape decision.
        (self.success_damage(grip, 0, threat, false)
            && self.success_damage(0, self.credits, threat, false)
            && last.is_none_or(|site| self.escape_success(site, grip)))
        .then_some(offer)
    }

    pub(crate) fn heap_installs<'a>(&'a self) -> Vec<HeapInstall<'a>> {
        let mut offers = Vec::new();
        for (action, ability) in self.view.offers.iter().enumerate() {
            let Some(Interaction::Recover { trade, programs }) = ability.interaction.as_ref()
            else {
                continue;
            };
            if self.heap_locked() {
                continue;
            }
            // The live heap quote excludes programs still in the rig. A
            // trade pays before choosing its target, so a spent account
            // can reinstall itself. Quote that copy from its new zone.
            let terms = rules(ability).and_then(|d| d.heap_install);
            if *trade && let Some(terms) = terms {
                for p in self.rig().filter(|p| development::expendable(p)) {
                    let Some(id) = p.id.filter(|&id| (terms.accepts)(id)) else {
                        continue;
                    };
                    if self.installed_payout(id).is_none()
                        || self.new_install(id).retiring(Some(p)).space() < 0
                    {
                        continue;
                    }
                    let Some((price, paid)) = self.install_price(
                        id,
                        InstallFrom::Heap(i64::from(terms.discount)),
                        Some(p),
                        None,
                    ) else {
                        continue;
                    };
                    offers.push(HeapInstall {
                        action,
                        target: p,
                        sacrifice: Some(p),
                        credits: price + cost(ability),
                        paid,
                        hosts: &[],
                    });
                }
            }
            for quote in programs {
                let Some(target) = self
                    .view
                    .runner
                    .discard
                    .iter()
                    .find(|p| p.uid == quote.card)
                else {
                    continue;
                };
                let mut add = |sacrifice: Option<&'a Seen>| {
                    let Some(change) = self.heap_install(target).map(|t| t.retiring(sacrifice))
                    else {
                        return;
                    };
                    if change.space() < 0 {
                        return;
                    }
                    // A trade can remove both a discount and a credit
                    // source. Otherwise keep the live, discounted quote.
                    let (price, paid) = if let (Some(_), Some(terms)) = (sacrifice, terms) {
                        let Some(pair) = change.price(i64::from(terms.discount), None) else {
                            return;
                        };
                        pair
                    } else {
                        self.install_payment(change.id, quote.credits, sacrifice)
                    };
                    let install = HeapInstall {
                        action,
                        target,
                        sacrifice,
                        credits: price + cost(ability),
                        paid,
                        hosts: &quote.hosts,
                    };
                    offers.push(install);
                };
                if *trade {
                    for p in self
                        .rig()
                        .filter(|p| printed(*p).is_some_and(|p| p.kind == Kind::Program))
                    {
                        add(Some(p));
                    }
                } else {
                    add(None);
                }
            }
        }
        offers
    }
}

/// A future declaration has no executable action. Only the live menu
/// provides an authorization for the first run.
pub(in crate::runner) struct Attempt<'a> {
    pub server: &'a Server,
    pub via: Option<PrintId>,
    pub action: Option<usize>,
}

pub(in crate::runner) enum Stage {
    Action,
    AfterCentral { clicks: i64, cash: i64 },
}

fn central(s: &Server) -> bool {
    matches!(s.id.as_str(), "rd" | "hq" | "archives")
}

impl Seat<'_> {
    pub(in crate::runner) fn attempts(&self, stage: Stage) -> Vec<Attempt<'_>> {
        use trace7_rules::cards::Target;
        let mut attempts = Vec::new();
        match stage {
            Stage::Action => {
                for (index, a) in self.view.offers.iter().enumerate() {
                    if a.early_answer || a.secondary || a.play_warning {
                        continue;
                    }
                    let mut add = |server, via| {
                        attempts.push(Attempt {
                            server,
                            via,
                            action: Some(index),
                        })
                    };
                    if a.kind == OfferKind::Run
                        && let Some(name) = &a.server
                    {
                        add(self.server(name), None);
                    }
                    if a.kind == OfferKind::Play {
                        for name in &a.run_targets {
                            add(self.server(name), a.id);
                        }
                    }
                }
            }
            Stage::AfterCentral { clicks, cash } if clicks > 0 => {
                for site in &self.view.servers {
                    let mut add = |via| {
                        attempts.push(Attempt {
                            server: site,
                            via,
                            action: None,
                        })
                    };
                    add(None);
                    for card in self.hand {
                        let Some(id) = card.id else {
                            continue;
                        };
                        let Some(d) = definition(id) else {
                            continue;
                        };
                        if !id.card().has_subtype("run")
                            || d.has_play_restrictions()
                            || !d.pay_extra.is_empty()
                            || id.card().has_subtype("priority")
                            || i64::from(id.card().cost.unwrap_or_default()) > cash
                            || i64::from(trace7_rules::printed_play_clicks(id)) > clicks
                        {
                            continue;
                        }
                        let Some(plan) = d.play_runs().standalone() else {
                            continue;
                        };
                        let allowed = match plan.target {
                            Target::Any => true,
                            Target::Remote => !central(site),
                            Target::Central => central(site),
                            Target::Hq => site.id == "hq",
                            Target::Rd => site.id == "rd",
                            Target::HqOrRd => matches!(site.id.as_str(), "hq" | "rd"),
                            Target::Archives => site.id == "archives",
                            Target::Protected => !site.ice.is_empty(),
                            Target::WithUnrezzedIce => site.ice.iter().any(|p| !p.rezzed),
                            Target::UnrunCentral => false,
                        };
                        if allowed {
                            add(Some(id));
                        }
                    }
                }
            }
            _ => {}
        }
        attempts
    }

    fn needs_central(&self) -> bool {
        self.view
            .corp
            .active_identity
            .and_then(definition)
            .into_iter()
            .chain(
                self.view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter(|p| p.rezzed && !p.suppressed)
                    .filter_map(rules),
            )
            .any(|d| d.modifiers.contains(&Modifier::CentralRunBeforeRemote))
    }

    fn central_goal(&self, clicks: i64, cash: i64) -> Option<i64> {
        self.attempts(Stage::AfterCentral { clicks, cash })
            .into_iter()
            .filter(|attempt| !central(attempt.server) && attempt.server.ice.is_empty())
            .filter_map(|attempt| {
                let site = attempt.server;
                let prize = self.prize(site);
                if !near_win(&self.view.runner, prize.points)
                    || prize.points <= 0
                    || prize.spend.clicks + 1 > clicks
                    || prize.spend.cards > self.hand.len() as i64 - i64::from(attempt.via.is_some())
                    || site_tolls(site).next().is_some()
                {
                    return None;
                }
                let fee = attempt
                    .via
                    .and_then(|id| id.card().cost)
                    .map(i64::from)
                    .unwrap_or_default();
                Some(fee + prize.spend.credits - routes::success_income(attempt.via))
            })
            .min()
    }

    /// Price the prefix up to the chosen host. An unpassable deeper
    /// layer does not prevent a paid exit at the preceding movement step.
    fn host_payout(
        &self,
        site: &Server,
        host: &Seen,
        retired: Option<&Seen>,
        cash: i64,
    ) -> Option<i64> {
        let accounts = self.accounts_after(site, None, retired, false);
        let mut funds = RouteFunds::new(
            cash,
            self.view.corp.bad_pub + accounts.ordinary,
            accounts.program,
        );
        for ice in site.ice.iter().rev() {
            if !ice.rezzed
                || ice
                    .id
                    .is_none_or(|id| effects(id, Event::Encountered).next().is_some())
            {
                return None;
            }
            let payment = self
                .rig()
                .filter(|p| retired.is_none_or(|r| !crate::leaves_with(r, p)))
                .filter_map(|p| self.tool_bill(ice, p))
                .filter(|bill| bill.eligible(&funds.held))
                .min_by_key(|bill| (bill.ordinary(&funds.held), bill.total()))?;
            funds.pay(payment)?;
            funds.pool += ice
                .hosted
                .iter()
                .filter(|p| !p.suppressed && retired.is_none_or(|r| !crate::leaves_with(r, p)))
                .map(|p| routes::gain_on(p.id, Event::HostPassed))
                .sum::<i64>();
            if ice.uid == host.uid {
                return Some(funds.pool);
            }
        }
        None
    }

    pub(crate) fn heap_preparation(&self) -> Option<(HeapInstall<'_>, &Seen)> {
        if self.level != ARCHITECT
            || self.view.window != Some("start-window")
            || self.view.active.is_corp()
            || self.clicks < 2
            || !self.needs_central()
        {
            return None;
        }
        for install in self.heap_installs() {
            let gain = routes::gain_on(install.target.id, Event::HostPassed);
            if gain <= 0 || install.credits > self.credits {
                continue;
            }
            let cash = self.credits - install.credits;
            let Some(goal) = self.with_payment(&install.paid, |s| {
                s.central_goal(self.clicks - 1, cash + gain)
            }) else {
                continue;
            };
            if goal <= self.credits {
                continue;
            }
            for site in self.view.servers.iter().filter(|s| central(s)) {
                for host in &site.ice {
                    if install.hosts.contains(&host.uid)
                        && self
                            .with_payment(&install.paid, |s| {
                                s.host_payout(site, host, install.sacrifice, cash)
                            })
                            .is_some_and(|n| n + gain >= goal)
                    {
                        return Some((install, host));
                    }
                }
            }
        }
        None
    }

    pub(in crate::runner) fn opening_trip(&self) -> Option<usize> {
        if self.clicks < 2 || !self.needs_central() {
            return None;
        }
        let attempts = self.attempts(Stage::Action);
        if attempts.iter().any(|a| !central(a.server)) {
            return None;
        }
        for a in attempts {
            let site = a.server;
            if a.via.is_some() {
                continue;
            }
            for host in &site.ice {
                if host.hosted.is_empty() {
                    continue;
                }
                let cash = self.credits - cost(&self.view.offers[a.action?]);
                let Some(after) = self.host_payout(site, host, None, cash) else {
                    continue;
                };
                if after > cash
                    && self
                        .central_goal(self.clicks - 1, after)
                        .is_some_and(|n| n > cash && after >= n)
                {
                    return a.action;
                }
            }
        }
        None
    }

    pub(crate) fn exit_with_payment(&self) -> bool {
        let Some(r) = self.view.run.as_ref() else {
            return false;
        };
        let site = self.server(&r.server);
        if !central(site) || r.ice_ahead == 0 || !self.needs_central() {
            return false;
        }
        site.ice.get(r.ice_ahead).is_some_and(|host| {
            host.hosted
                .iter()
                .any(|p| !p.suppressed && routes::gain_on(p.id, Event::HostPassed) > 0)
        }) && self
            .central_goal(self.clicks, self.credits)
            .is_some_and(|n| n <= self.credits)
    }
}
