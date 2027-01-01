//! Counterfactual Runner turns. A defensive purchase changes the best
//! destination. Compare complete, affordable attacks, including staying
//! home. A second attack starts with the balances left by the first.
use super::super::forecast::{self, Setup};
use super::*;
use crate::plans::budget::Spend;
use crate::prizes::SiteTax;

/// Offer active effects for free. Each inactive root can be bought
/// only once, at the balance left by this particular approach.
#[derive(Clone, Copy, Default, PartialEq)]
struct Purchase {
    bank: i64,
    access: i64,
    tax: SiteTax,
}

struct Cover {
    cost: Purchase,
    prices: Vec<odds::Prizes>,
}

struct Pile<'a> {
    site: &'a Server,
    defenses: Vec<Cover>,
    denial: Option<(i64, f64)>,
    charges: bool,
}

impl<'a> Pile<'a> {
    fn new(x: &Seat<'_>, site: &'a Server, tools: &Tools) -> Option<Self> {
        let tax = SiteTax::active(site);
        let prices = odds::defended_targets(x, site, tax);
        let denial = x.income_target_for_breach(site);
        let charges = site.id == "hq" && tools.after_hq > 0 && x.view.corp.deck > 1;
        if prices.is_empty() && denial.is_none() && !charges {
            return None;
        }
        let mut options = vec![Purchase {
            tax,
            ..Default::default()
        }];
        for p in site.root_contents().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            let bid = crate::runner::access_trace::restriction(p)
                .map_or(0, |base| x.trace_floor(base).max(0));
            let fee = defense::fee(p);
            if p.rezzed {
                for q in &mut options {
                    q.access += bid;
                }
            } else if fee <= x.credits && (bid > 0 || SiteTax::from_print(id) != SiteTax::default())
            {
                for i in 0..options.len() {
                    let mut q = options[i];
                    q.bank += fee;
                    q.access += bid;
                    q.tax.add(id);
                    if q.bank <= x.credits {
                        if let Some(old) = options
                            .iter_mut()
                            .find(|a| a.tax == q.tax && a.access == q.access)
                        {
                            old.bank = old.bank.min(q.bank);
                        } else {
                            options.push(q);
                        }
                    }
                }
            }
        }
        let mut defenses = vec![Cover {
            cost: options[0],
            prices,
        }];
        for cost in options.into_iter().skip(1) {
            defenses.push(Cover {
                cost,
                prices: odds::defended_targets(x, site, cost.tax),
            });
        }
        Some(Self {
            site,
            defenses,
            denial,
            charges,
        })
    }

    /// The Corp may keep the bank for another approach, even when
    /// buying every available upgrade here would be affordable.
    fn defend(
        &self,
        wall: Guard,
        bank: i64,
        mut contest: impl FnMut(Guard, &[odds::Prizes]) -> f64,
    ) -> f64 {
        if wall.stop {
            return contest(wall, &[]);
        }
        let mut best = f64::INFINITY;
        for cover in &self.defenses {
            let q = cover.cost;
            if q.bank > 0 && q.bank + wall.paid > bank {
                continue;
            }
            let mut guard = wall;
            guard.paid += q.bank;
            guard.tax += q.access as f64;
            guard.toll += q.access;
            guard.stop |= wall.no_spend && q.access > 0;
            best = best.min(contest(guard, &cover.prices));
            if best == 0. {
                break;
            }
        }
        best
    }
}

struct Route<'a> {
    pile: &'a Pile<'a>,
    via: Entry<'a>,
    funds: i64,
    wall: Guard,
    income: i64,
}

#[derive(Clone, Copy, Default)]
struct Run<'a> {
    // A stopped probe can buy an opening, but accesses no cards.
    stake: Option<&'a odds::Prizes>,
    price: Spend,
    // The run purse expires. Recurring accounts can only be spent once.
    accounts: i64,
    // An event can spend a shared account before either run.
    shared: i64,
    /// Setup and initiation spend the bank before any run-only account.
    upfront: i64,
    basic: bool,
    income: i64,
    denial: f64,
    entry: i64,
    access: usize,
    prior_power: usize,
    central: bool,
    finite: bool,
    purged: bool,
    shield: bool,
}

