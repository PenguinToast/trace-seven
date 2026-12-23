//! A proposed heap installation names each physical payment, target,
//! and legal host. Forecasts are discarded at the next live menu.
//! They never authorize payment or reveal the identity of unrezzed ice.
use super::*;
use trace7_rules::cards::{Event, effects};
use trace7_rules::observation::Interaction;

#[derive(Clone, Copy)]
pub(crate) struct HeapInstall<'a> {
    pub action: usize,
    pub target: &'a Seen,
    pub sacrifice: Option<&'a Seen>,
    pub credits: i64,
    pub memory: i64,
    pub hosts: &'a [String],
}
impl Seat<'_> {
    pub(crate) fn heap_installs<'a>(&'a self) -> Vec<HeapInstall<'a>> {
        let mut offers = Vec::new();
        for (action, ability) in self.view.offers.iter().enumerate() {
            let Some(Interaction::Recover { trade, programs }) = ability.interaction.as_ref()
            else {
                continue;
            };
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
                    let released = sacrifice
                        .and_then(printed)
                        .and_then(|c| c.memory)
                        .map(i64::from)
                        .unwrap_or_default();
                    let credits = quote.credits + cost(ability);
                    let memory = (self.view.runner.memory - released).max(0) + quote.memory;
                    let install = HeapInstall {
                        action,
                        target,
                        sacrifice,
                        credits,
                        memory,
                        hosts: &quote.hosts,
                    };
                    if install.memory <= self.view.runner.max_memory {
                        offers.push(install);
                    }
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
                    if a.kind == "run"
                        && let Some(name) = &a.server
                    {
                        add(self.server(name), None);
                    }
                    if a.kind == "play" {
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
        let mut cash = cash;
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
                .filter(|p| retired.is_none_or(|r| r.uid != p.uid))
                .filter_map(|p| self.breaker_price(p, ice))
                .min()?;
            cash -= payment;
            if cash < 0 {
                return None;
            }
            cash += ice
                .hosted
                .iter()
                .filter(|p| !p.suppressed && retired.is_none_or(|r| p.uid != r.uid))
                .map(|p| routes::gain_on(p.id, Event::HostPassed))
                .sum::<i64>();
            if ice.uid == host.uid {
                return Some(cash);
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
            let Some(goal) = self.central_goal(self.clicks - 1, cash + gain) else {
                continue;
            };
            if goal <= self.credits {
                continue;
            }
            for site in self.view.servers.iter().filter(|s| central(s)) {
                for host in &site.ice {
                    if install.hosts.contains(&host.uid)
                        && self
                            .host_payout(site, host, install.sacrifice, cash)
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
