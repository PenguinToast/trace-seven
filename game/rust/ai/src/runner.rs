//! Plan from the Runner's visible board and remembered reveals. Every
//! encounter and follow-up run is repriced from current legal offers.
mod closing;
mod contest;
mod economy;
#[cfg(test)]
mod fixtures;
mod horizon;
mod planning;
mod preparation;
mod rig;
mod routes;
mod setup;
use super::*;
use trace7_rules::cards::{Access, Pump, ice::BreakPayment};

struct Approach {
    // Both risk fields use hundredths, like the route and menu quotes.
    risk: i64,
    anonymous: i64,
    clicks: i64,
    credits: i64,
    drained: i64,
    grip: i64,
    pending_install: bool,
}

fn site_tolls(site: &Server) -> impl Iterator<Item = (i64, i64)> + '_ {
    site.root
        .iter()
        .filter(|p| p.rezzed && !p.suppressed)
        .filter_map(|p| p.id.and_then(tolls::approach_toll))
}

/// Choosing a destination after the event was paid must not spend it twice.
/// A future attack may use the proceeds of its setup clicks, but its payout
/// only counts as a reward, never as money to get through the ice.
#[derive(Clone, Copy)]
enum Launch<'a> {
    Now,
    AfterCredits(i64),
    Prepared(preparation::Step<'a>),
}

fn matches_class(ice: &Seen, class: Class) -> bool {
    class.subtype().is_none_or(|name| {
        if matches!(class, Class::Barrier | Class::CodeGate | Class::Sentry)
            && ice.ice_types.is_some()
        {
            ice.ice_types
                .as_ref()
                .is_some_and(|types| types.contains(&name))
        } else {
            printed(ice).is_some_and(|p| p.has_subtype(name))
        }
    })
}

/// The printed contribution available to either planner before installing
/// or revealing a candidate. Never consult the actual hidden card.
pub(super) fn projected_strength(id: PrintId, server: &str, suppressed: bool) -> Option<i64> {
    let base = id.card().strength?;
    let bonus = definition(id)
        .and_then(|d| d.protection)
        .filter(|_| !suppressed)
        .map_or(0, |p| p.bonus(server));
    Some(i64::from(base + bonus))
}