struct Turn<'a> {
    seat: &'a Seat<'a>,
    tools: Tools,
    cleared: std::cell::OnceCell<Tools>,
    bank: Vec<i64>,
    hq: usize,
    need: usize,
}

impl Turn<'_> {
    fn rig(&self, purged: bool) -> &Tools {
        if purged {
            self.cleared.get_or_init(|| Tools::project(self.seat, true))
        } else {
            &self.tools
        }
    }

    /// Price both legs together. Opportunity cost is measured in the
    /// same basic income clicks as the defense setup. Never use money
    /// recovered after a breach to pay for entry into it.
    fn expense(&self, a: Run<'_>, b: Run<'_>) -> Option<f64> {
        let used = a.price.clicks + b.price.clicks;
        let cards = a.price.cards + b.price.cards;
        let r = &self.seat.view.runner;
        let draws = (cards - r.hand_size as i64).max(0);
        if draws > r.deck || draws > 0 && self.seat.view.run.is_some() {
            return None;
        }
        let spare = self.tools.clicks as i64 - used - draws;
        let Some(&cash) = self.bank.get(spare as usize) else {
            return None;
        };
        let paid = joint_cost(
            [a.price.credits as f64, b.price.credits as f64],
            [a.accounts, b.accounts],
        ) as i64
            + a.upfront
            + b.upfront;
        // Income earned on arrival cannot pay for the approach.
        let before = joint_cost(
            [a.price.credits as f64, b.entry as f64],
            [a.accounts, b.accounts],
        ) as i64;
        let peak = (before + a.upfront + b.upfront - a.income)
            .max(a.upfront + (a.entry - a.accounts).max(0))
            .max(paid - a.income - b.income);
        if peak > cash {
            return None;
        }
        let paid = (paid - a.income - b.income).max(0);
        // Only compare residual liquidity after establishing that the
        // whole turn fits. A credit at a deep reserve costs fewer
        // recovery actions than one needed to fund the next attack.
        let funding = self.bank.partition_point(|&n| n < peak);
        // The asset's remaining income and its removal are both
        // quoted in whole replacement wages. Reserve the same unit on
        // both sides before discounting surplus approach cash.
        let removal = |r: Run<'_>| {
            if r.denial > 0. {
                (r.price.credits - r.entry).max(0)
            } else {
                0
            }
        };
        let full = (funding as i64 + removal(a) + removal(b)).min(paid);
        let delay = used + cards + full;
        Some((delay as f64 + 0.5 * (paid - full).max(0) as f64) / 20.)
    }
    fn value(&self, a: Run<'_>, b: Run<'_>) -> f64 {
        let Some(cost) = self.expense(a, b) else {
            return 0.;
        };
        let second = b.stake.map(|p| (p, b.access));
        let reward = match a.stake {
            Some(p) => p.reward(a.access, second, self.need),
            None => second.map_or(0., |(p, n)| p.reward(n, None, self.need)),
        };
        reward + a.denial + b.denial - cost
    }

    /// Compare all payable ways through one approach, reserving the
    /// actual steal fees. Keep alternative uses of one power counter
    /// separate. Repeated HQ accesses are a sample of distinct cards.
    fn attacks<'a>(
        &self,
        route: &'a Route<'_>,
        wall: Guard,
        prices: &'a [odds::Prizes],
        setup: Setup,
        prior: Run<'_>,
        mut visit: impl FnMut(Run<'a>) -> f64,
    ) -> f64 {
        if wall.stop {
            return 0.;
        }
        let rig = self.rig(wall.purged || prior.purged);
        let site = route.pile.site;
        let first = prior.price.clicks == 0;
        let shared = prior.shared + setup.shared;
        let funding = if let Some(i) = setup.retired {
            self.seat
                .funds_after_setup(route.via.site, self.seat.view.rig.get(i))
        } else {
            route.funds
        } - shared;
        let grip = wall.grip + wall.mandatory_damage();
        let max = if self.seat.view.run.is_some()
            || !route.via.direct
            || !rig.grows(site)
            || setup.once
            || wall.single_use
            || setup.event.is_some()
            || wall.purged
            || grip > 0
        {
            1
        } else {
            self.tools.clicks
        };
        let mut best = 0_f64;
        let (gate, delay) = wall.gate.unwrap_or_default();
        let temporary = self
            .seat
            .view
            .run
            .as_ref()
            .map_or(self.seat.view.corp.bad_pub, |r| r.credits);
        let priced = Guard {
            tax: (wall.tax - wall.mandatory_damage() as f64).max(0.),
            ..wall
        };
        for (clicks, toll) in priced.passages() {
            for (fee, extra) in [(gate, 0), (0, delay)] {
                let leg = (toll.ceil() as i64 + fee - temporary).max(0);
                for n in 1..=max {
                    let entry = setup.entry(wall, route.via, n, first, !prior.basic);
                    let turns = entry.clicks
                        + setup.clicks as i64
                        + n as i64 * (route.via.clicks as i64 + clicks + extra);
                    if turns + prior.price.clicks > self.tools.clicks as i64 {
                        break;
                    }
                    let denial = route.pile.denial.filter(|_| prior.denial == 0.);
                    let offers = prices
                        .iter()
                        .map(|p| (Some(p), p.price, 0.))
                        // An HQ run can prepare R&D even when HQ is
                        // empty or the Runner cannot afford a steal here.
                        .chain((first && route.pile.charges).then_some((
                            None,
                            odds::Cost::default(),
                            0.,
                        )))
                        .chain(denial.map(|(credits, gain)| {
                            (
                                None,
                                odds::Cost {
                                    credits,
                                    ..Default::default()
                                },
                                gain,
                            )
                        }));
                    for (stake, reserve, denial) in offers {
                        if reserve.programs > usize::from(rig.program)
                            || wall.no_spend && reserve.credits > 0
                        {
                            continue;
                        }
                        let cost = (n as i64 - 1) * leg
                            + (toll.ceil() as i64 + fee + reserve.credits - temporary).max(0);
                        let charge = (cost - setup.gift).max(0);
                        let price = Spend {
                            credits: charge,
                            cards: grip + reserve.cards
                                - if wall.shield_used || prior.shield {
                                    0
                                } else {
                                    reserve.saved
                                }
                                + setup.cards as i64,
                            clicks: turns + reserve.clicks as i64,
                        };
                        let Some(&cash) = self.bank.get(
                            (self.tools.clicks as i64 - prior.price.clicks - price.clicks) as usize,
                        ) else {
                            continue;
                        };
                        if cash + prior.income
                            < setup.price + entry.credits + (leg - setup.gift - funding).max(0)
                            || price.cards + prior.price.cards
                                > self.seat.view.runner.hand_size as i64
                                    + self.seat.view.runner.deck
                        {
                            continue;
                        }
                        let available = (rig.power
                            + usize::from(
                                rig.charge && (route.via.stealth || funding > 0 && charge > 0),
                            ))
                        .saturating_sub(prior.prior_power);
                        let take = if matches!(site.id.as_str(), "hq" | "rd") {
                            available.min(rig.limit)
                        } else {
                            0
                        };
                        for power in if first { 0..=take } else { take..=take } {
                            let width = rig.pile_width(
                                site,
                                route.via,
                                n,
                                power,
                                setup.event.map(|(_, extra)| extra),
                                prior.central,
                            );
                            let run = Run {
                                stake,
                                denial,
                                price,
                                accounts: funding,
                                shared,
                                upfront: setup.price + entry.credits,
                                basic: route.via.basic() && setup.event.is_none(),
                                income: route.income,
                                entry: (leg - setup.gift).max(0),
                                access: width,
                                prior_power: power,
                                central: matches!(site.id.as_str(), "rd" | "hq"),
                                finite: wall.single_use
                                    || reserve.programs > 0
                                    || n > 1
                                    || setup.retired.is_some(),
                                purged: wall.purged,
                                shield: wall.shield_used || reserve.saved > 0,
                            };
                            // Choose an attack before seeing which cards
                            // happened to be sampled.
                            let value = if n > 1 && site.id == "hq" {
                                rig.sample_hq(self.hq, width, n, power)
                                    .into_iter()
                                    .enumerate()
                                    .filter(|(_, p)| *p > 0.)
                                    .map(|(access, p)| p * visit(Run { access, ..run }))
                                    .sum()
                            } else {
                                visit(run)
                            };
                            best = best.max(value);
                        }
                    }
                }
                if delay == 0 {
                    break;
                }
            }
        }
        best
    }
}

