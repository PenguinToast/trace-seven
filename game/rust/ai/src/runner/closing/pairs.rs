//! Price an access and the following trip from the same cash and grip.
//! A run first unlocks the remote, then success income arrives, then cards
//! are accessed. Which second steal works can depend on the first result.
use super::access::Row;
use super::*;
use crate::runner::access::{Breach, Funding};

#[derive(Clone, Copy)]
struct Budget {
    cash: i64,
    cards: i64,
    clicks: i64,
    need: i64,
}

impl Seat<'_> {
    fn finish_budget(&self) -> Budget {
        Budget {
            cash: self.credits,
            cards: self.hand.len() as i64,
            clicks: self.clicks,
            need: self.view.runner.goal - self.view.runner.points,
        }
    }

    fn can_finish_remote(&self, b: Budget) -> bool {
        if b.need <= 0 {
            return true;
        }
        self.view.servers.iter().any(|site| {
            if matches!(site.id.as_str(), "rd" | "hq" | "archives")
                || !site.ice.is_empty()
                || site.root.iter().any(|p| p.print().is_none())
                || site_tolls(site).next().is_some()
            {
                return false;
            }
            let Some(fee) = self.known_steal_cost(site) else {
                return false;
            };
            let points = site
                .root
                .iter()
                .filter_map(printed)
                .filter_map(|p| p.points)
                .map(i64::from)
                .sum::<i64>();
            points >= b.need
                && b.cards >= fee.cards
                && b.clicks > fee.clicks
                && b.cash + self.successful_run_income() + self.view.corp.bad_pub >= fee.credits
        })
    }

    fn forced_trash(&self, site: &Server, cash: i64) -> i64 {
        let mut funds = super::super::access::Funding {
            cash,
            cards: self.hand.len() as i64,
            ..Default::default()
        };
        for p in site.root.iter().filter(|p| !p.suppressed) {
            if rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::TrashRequired))
                && let Some(purchase) = self.purchase(p, true, true, funds)
            {
                funds = purchase;
            }
        }
        funds.cash
    }

    /// The sampled central pile retains its order. Offer it before known
    /// upgrades so a forced trash cannot consume a payable steal fee.
    fn resolve_access(&self, site: &Server, row: &Row, b: Budget) -> Option<Budget> {
        let receipt = goals::settle(
            self,
            site,
            row,
            Funding {
                cash: b.cash,
                cards: b.cards,
                ..Default::default()
            },
            b.clicks,
            0,
        )?;
        if receipt.unresolved {
            return None;
        }
        let breach = receipt.breach;
        Some(Budget {
            cash: breach.funds.cash,
            cards: breach.funds.cards,
            clicks: breach.clicks,
            need: self.view.runner.goal - breach.points,
        })
    }

    pub(in crate::runner) fn win_on_this_breach(&self, site: &Server, funds: Funding) -> bool {
        let via = self.view.run.as_ref().and_then(|r| r.source);
        let alternate = via.and_then(|id| self.alternate(id));
        let site = alternate.map_or(site, |a| self.server(a.breach.id()));
        let added = alternate
            .map(|a| Access::Extra(a.bonus))
            .or_else(|| {
                self.view
                    .run
                    .as_ref()?
                    .instruction
                    .map(|plan| plan.extra_access)
            })
            .unwrap_or(Access::None);
        let width = self.access_width(site.id == "rd", added, via).max(1) as usize;
        if let Some(goal) = self.breach_goal(site, width) {
            return goal.evaluate(self, funds, self.clicks, 0).win > 0.;
        }

        // A partial registration cannot give calibrated probabilities.
        // It can still prove that a payable agenda is possible. Do not
        // count a copy already located elsewhere or past our last access.
        let knowledge = &self.memory.knowledge;
        let wins = |p: &Seen, installed| {
            let mut b = Breach::start(self, funds, self.clicks);
            b.visit(self, site, p, installed).is_some() && b.points >= self.view.runner.goal
        };
        let available = match site.id.as_str() {
            "rd" => {
                let n = width.min(self.view.corp.deck.max(0) as usize);
                let mut free = n;
                for id in knowledge.depths().iter().take(n).flatten() {
                    free -= 1;
                    if wins(
                        &Seen {
                            id: Some(*id),
                            ..Default::default()
                        },
                        false,
                    ) {
                        return true;
                    }
                }
                free > 0
            }
            "hq" => {
                if knowledge.known_hq().any(|id| {
                    wins(
                        &Seen {
                            id: Some(id),
                            ..Default::default()
                        },
                        false,
                    )
                }) {
                    return true;
                }
                self.view.corp.hand_size > knowledge.known_hq().count()
            }
            "archives" => return self.view.corp.discard.iter().any(|p| wins(p, false)),
            _ => {
                if site.root.iter().any(|p| wins(p, true)) {
                    return true;
                }
                site.root.iter().any(|p| p.print().is_none())
            }
        };
        available
            && self.opponent.is_some_and(|list| {
                list.keys().copied().any(|id| {
                    id.card().kind == Kind::Agenda
                        && usize::from(knowledge.copies(Some(list), id))
                            > knowledge
                                .known_hq()
                                .chain(knowledge.depths().iter().flatten().copied())
                                .filter(|p| *p == id)
                                .count()
                        && wins(
                            &Seen {
                                id: Some(id),
                                ..Default::default()
                            },
                            false,
                        )
                })
            })
    }

    /// A free run that reveals the top can separate two otherwise blind
    /// paid centrals. It must leave a funded attack on either observation.
    fn information_run(&self) -> Option<usize> {
        let v = self.view;
        if self.clicks < 2
            || v.runner.successful_run
            || !v.central_runs.is_empty()
            || self.memory.knowledge.top().is_some()
            || !self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(rules)
                .any(|d| d.first_success_look())
        {
            return None;
        }
        let launch = |s: &str| {
            v.offers
                .iter()
                .position(|a| a.kind == "run" && a.server.as_deref() == Some(s) && !a.early_answer)
        };
        let b = self.finish_budget();
        for s in ["rd", "hq"] {
            let site = self.server(s);
            let trip = self.repeat_cost(site, launch(s)?)?;
            if trip.credits <= 0 || trip.credits > b.cash || trip.clicks >= b.clicks {
                return None;
            }
            let rows = self.possible_accesses(s)?;
            let hits = rows
                .iter()
                .filter(|row| {
                    self.resolve_access(
                        site,
                        row,
                        Budget {
                            cash: b.cash - trip.credits,
                            clicks: b.clicks - 1 - trip.clicks,
                            ..b
                        },
                    )
                    .is_some_and(|after| after.need <= 0)
                })
                .count();
            if hits == 0 || hits == rows.len() {
                return None;
            }
        }
        let archives = self.server("archives");
        (archives.ice.is_empty() && archives.root.is_empty() && v.corp.discard.is_empty())
            .then(|| launch("archives"))
            .flatten()
    }

    /// Quote blind central accesses followed by the now-unlocked steal. A
    /// credit click belongs before the first run only if that improves the
    /// chance of finishing, not just the size of the ending bank.
    pub(in crate::runner) fn access_pair(&self) -> Option<usize> {
        self.opponent?;
        let v = self.view;
        if let Some(i) = self.information_run() {
            return Some(i);
        }
        let b = self.finish_budget();
        if b.clicks < 2
            || b.need <= 0
            || !v
                .corp
                .active_identity
                .and_then(definition)
                .is_some_and(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::CentralRunBeforeRemote))
                })
            || v.offers.iter().any(|a| {
                a.kind == "run"
                    && a.server
                        .as_deref()
                        .is_some_and(|s| !matches!(s, "rd" | "hq" | "archives"))
            })
            || !v.servers.iter().any(|s| s.root.iter().any(agenda))
        {
            return None;
        }
        let mut best = None;
        let mut chance = 0.;
        for extra in 0..=(b.clicks - 2).min(2) {
            for (i, a) in v
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| a.kind == "run" && !a.early_answer)
            {
                let Some(server @ ("rd" | "hq")) = a.server.as_deref() else {
                    continue;
                };
                let site = self.server(server);
                let Some(fee) = self.repeat_cost(site, i) else {
                    continue;
                };
                if fee.credits > b.cash + extra || fee.clicks + extra >= b.clicks {
                    continue;
                }
                let Some(rows) = self.possible_accesses(server) else {
                    continue;
                };
                let before = Budget {
                    cash: b.cash + extra + self.successful_run_income() - fee.credits,
                    clicks: b.clicks - extra - fee.clicks,
                    cards: b.cards - fee.cards,
                    ..b
                };
                let p = rows
                    .iter()
                    .filter(|r| {
                        self.resolve_access(site, r, before)
                            .is_some_and(|after| self.can_finish_remote(after))
                    })
                    .map(|r| r.probability)
                    .sum::<f64>();
                if p > chance {
                    chance = p;
                    best = if extra > 0 {
                        v.offers.iter().position(|a| a.kind == "credit")
                    } else {
                        Some(i)
                    };
                }
            }
        }
        best
    }

    /// When the strategic pilot already wants an open central on the
    /// last click, compare its paid outcomes to a wider breach. Do not
    /// substitute a speculative run for a draw, install or remote contest.
    pub(in crate::runner) fn wider_breach(&self, pilot: usize) -> Option<usize> {
        self.opponent?;
        let fixed = self.view.offers.get(pilot)?;
        if self.clicks != 1 || fixed.kind != "run" {
            return None;
        }
        let quote = |index: usize| {
            let offer = &self.view.offers[index];
            let server = offer.server.as_deref()?;
            if !matches!(server, "rd" | "hq") {
                return None;
            }
            let site = self.server(server);
            if !site.ice.is_empty() || !site.root.is_empty() || cost(offer) != 0 {
                return None;
            }
            let budget = Budget {
                cash: self.credits + self.successful_run_income(),
                clicks: 0,
                ..self.finish_budget()
            };
            let mut payoff = 0.;
            for row in self.possible_accesses(server)? {
                let after = self.resolve_access(site, &row, budget)?;
                payoff += row.probability * (budget.need - after.need).min(budget.need) as f64;
            }
            Some(payoff)
        };
        let opposite = match fixed.server.as_deref()? {
            "rd" => "hq",
            "hq" => "rd",
            _ => return None,
        };
        let other = self.view.offers.iter().position(|a| {
            a.kind == "run" && !a.early_answer && a.server.as_deref() == Some(opposite)
        })?;
        if self.access_width(opposite == "rd", Access::None, None)
            <= self.access_width(opposite == "hq", Access::None, None)
        {
            return None;
        }
        let gain = quote(other)?;
        let baseline = quote(pilot)?;
        (gain > baseline).then_some(other)
    }

    /// The launch has already happened. Jacking out does not refund its
    /// click, but can preserve the only viable second attack.
    pub(crate) fn protect_follow_up(&self, site: &Server) -> bool {
        if self.clicks < 1 || !matches!(site.id.as_str(), "rd" | "hq" | "archives") {
            return false;
        }
        let leave = self.finish_budget();
        let enter = Budget {
            cash: leave.cash + self.successful_run_income(),
            ..leave
        };
        if self.can_finish_remote(leave) {
            if let Some(rows) = self.possible_accesses(&site.id) {
                return rows.iter().any(|r| {
                    r.probability > 0.
                        && !self
                            .resolve_access(site, r, enter)
                            .is_some_and(|after| self.can_finish_remote(after))
                });
            }
            return !self.can_finish_remote(Budget {
                cash: self.forced_trash(site, enter.cash),
                ..enter
            });
        }
        let cash = self.forced_trash(site, enter.cash);
        if cash >= leave.cash || site.id == "hq" {
            return false;
        }
        let hq = self.server("hq");
        hq.ice.is_empty()
            && self.possible_accesses("hq").is_some_and(|rows| {
                rows.iter().any(|r| {
                    let before = self.resolve_access(hq, r, enter);
                    let after = self.resolve_access(
                        hq,
                        r,
                        Budget {
                            cash: cash + self.successful_run_income(),
                            ..enter
                        },
                    );
                    before
                        .zip(after)
                        .is_some_and(|(before, after)| before.need < after.need)
                })
            })
    }
}