impl Seat<'_> {
    pub(super) fn runner_plan(&self) -> Option<usize> {
        if self.practice
            && (self.level != ARCHITECT || self.view.phase == "choice")
            && !self.view.active.is_corp()
            && self.view.run.is_none()
        {
            return self.route_menu();
        }
        if self.level != ARCHITECT
            || !self.practice
            || self.view.phase != "action"
            || self.view.active.is_corp()
            || self.view.run.is_some()
        {
            return None;
        }
        if let Some(i) = self.winning_run().or_else(|| self.clear_tags()) {
            return Some(i);
        }
        let prepared = self.prepare_breakers();
        self.contest_remote(prepared.as_ref().map(|p| p.score))
            .or_else(|| prepared.map(|p| p.action))
            .or_else(|| self.economy_search())
            .or_else(|| self.draw_before_play())
            .or_else(|| {
                let pilot = self.route_menu()?;
                Some(
                    self.fund_trash_run(&self.view.offers[pilot])
                        .unwrap_or(pilot),
                )
            })
    }

    fn layers(&self) -> impl Iterator<Item = &Seen> {
        self.view.servers.iter().flat_map(|s| &s.ice)
    }

    pub(super) fn breaker_price(&self, tool: &Seen, ice: &Seen) -> Option<i64> {
        let strength = ice
            .strength
            .or_else(|| printed(ice)?.strength.map(i64::from))
            .unwrap_or_default();
        let rows = ice.subs.iter().filter(|s| !s.broken && !s.fired).count();
        self.breaker_price_at(tool, ice, strength, rows)
    }

    /// A hypothetical Corp install has no live subroutine rows yet.
    pub(super) fn breaker_price_at(
        &self,
        tool: &Seen,
        ice: &Seen,
        strength: i64,
        rows: usize,
    ) -> Option<i64> {
        let d = rules(tool)?;
        let breaker = d.breaker?;
        if !matches_class(ice, breaker.class)
            || tool.suppressed
            || !self.supports_layer(tool, ice, d)
        {
            return None;
        }
        let defending = i16::try_from(strength).ok()?;
        let start = i16::try_from(
            tool.strength
                .or_else(|| printed(tool)?.strength.map(i64::from))
                .unwrap_or_default(),
        )
        .ok()?;
        let gap = (i64::from(defending) - i64::from(start)).max(0);
        if let Some(fixed) = d.modifiers.iter().find_map(|m| match m {
            Modifier::BoostAndBreak { fixed } => Some(*fixed),
            _ => None,
        }) {
            let minimum = fixed.map_or(1, |(fee, _)| i64::from(fee));
            let fee = self.combined_fee(tool, ice, minimum);
            let rows = i64::try_from(rows.max(1)).ok()?;
            return if let Some((_, power)) = fixed {
                // The first activation to reach strength also breaks
                // rows. Only earlier activations are pure boosts.
                let n = i64::from(power).max(1);
                let boosts = ((gap + n - 1) / n - 1).max(0);
                let batches = (rows + n - 1) / n;
                Some((boosts + batches) * (minimum + fee))
            } else {
                Some(gap.max(rows) + fee)
            };
        }
        let amount = match breaker.pump {
            Pump::Fixed(n) | Pump::Power(n) | Pump::Virus(n) => i64::from(n),
            Pump::Icebreakers => {
                // A potential install contributes to its own pump as
                // soon as it joins the rig. A live copy is already there.
                let installed = self.rig().any(|p| std::ptr::eq(p, tool));
                self.rig()
                    .filter(|p| printed(p).is_some_and(|c| c.has_subtype("icebreaker")))
                    .count() as i64
                    + i64::from(!installed)
            }
        };
        if gap > 0 && amount <= 0 {
            return None;
        }
        let boosts = (gap + amount.max(1) - 1) / amount.max(1);
        let boosted = i16::try_from(i64::from(start) + boosts * amount).ok()?;
        if breaker
            .target_strength
            .restriction(defending, boosted)
            .is_some()
        {
            return None;
        }
        let batches = rows
            .max(1)
            .div_ceil(usize::from(breaker.break_count.max(1))) as i64;
        if batches > 1
            && matches!(
                breaker.payment,
                BreakPayment::OncePerEncounter | BreakPayment::TrashSelf
            )
        {
            return None;
        }
        for key in ["power", "virus"] {
            let pump = if breaker.pump.counter() == Some(key) {
                boosts
            } else {
                0
            };
            let cost = breaker
                .payment
                .counter()
                .filter(|(k, _)| *k == key)
                .map_or(0, |(_, n)| batches * i64::from(n));
            if cost + pump
                > if key == "power" {
                    tool.counters.power
                } else {
                    tool.counters.virus
                }
            {
                return None;
            }
        }
        Some(boosts * i64::from(breaker.pump_cost) + batches * i64::from(breaker.break_cost))
    }

    pub(super) fn route_price(&self, ice: &Seen) -> Option<i64> {
        self.rig().filter_map(|p| self.breaker_price(p, ice)).min()
    }

    fn reward(
        &self,
        site: &Server,
        access: Access,
        via: Option<PrintId>,
        mut estimate: Option<f64>,
        grip: i64,
    ) -> i64 {
        let name = site.id.as_str();
        let memory = &self.memory.runs;
        let visits = memory.visits(name);
        let repeat = memory.repeated(
            self.view,
            name,
            self.level,
            self.opponent.is_some(),
            access == Access::Bottom,
        );
        let corp = &self.view.corp;
        let threat = near_win(corp, 2) || near_win(&self.view.runner, 2);
        let remote = !matches!(name, "hq" | "rd" | "archives");

        let root = site
            .root
            .iter()
            .map(|p| {
                let known = p
                    .print()
                    .or_else(|| self.memory.knowledge.known_root(&p.uid));
                if known.is_some_and(|print| print.card().kind == Kind::Agenda) {
                    return if threat { 210 } else { 139 };
                }
                if known.is_none() {
                    // A substituted breach may have revealed only the
                    // removed upgrade. Try the remaining unknown once.
                    if repeat
                        && remote
                        && !self.view.mission
                        && (visits > 1 || site.root.len() != 1)
                    {
                        return 0;
                    }
                    let placed = p.counters.advancement;
                    let base = match self.level {
                        APPRENTICE => 40,
                        ARCHITECT => 95,
                        _ => 88,
                    } + if placed == 0 {
                        0
                    } else if self.level == ARCHITECT {
                        50
                    } else {
                        30
                    };
                    if !remote || !self.practice || self.level != ARCHITECT {
                        return base;
                    }
                    let odds = *estimate.get_or_insert_with(|| {
                        self.memory
                            .knowledge
                            .remote(self.view, site, self.opponent)
                            .estimate
                    });
                    // As in the other Runner scores, one reward point
                    // corresponds to ten rank units. A good read cannot
                    // justify a run with too few cards to take the hit.
                    let premium = (120.0 * (odds - 0.55)).round() as i64;
                    if self.ambush_shortfall(site, grip) {
                        return base + premium.min(0);
                    }
                    return base + premium;
                }
                if repeat && remote && !self.view.mission {
                    0
                } else {
                    // A known income asset is an opportunity to deny
                    // money only while it still has a payout to deny.
                    let funded = self.credits >= 3
                        || known.is_some_and(|id| {
                            id.card()
                                .trash
                                .is_some_and(|fee| i64::from(fee) <= self.trash_credits(id))
                        });
                    let pressure = remote
                        && !self.view.heist
                        && corp.credits < 8
                        && site.root.len() == 1
                        && !p.suppressed
                        && (p.counters.credit == 0 || p.counters.credit > 3)
                        && known.and_then(definition).is_some_and(income);
                    if self.level == ARCHITECT {
                        (if funded { 48 } else { 15 }) + if pressure { 22 } else { 0 }
                    } else {
                        15
                    }
                }
            })
            .max()
            .unwrap_or(0);
        let hq = if self.level == ARCHITECT { 37 } else { 43 };
        let rd = if self.level == ARCHITECT { 39 } else { 46 };
        let central_reward = match name {
            "archives" if corp.discard.iter().any(agenda) => 160,
            "archives" if corp.discard.iter().any(|p| p.id.is_none()) => 34,
            "archives" => 4,
            "rd" if corp.deck > 0 => {
                let count = self.access_width(true, access, via).max(1) as usize;
                let listed = self.opponent.is_some() && access != Access::Bottom;
                let prefix = || self.memory.knowledge.prefix().take(count);
                if listed && prefix().any(|id| id.card().kind == Kind::Agenda) {
                    if threat { 210 } else { 139 }
                } else if listed && prefix().count() >= count {
                    0
                } else if !repeat || self.view.mission || access != Access::None {
                    rd
                } else {
                    0
                }
            }
            "hq" if corp.hand_size > 0 => {
                let n = corp.hand_size as i64;
                let known = || self.memory.knowledge.known_hq();
                if self.opponent.is_some() && known().any(|id| id.card().kind == Kind::Agenda) {
                    if n == 1 {
                        if threat { 210 } else { 139 }
                    } else {
                        hq + 45 / n
                    }
                } else if self.opponent.is_some() && known().count() >= corp.hand_size {
                    0
                } else if !repeat {
                    hq
                } else if n == 1 {
                    0
                } else {
                    // HQ can yield a different card, but with diminishing
                    // returns as the Runner repeats the same approach.
                    let penalty = if self.level == ARCHITECT { 27 } else { 23 };
                    hq - penalty * i64::from(visits.max(1))
                }
            }
            _ => 0,
        };
        let multi = if name == "hq"
            && !repeat
            && self.rig().filter_map(rules).any(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::FirstBreachHq(_)))
            }) {
            18
        } else {
            0
        };
        let bonus = if repeat || central_reward <= 0 {
            0
        } else {
            self.central_bonus(site)
        };
        // The unrounded HQ value is 3.65. Keep the five-cent difference
        // while comparing close central alternatives and planned setups.
        let central = 10 * (central_reward + multi) + bonus
            - if self.level == ARCHITECT
                && name == "hq"
                && central_reward > 0
                && central_reward <= hq
            {
                5
            } else {
                0
            };
        if self.level != ARCHITECT && central_reward > 0 {
            return central - if name == "rd" { 5 } else { 0 };
        }
        (root * 10).max(central)
    }

    fn central_bonus(&self, site: &Server) -> i64 {
        match site.id.as_str() {
            "archives" => {
                let unseen = self
                    .view
                    .corp
                    .discard
                    .iter()
                    .filter(|p| p.id.is_none())
                    .take(4)
                    .count() as i64;
                return 55 * unseen;
            }
            "rd" | "hq" => (),
            _ => return 0,
        }
        // Registered quantities or cards already held reveal what the
        // deck rewards. Never look at the order of the remaining stack.
        let rd_engine = |d: &Definition| {
            d.ai.iter().any(|h| {
                matches!(
                    h,
                    Hint::Setup(trace7_rules::cards::ai::Setup::GrowingAccess)
                )
            }) || d
                .modifiers
                .iter()
                .any(|m| matches!(m, Modifier::ExtraBreach(trace7_rules::cards::Target::Rd, _)))
                || d.play.iter().any(
                    |e| matches!(e,Effect::StartRun(plan) if plan.extra_access == Access::Bottom),
                )
        };
        let runs_rd = site.id == "rd"
            && match self.own {
                Some(list) => list
                    .iter()
                    .any(|(&id, &n)| n > 0 && definition(id).is_some_and(rd_engine)),
                None => self.rig().chain(self.hand).filter_map(rules).any(rd_engine),
            };
        let closing = self.level == ARCHITECT
            && !self.memory.runs.successful()
            && self.hand.len() >= 3
            && self.clicks <= 2
            && !self.view.heist;
        45 * (i64::from(runs_rd) + i64::from(site.marked)) + 135 * i64::from(closing)
    }

    /// Layer costs share one bank. A sequence of survivable hits can
    /// flatline the Runner even though no single subroutine would do so.
    pub(super) fn passage(&self, layers: &[Seen], budget: i64, grip: i64) -> Option<i64> {
        let site = self.view.run.as_ref().map_or("", |r| r.server.as_str());
        self.approach_cost(site, layers.iter(), budget, grip, 0, None)
            .map(|a| a.risk)
    }

    fn approach_cost<'p>(
        &self,
        site: &str,
        layers: impl DoubleEndedIterator<Item = &'p Seen>,
        mut budget: i64,
        mut grip: i64,
        rez_tax: i64,
        mut approach: Option<routes::Entry<'_>>,
    ) -> Option<Approach> {
        let remote = !matches!(site, "hq" | "rd" | "archives");
        let mut penalty = 0;
        let mut drained = 0;
        let tool = approach.as_ref().and_then(|e| e.setup.install);
        let mut anonymous = 0;
        for ice in layers.rev() {
            if !ice.rezzed {
                let bank = self.view.corp.credits - rez_tax;
                if bank <= 0
                    || printed(ice).is_some_and(|p| i64::from(p.cost.unwrap_or_default()) > bank)
                {
                    continue;
                }
                let coverage = self.breaker_count() + usize::from(tool.is_some());
                if self.level == ARCHITECT {
                    let share = if ice.print().is_some() {
                        if self.route_price(ice).is_some()
                            || tool
                                .and_then(|t| self.breaker_price(t, ice))
                                .is_some_and(|n| n <= budget)
                        {
                            0.0
                        } else {
                            1.0
                        }
                    } else {
                        self.uncovered_after(bank, Some(ice), None, tool)
                            .unwrap_or_else(|| (3usize.saturating_sub(coverage) as f64) / 3.0)
                    };
                    let reserve = if remote { 270. } else { 108. };
                    let short = if budget >= 4 {
                        0
                    } else if remote {
                        200
                    } else {
                        70
                    };
                    let uncertain = (share * reserve).round() as i64 + short;
                    anonymous += uncertain;
                    penalty += 25 + uncertain;
                } else {
                    penalty += if coverage >= 2 { 40 } else { 90 };
                }
                if bank >= 4 && grip < 2 {
                    penalty += 300;
                }
                continue;
            }
            let risk = self.ice_threat(ice);
            if risk == 0 {
                continue;
            }
            let quote = self
                .route_price(ice)
                .into_iter()
                .chain(tool.and_then(|p| self.breaker_price(p, ice)))
                .min()
                .filter(|price| *price <= budget);
            if let Some(entry) = &mut approach {
                if let Some(clear) = routes::tag_passage(ice) {
                    let fee = clear.min(quote.unwrap_or(clear));
                    if self.tag_stops_run(site) {
                        return None;
                    }
                    penalty += 100;
                    if fee <= budget {
                        budget -= fee;
                    } else {
                        // The replacement cost of clearing a tag is not an
                        // entry fee. The Runner can take the unbroken rows
                        // instead. Price that risk as openIce does.
                        let rows = ice.subs.iter().filter(|s| !s.broken && !s.fired).count();
                        penalty += 50 * rows as i64 + 180;
                    }
                } else if let Some(loss) = entry
                    .loss(ice, budget)
                    .filter(|loss| quote.is_none_or(|price| *loss < price))
                {
                    entry.cash -= loss;
                    drained += loss;
                    budget -= loss;
                } else if let Some(price) = quote {
                    budget -= price;
                } else {
                    penalty += 10 * entry.unbroken(self, ice, grip)?;
                    grip -= self.unbroken_damage(ice);
                    if grip < 0 {
                        return None;
                    }
                }
                continue;
            }
            if let Some(price) = quote {
                penalty += price.min(12) * 40;
                budget -= price;
            } else {
                let damage = self.unbroken_damage(ice);
                grip -= damage;
                if grip < 0 || risk >= 75 {
                    return None;
                }
                penalty += if self.level == APPRENTICE { 5 } else { 10 } * risk;
                if damage > 0 && grip == 0 {
                    penalty += 250;
                }
            }
        }
        if let Some(entry) = &mut approach {
            let target = self.server(site);
            for (price, clicks) in site_tolls(target) {
                // Ice may have consumed the clicks needed to pass the toll.
                // Keep enough permanent credits for a known steal, but spend
                // expiring run money when it would preserve scarce clicks.
                let cash = entry.cash.min(budget);
                let hosted = budget - cash;
                if self.pay_approach_toll(target, price, clicks, entry.clicks, cash, hosted) {
                    if budget < price {
                        return None;
                    }
                    budget -= price;
                } else {
                    entry.clicks -= clicks;
                    penalty += 150;
                }
            }
        }
        Some(Approach {
            risk: penalty,
            anonymous,
            clicks: approach.map_or(0, |a| a.clicks),
            credits: budget,
            drained,
            grip,
            pending_install: approach.is_some_and(|e| e.pending_install),
        })
    }

    pub(super) fn run(&self, name: &str, fee: i64) -> i64 {
        // In an event's second menu the credit and click were already paid.
        let via = self.memory.runs.pending_source(self.view);
        let plan = via.and_then(definition).and_then(|d| {
            d.play
                .iter()
                .chain(d.abilities.iter().flat_map(|a| a.effects()))
                .find_map(|e| match e {
                    Effect::StartRun(run) => Some(run),
                    _ => None,
                })
        });
        // A basic run still needs its click. A second destination menu
        // follows payment and must use the remaining budget as-is.
        let clicks = i64::from(self.view.phase == "action");
        self.route(name, via, fee, clicks, plan, Launch::Now)
    }

    pub(super) fn offered_route(&self, selected: &Offer, name: &str) -> i64 {
        let plan = runs::run_plan(selected);
        self.route(
            name,
            selected.id,
            cost(selected),
            selected.click_cost,
            plan,
            Launch::Now,
        )
    }

    fn route(
        &self,
        name: &str,
        via: Option<PrintId>,
        fee: i64,
        clicks: i64,
        plan: Option<&trace7_rules::cards::Run>,
        launch: Launch<'_>,
    ) -> i64 {
        (self.route_cents(name, via, fee, clicks, plan, launch) + 5) / 10
    }

    fn route_cents(
        &self,
        name: &str,
        via: Option<PrintId>,
        fee: i64,
        clicks: i64,
        plan: Option<&trace7_rules::cards::Run>,
        launch: Launch<'_>,
    ) -> i64 {
        let access = plan.map_or(Access::None, |p| p.extra_access);
        let setup = match launch {
            Launch::Prepared(step) => step,
            Launch::Now => preparation::Step::default(),
            Launch::AfterCredits(n) => preparation::Step {
                income: n,
                ..Default::default()
            },
        };
        // The destination menu follows payment, but precedes run
        // creation. Temporary credits still fund the approach.
        let funds = plan.map_or(0, |p| i64::from(p.credits));
        let tax = plan.map_or(0, |p| i64::from(p.rez_tax));
        let target = self.server(name);
        if self.practice
            && self
                .memory
                .runs
                .repeats_stop(self.view, target, via, clicks)
        {
            return 0;
        }
        let forecast = if self.opponent.is_some() && !matches!(name, "hq" | "rd" | "archives") {
            self.remote_forecast_at(target, self.credits + setup.income)
        } else {
            None
        };
        let cash = self.credits + setup.income - fee;
        let budget = cash + self.view.corp.bad_pub + funds;
        let event =
            self.view.phase == "action" && via.is_some_and(|id| id.card().kind == Kind::Event);
        let grip = self.hand.len() as i64 + setup.draw
            - i64::from(setup.used.is_some())
            - i64::from(setup.install.is_some())
            - i64::from(event);
        let mut value = self.reward(
            target,
            access,
            via,
            forecast.as_ref().map(|f| f.agenda),
            grip,
        );
        if value <= 0 {
            return 0;
        }
        let entry = self.practice.then_some(routes::Entry {
            event: via.filter(|_| event),
            clicks: self.clicks - clicks,
            cash,
            setup,
            pending_install: false,
        });
        let Some(after) = self.approach_cost(name, target.ice.iter(), budget, grip, tax, entry)
        else {
            return 0;
        };
        if self.practice {
            let attack = entry.map(|entry| contest::Attack {
                value,
                budget,
                grip,
                tax,
                entry,
            });
            if let (Some(attack), Some(forecast)) = (attack, &forecast) {
                value += self.contest_bid(target, attack, &after, forecast);
            }
            // Temporary funds can pay for breaks, not for playing the
            // event that supplied them. Charge permanent credits once.
            let hard = self.level == ARCHITECT;
            value -= if hard { 58 } else { 36 } * after.drained.max(cash - after.credits);
            value = self.route_access_value(target, plan, via, budget - after.credits, value);
            if hard && self.opponent.is_some() && !self.view.heist && !self.view.mission {
                let success = routes::success_income(via);
                let pool = (cash - after.drained).min(after.credits).max(0) + success;
                let Some(cost) = self.asset_investment(target, via, pool, after.credits + success)
                else {
                    return 0;
                };
                value -= cost;
            }
            if hard && self.opponent.is_some() && matches!(name, "hq" | "rd") {
                let at_access =
                    |path: &Approach| self.closing_pressure(target, access, via, path, path.clicks);
                let mut pressure = at_access(&after);
                if pressure > 0.
                    && target.ice.iter().any(|ice| !ice.rezzed)
                    && let Some(attack) = attack
                    && let Some((_, weighted)) = self.breach_forecast(target, attack, 6, at_access)
                {
                    pressure = weighted;
                }
                value += (100. * pressure).round() as i64;
            }
            if !matches!(name, "hq" | "rd" | "archives") {
                value -= 100 * self.known_access_damage(target).min(after.grip.max(0));
            }
            if self.level != APPRENTICE
                && self.view.runner.deck > setup.draw
                && self.ambush_shortfall(target, grip)
            {
                value -= if hard { 1500 } else { 1100 };
            }
            // A run which looked survivable at launch may have spent
            // the last cover card on ice. Recheck at access separately.
            if hard
                && self.opponent.is_some()
                && self.ambush_shortfall(target, after.grip)
                && (self.view.runner.deck > setup.draw
                    || !near_win(&self.view.corp, 2)
                    || !target.root.iter().any(|p| p.counters.advancement > 0))
            {
                let win = forecast
                    .as_ref()
                    .map_or(0., |f| f.decisive_contest(self.view, target, &after));
                if win <= 0.5 {
                    return 0;
                }
                value -= (2000. * (1. - win)).round() as i64;
            }
            // A loss from the pool doesn't spend any of the event's
            // credits. The whole allowance can still cover unknown ice.
            if funds > 0
                && after.credits + after.drained == budget
                && target.ice.iter().any(|p| !p.rezzed)
                && (self.breaker_count() > 0 || setup.install.is_some())
            {
                value += 55;
            }
        }
        let denied = if tax > 0 && self.view.corp.credits > 0 {
            target.ice.iter().filter(|card| !card.rezzed).count() as i64
        } else {
            0
        };
        let later = self.level == APPRENTICE
            && self
                .view
                .servers
                .iter()
                .any(|server| self.memory.runs.visits(&server.id) > 0);
        let revenue = plan.map_or(0, |p| {
            i64::from(p.take_on_success + p.gain_after_success) + routes::success_income(via)
        });
        let investment = (fee + after.drained.max(cash - after.credits) - revenue).max(0);
        let fresh = self.fresh_central(target, access, &after, via, investment);
        // Include income that resolves even if the Corp stops the run.
        // A costly approach can be worth trying for that payout alone.
        let payout = if plan.is_some_and(|p| p.gain_after > 0) {
            50
        } else {
            0
        };
        let tax = if self.level == ARCHITECT { 58 } else { 36 };
        let spent = if self.practice {
            after.drained.max(cash - after.credits)
        } else {
            0
        };
        if after.pending_install {
            value = value.min(1000);
        }
        let net =
            value + fresh + 10 * payout - after.risk - if later { 300 } else { 0 } + 65 * denied;
        let mut risk = 0;
        if self.opponent.is_some()
            && event
            && let Some(entry) = entry
            && plan
                .is_some_and(|p| p.rez_tax == 0 && !p.add_printed_rez && p.ice_rez_limit != Some(0))
            && via
                .and_then(definition)
                .is_some_and(|d| d.run_notes.bypasses.is_empty())
        {
            let remaining = (after.credits - (cash - spent)).max(0);
            let chance = self.event_stop_risk(target, entry, cash + remaining);
            risk = ((net + tax * spent).max(0) as f64 * chance * chance).round() as i64;
        }
        net - risk - tax * fee
    }

    // Limit elective actions to their own printed mode and a real click
    // commitment. Free paid-window abilities can otherwise reoffer forever.
    pub(super) fn runner_click(&self, action: &Offer) -> i64 {
        let Some(d) = rules(action) else {
            return 0;
        };
        let mut options = d.abilities.iter().filter(|ability| {
            let mode = ability.mode.and_then(|x| x.id);
            let order = ability.mode.and_then(|x| x.order).map(u64::from);
            mode == action.ability_mode && order == action.ability_order.map(u64::from)
        });
        let Some(ability) = options.next() else {
            return 0;
        };
        if options.next().is_some() || !matches!(ability.cost.clicks(), Some(1..)) {
            return 0;
        }
        if let Some(score) = self.payout_priority(action, d) {
            return score;
        }
        let mut best = 0;
        for effect in ability.effects() {
            match effect {
                Effect::StartRun(plan) => {
                    let route = action
                        .run_targets
                        .iter()
                        .map(String::as_str)
                        .chain(runs::fixed(plan.target).filter(|_| action.run_targets.is_empty()))
                        .map(|site| self.offered_route(action, site))
                        .max()
                        .unwrap_or_default();
                    if route <= 0 {
                        continue;
                    }
                    if self.practice {
                        // The full approach already prices the success payout
                        // and the access depth. The ability is its entry point.
                        best = best.max(route);
                        continue;
                    }
                    let extra = match plan.extra_access {
                        Access::Extra(n) => i64::from(n),
                        Access::Virus => self
                            .rig()
                            .find(|p| action.card.as_deref() == Some(&p.uid))
                            .map_or(0, |p| p.counters.virus),
                        _ => 0,
                    };
                    let access_value = if self.level == ARCHITECT { 15 } else { 19 };
                    let growth = i64::from(plan.extra_access == Access::Virus) * 8;
                    let credits = i64::from(plan.gain_after_success + plan.take_on_success);
                    best = best.max(
                        route
                            + extra.min(3) * access_value
                            + growth
                            + credits * if self.credits < 8 { 10 } else { 5 },
                    );
                }
                Effect::Draw(n) if *n >= 2 && self.hand.len() < 4 => best = best.max(109),
                Effect::Gain(n) if i64::from(*n) - cost(action) > 1 && self.credits < 6 => {
                    best = best.max(104)
                }
                _ => (),
            }
        }
        best
    }

    pub(super) fn runner_play(&self, action: &Offer, face: &Card, d: &Definition) -> i64 {
        let price = cost(action);
        let targets = &action.run_targets;
        if !targets.is_empty() {
            let plan = runs::run_plan(action);
            let funds = plan.map_or(0, |plan| i64::from(plan.credits));
            return targets
                .iter()
                .map(String::as_str)
                .map(|name| {
                    let route = self.offered_route(action, name);
                    if route <= 0 {
                        return 0;
                    }
                    if self.practice {
                        return route;
                    }
                    let depth = self.server(name).ice.len() as i64;
                    let bonus = if let Some(Access::Extra(n)) = plan.map(|p| p.extra_access) {
                        let rate = if self.level == ARCHITECT { 15 } else { 19 };
                        i64::from(n.min(3)) * rate
                    } else if funds > 0
                        && self.credits < 3
                        && (depth > 0 || !self.server(name).root.is_empty())
                    {
                        9
                    } else {
                        0
                    };
                    route + bonus
                })
                .max()
                .unwrap_or(0);
        }
        if self.worth_discount(face, d) {
            return self.priced(86, price);
        }
        if self.installed(&face.id) {
            return 0;
        }
        if face.kind == Kind::Program {
            let player = &self.view.runner;
            if player.memory + i64::from(face.memory.unwrap_or_default()) > player.max_memory {
                return 0;
            }
        }
        if let Some(score) = self.setup_priority(action, d) {
            return score;
        }
        if let Some(b) = d.breaker {
            return self.breaker_install(action, b);
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::Memory(_) | Modifier::MemoryPerPoint))
            && self
                .hand
                .iter()
                .any(|p| rules(p).is_some_and(|d| d.breaker.is_some()))
            && self.view.runner.memory >= self.view.runner.max_memory
        {
            return 103;
        }
        if d.ai.iter().any(|h| matches!(h, Hint::DeferredIncome)) {
            return 87;
        }
        if d.prevention.is_some() && self.credits - price >= 2 {
            return 76;
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::ExtraBreach(_, _) | Modifier::RunCredits))
        {
            return 91;
        }
        0
    }
}