impl Turn<'_> {
    /// Try the funded approach, then the next cheaper one whenever
    /// preserving credits could protect a root or another destination.
    /// The ceiling applies only to ice. Skipping ice leaves those
    /// credits available at the root and on subsequent approaches.
    fn commitments(
        &self,
        route: &Route<'_>,
        mut budget: i64,
        prior_rez: i64,
        mut threat: impl FnMut(i64, Guard) -> f64,
    ) -> f64 {
        let mut best = f64::INFINITY;
        loop {
            let wall = if prior_rez == 0 && budget == self.seat.credits {
                route.wall
            } else {
                self.seat
                    .guard_after(route.via.site, budget, defense::Layer::Current, prior_rez)
            };
            best = best.min(threat(budget, wall));
            if best <= 0. || wall.paid <= 0 || budget <= 0 {
                return best;
            }
            budget = wall.paid.min(budget) - 1;
        }
    }

    fn reply(&self, routes: &[Route<'_>], first: &Route<'_>, wall: Guard, setup: Setup) -> f64 {
        first.pile.defend(wall, self.seat.credits, |wall, prices| {
            self.sequence(routes, first, wall, prices, setup)
        })
    }

    fn sequence(
        &self,
        routes: &[Route<'_>],
        first: &Route<'_>,
        wall: Guard,
        prices: &[odds::Prizes],
        setup: Setup,
    ) -> f64 {
        let left = self.seat.credits - wall.paid;
        let follow = |a: Run<'_>| {
            let mut best = self.value(a, Run::default());
            if a.finite
                || a.price.clicks >= self.tools.clicks as i64
                || a.stake.is_some() && self.seat.steal_once(false)
            {
                return best;
            }
            if self.seat.view.run.is_none()
                && first.pile.site.id == "rd"
                && first.via.direct
                && setup.cards == 0
                && a.access == 1
                && a.prior_power == 0
                && !a.purged
                && a.price.cards == 0
                && let Some((chance, gain)) = a.stake.and_then(|p| p.after_steal(self.need))
                && let Some(cost) = {
                    let opening = wall.entry.visits(1, true, true);
                    let repeat = wall.entry.visits(1, false, false);
                    let mut again = a;
                    again.upfront -= opening.credits - repeat.credits;
                    again.price.clicks -= opening.clicks - repeat.clicks;
                    self.expense(a, again)
                }
                && let Some(before) = self.expense(a, Run::default())
            {
                // The additional visit pays the route again. Only the
                // branch with a fresh top needs another action.
                best += (gain - chance * (cost - before)).max(0.);
            }
            for next in routes {
                if first.pile.site.id == next.pile.site.id
                    || first.via.site.id == next.via.site.id
                    || !first.via.direct && !next.via.direct
                {
                    continue;
                }
                let delta = self.commitments(next, left, wall.shared_rez, |_, other| {
                    next.pile.defend(other, left, |other, quotes| {
                        if other.shield_used && a.shield || other.single_use && wall.single_use {
                            return 0.;
                        }
                        self.attacks(next, other, quotes, Setup::default(), a, |b| {
                            self.value(a, b)
                        })
                    })
                });
                best = best.max(delta);
            }
            best
        };
        // A stop can draw a purchase the Corp needs elsewhere. Model
        // one failed direct attempt, not a free transfer of rez money.
        if wall.stop && wall.paid > 0 && setup.cards == 0 && !wall.single_use {
            let entry = setup.entry(wall, first.via, 1, true, true);
            return follow(Run {
                upfront: entry.credits,
                basic: first.via.basic(),
                price: Spend {
                    clicks: first.via.clicks as i64 + entry.clicks,
                    cards: wall.grip + wall.mandatory_damage(),
                    ..Default::default()
                },
                purged: wall.purged,
                shield: wall.shield_used,
                ..Default::default()
            });
        }
        self.attacks(first, wall, prices, setup, Run::default(), follow)
    }

    /// The attacker selects the entry before the Corp buys a defense.
    /// Each continuation can retarget the remaining clicks. Avoid
    /// assuming the Corp must spend itself out of the second contest.
    fn approach(&self, routes: &[Route<'_>], route: &Route<'_>, answer: Option<PrintId>) -> f64 {
        let x = self.seat;
        self.commitments(route, x.credits, 0, |bank, wall| {
            let Some(id) = answer else {
                return self.reply(routes, route, wall, Setup::default());
            };
            // When reserving credits changes which defense is bought,
            // a tool can become unnecessary. Keep the bare route open.
            let mut best = if bank < x.credits {
                self.reply(routes, route, wall, Setup::default())
            } else {
                0_f64
            };
            forecast::answers(x, route.pile.site, route.via, wall, bank, id, |g, s| {
                best = best.max(self.reply(routes, route, g, s));
            });
            best
        })
    }
}

impl Seat<'_> {
    /// During a live approach use the same root purchases and attack
    /// prices as at installation. The entry click has already been
    /// paid, and neither wages nor extra draws are available mid-run.
    pub(in crate::corp) fn preserve_access_defense(
        &self,
        site: &Server,
        pass: Guard,
        pay: Guard,
    ) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        if run.no_access
            || run.no_steal
            || run.no_spend
            || run.source.is_some()
            || pay.stop
            || pay.paid <= pass.paid
            || !site.root_contents().any(|p| {
                !p.rezzed
                    && p.id.is_some_and(|id| {
                        SiteTax::from_print(id) != SiteTax::default()
                            || crate::runner::access_trace::restriction(p).is_some()
                    })
            })
        {
            return false;
        }
        let mut tools = Tools::new(self);
        let r = &self.view.runner;
        tools.clicks = 1 + r.clicks.max(0) as usize;
        let Some(pile) = Pile::new(self, site, &tools) else {
            return false;
        };
        if !pile.defenses.iter().any(|q| {
            q.cost.bank + pass.paid <= self.credits && q.cost.bank + pay.paid > self.credits
        }) {
            return false;
        }
        let turn = Turn {
            seat: self,
            bank: vec![r.credits; tools.clicks + 1],
            tools,
            cleared: Default::default(),
            hq: self.hand.len(),
            need: self.needed(),
        };
        let route = Route {
            pile: &pile,
            via: Entry::direct(site),
            funds: self.runner_accounts(site).ordinary,
            wall: pass,
            income: self.successful_run_income(&site.id),
        };
        let risk = |wall| turn.reply(&[], &route, wall, Setup::default());
        risk(pass) <= 0. && risk(pay) > 0.
    }

    /// One public position, one distribution over the hidden grip.
    /// Compare destinations before mixing over a possible card, so a
    /// single unknown card cannot be counted independently in two rooms.
    pub(in crate::corp) fn runner_reply(&self) -> f64 {
        let tools = Tools::new(self);
        let piles: Vec<_> = self
            .view
            .servers
            .iter()
            .filter_map(|site| Pile::new(self, site, &tools))
            .collect();
        let routes: Vec<_> = piles
            .iter()
            .flat_map(|pile| {
                self.entries(pile.site).into_iter().map(move |via| Route {
                    pile,
                    via,
                    funds: self.next_run_funds(via.site),
                    wall: self.guard(via.site, self.credits),
                    income: self.successful_run_income(&via.site.id),
                })
            })
            .collect();
        if routes.is_empty() {
            return 0.;
        }
        let turn = Turn {
            seat: self,
            bank: (0..=tools.clicks)
                .map(|n| self.contest_bank(n as i64))
                .collect(),
            tools,
            cleared: Default::default(),
            hq: self.reply_hq_size(self.hand.len()),
            need: self.needed(),
        };
        let mut best = routes
            .iter()
            .map(|r| turn.approach(&routes, r, None))
            .fold(0., f64::max);
        let mut answers = vec![];
        let unknown = forecast::candidates(self, |id, held, copies| {
            let value = routes
                .iter()
                .map(|r| turn.approach(&routes, r, Some(id)))
                .fold(0., f64::max);
            if held {
                best = best.max(value)
            } else if value > best {
                answers.push((copies, value));
            }
        });
        forecast::best_available(best, &answers, unknown, self.view.runner.deck as usize)
    }
}
