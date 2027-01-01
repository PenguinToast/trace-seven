//! Price a complete approach with one bank for all layers. Only a route
//! that becomes more reachable than the existing rig justifies setup.
pub(in crate::runner) mod defense;
mod draw;
use super::*;
use trace7_rules::cards::{Event, effects};

struct Route {
    weight: f64,
    credits: i64,
    clicks: i64,
}

#[derive(Default)]
struct Reach {
    mass: f64,
    required: i64,
}

struct Kit<'a> {
    tools: Vec<&'a Tool>,
    now: Vec<Route>,
    opening: Vec<Route>,
    affordable: f64,
}

// Cache only the ability terms. Two purchases at the same site can
// leave quite different balances for the very same printed breaker.
struct BreakQuotes<'a> {
    guard: &'a Seen,
    installed: Vec<(&'a Seen, Option<LayerCost<'a>>)>,
    alternatives: Vec<LayerCost<'a>>,
    candidates: Vec<(PrintId, i64, Option<LayerCost<'a>>)>,
}

impl<'a> BreakQuotes<'a> {
    fn price(seat: &Seat<'_>, guard: &Seen, tool: &Seen, increase: i64) -> Option<BreakCost> {
        let rule = rules(tool)?.breaker?;
        if rule.pump.counter().is_some()
            || !matches!(
                rule.payment,
                BreakPayment::Credits | BreakPayment::OncePerEncounter
            )
        {
            return None;
        }
        seat.breaker_quote_after(
            tool,
            guard,
            seat.encounter_strength(guard),
            seat.breaks_needed(guard),
            increase,
        )
    }

    fn new(seat: &'a Seat<'_>, guard: &'a Seen, tag_fee: Option<i64>) -> Self {
        let installed = seat
            .rig()
            .filter(|p| rules(*p).is_some_and(|d| d.breaker.is_some()))
            .map(|tool| {
                (
                    tool,
                    Self::price(seat, guard, tool, 0).map(|p| LayerCost::ability(guard, tool, p)),
                )
            })
            .collect();
        let alternatives = seat
            .accessory_price(guard)
            .map(LayerCost::bypass)
            .into_iter()
            .chain(tag_fee.map(LayerCost::bypass))
            .collect();
        Self {
            guard,
            installed,
            alternatives,
            candidates: Vec::new(),
        }
    }

    fn cheapest(
        &mut self,
        seat: &'a Seat<'_>,
        site: &Server,
        tools: &[&Tool],
        path: &Passage,
    ) -> Option<LayerCost<'a>> {
        tools
            .iter()
            .filter_map(|tool| {
                let bonus = path.funds.increases.bonus(None, Some(tool.id));
                if let Some((_, _, price)) = self
                    .candidates
                    .iter()
                    .find(|(id, n, _)| *id == tool.id && *n == bonus)
                {
                    return *price;
                }
                let face = seat.grip_install(tool.id).program(site);
                let quote = Self::price(seat, self.guard, &face, bonus)
                    .map(|cost| LayerCost::activations(self.guard, Some(tool.id), None, cost));
                self.candidates.push((tool.id, bonus, quote));
                quote
            })
            .chain(self.installed.iter().filter_map(|&(tool, initial)| {
                let bonus = path.funds.increases.on(tool);
                if bonus == 0 {
                    return initial;
                }
                Some(LayerCost::ability(
                    self.guard,
                    tool,
                    Self::price(seat, self.guard, tool, bonus)?,
                ))
            }))
            .chain(self.alternatives.iter().copied())
            .filter(|bill| bill.eligible(&path.funds.held))
            .min_by_key(|bill| (path.cost(*bill), bill.total()))
    }
}

/// A reply gets its own balances. The bank here is a ceiling for
/// exploring answers. Undo unused cash when stating the required bank.
struct Passage {
    bank: i64,
    funds: allocation::RouteFunds<'static>,
    clicks: i64,
    reserve: i64,
}

impl Passage {
    fn new(bank: i64, grant: i64, accounts: &crate::accounts::RunnerAccounts) -> Self {
        Self {
            bank,
            funds: allocation::RouteFunds::new(
                bank,
                grant + accounts.ordinary,
                accounts.program.clone(),
            ),
            clicks: 0,
            reserve: 0,
        }
    }

    fn temporary(&self) -> i64 {
        self.funds.available() - self.funds.pool
    }

    fn needed(&self, fee: i64) -> i64 {
        self.reserve
            .max(self.bank - self.funds.pool + (fee - self.temporary()).max(0))
    }

    fn cost(&self, bill: LayerCost<'_>) -> i64 {
        let payment = bill.estimate(self.funds.pool, self.temporary(), &self.funds.held);
        payment.pool + payment.temporary
    }

    fn pay(&mut self, bill: LayerCost<'_>) {
        if self.funds.pay(bill).is_none() {
            self.clicks = 4;
        }
    }

    fn approach(&mut self, seat: &Seat<'_>, site: &Server) {
        for (price, clicks) in site_tolls(site) {
            if seat.pay_approach_toll(
                site,
                price,
                clicks,
                3 - self.clicks,
                self.funds.pool,
                self.temporary(),
            ) {
                self.pay(LayerCost::bypass(price));
            } else {
                self.clicks += clicks;
            }
        }
    }

    /// Return whether the Runner accepts the unbroken damage.
    fn cross(
        &mut self,
        seat: &Seat<'_>,
        guard: &Seen,
        quote: Option<LayerCost<'_>>,
        allow_hit: bool,
    ) -> bool {
        let quote = quote
            .into_iter()
            .chain(
                crate::tolls::row_tolls(&guard.subs)
                    .filter(|&fee| {
                        self.needed(fee) <= self.bank
                            || guard
                                .subs
                                .iter()
                                .any(|r| r.unresolved() && r.effect.end.is_some())
                    })
                    .map(LayerCost::bypass),
            )
            .min_by_key(|bill| self.cost(*bill));
        if let Some(pass) = guard.pool_pass()
            && quote.is_none_or(|bill| pass.loss < self.cost(bill))
            && pass.available(self.funds.pool)
        {
            self.funds.pool -= pass.loss;
            self.reserve = self.reserve.max(self.bank - self.funds.pool + pass.reserve);
        } else if let Some(bill) = quote
            && self.funds.cross(seat, bill, false).is_some()
        {
            // The next layer receives both the remaining funds and earned strength.
        } else if let Some((clicks, credits)) =
            printed_break(guard, &seat.view.runner).filter(|(_, n)| self.needed(*n) <= self.bank)
        {
            self.clicks += clicks;
            self.pay(LayerCost::bypass(credits));
        } else if allow_hit
            && (quote.is_none() || routes::tag_passage(guard, &seat.view.runner).is_some())
        {
            // The price of clearing a tag later is a planning cost. If
            // the Runner cannot cover it, the tag still permits passage.
            return true;
        } else {
            self.clicks = 4;
        }
        false
    }
}

impl Kit<'_> {
    fn reach(&self, bank: i64, clicks: i64, rate: i64, window: InstallWindow) -> Reach {
        let routes = if window.next_turn() {
            &self.opening
        } else {
            &self.now
        };
        let mut r = Reach::default();
        for p in routes {
            if p.clicks <= clicks.min(4) && p.credits <= bank + rate * (clicks - p.clicks) {
                r.mass += p.weight;
                r.required = r.required.max(p.credits);
            }
        }
        r
    }
}

struct Line<'a> {
    kit: &'a Kit<'a>,
    fetch: Option<PrintId>,
    value: f64,
    #[cfg(test)]
    paid: Reach,
}

impl Line<'_> {
    fn needs(&self) -> impl Iterator<Item = (PrintId, u16)> + '_ {
        self.kit
            .tools
            .iter()
            .filter(|t| t.held.is_none() && Some(t.id) != self.fetch)
            .map(|t| (t.id, t.count))
    }
}

impl Seat<'_> {
    pub(super) fn prepare_layers(
        &self,
        tools: &[Tool],
        pool: &List,
        steps: &[(usize, Step, f64)],
        mut best: f64,
    ) -> Option<Plan> {
        let mut plan = None;
        let payouts = [0, 1, 2].map(|turn| {
            self.rig()
                .filter(|p| !p.suppressed)
                .map(|p| {
                    let rate =
                        p.id.into_iter()
                            .flat_map(|id| effects(id, Event::TurnStarted))
                            .filter_map(|fx| match fx {
                                Effect::Take(n) => Some(i64::from(n)),
                                _ => None,
                            })
                            .sum::<i64>();
                    (rate * turn).min(p.counters.credit)
                })
                .sum::<i64>()
        });
        // Bound the forecast by what can actually be banked on this
        // timeline. A paid break at a fictitious infinite bank can hide
        // an affordable click break or a different approach-toll choice.
        let max_bank = payouts[2]
            + steps
                .iter()
                .map(|(_, step, _)| self.credits + step.income + self.clicks - step.clicks + 8)
                .max()?;
        for (index, site) in self.view.servers.iter().enumerate() {
            if site.ice.len() < 2 || site.id == "archives" {
                continue;
            }
            let remote = !matches!(site.id.as_str(), "hq" | "rd");
            let staged = remote && site.root_slots().is_empty();
            let kits = self.kits(index, tools, pool, staged, max_bank);
            let Some(current) = kits.first() else {
                continue;
            };
            let now = current
                .reach(self.credits, 4, 0, InstallWindow::Current)
                .mass
                .max(current.affordable);
            if now >= 0.98 {
                continue;
            }
            let (weight, window) = if remote {
                (1.1, self.score_window(site))
            } else {
                let width = self.access_width(site.id == "rd", Access::None, None);
                ((0.6 + 0.2 * width as f64).min(1.2), self.fast_window().1)
            };
            let mut hits = Vec::with_capacity(kits.len());
            for &(action, step, base) in steps {
                let funding = matches!(step.choice, Preparation::Fund);
                let install = matches!(step.choice, Preparation::Install(_));
                let drawn = if let Preparation::Draw(n) = step.choice {
                    n
                } else {
                    0
                };
                for (turn, &income) in payouts.iter().enumerate().skip(usize::from(staged)) {
                    let bank = self.credits + income + if install { 0 } else { step.income };
                    let clicks = self.clicks - step.clicks + turn as i64 * 4;
                    let extra = if funding {
                        0
                    } else {
                        4.min(self.view.runner.deck - drawn).min(clicks - 1)
                    };
                    for n in 0..=extra {
                        hits.clear();
                        for kit in &kits {
                            let mut missing = kit.tools.iter().filter(|t| t.held.is_none());
                            let fetch = match step.choice {
                                Preparation::Search => {
                                    let Some(t) = missing.next() else { continue };
                                    Some(t.id)
                                }
                                Preparation::Install(i)
                                    if !kit.tools.iter().any(|t| t.held == Some(i)) =>
                                {
                                    continue;
                                }
                                _ => None,
                            };
                            let need = missing.count() as i64;
                            if drawn + n < need || need == 0 && drawn + n != 0 {
                                continue;
                            }
                            let spare = clicks - n - kit.tools.len() as i64 + i64::from(install);
                            let purchase = step.install_window(turn > 0);
                            let paid = kit.reach(bank, spare, 1, purchase);
                            let before = if funding {
                                kit.reach(self.credits + income, 4, 0, purchase)
                            } else {
                                current.reach(bank, spare, 1, purchase)
                            };
                            let gain = paid.mass - now.max(before.mass);
                            if gain <= 0. {
                                continue;
                            }
                            let effort = n + kit.tools.len() as i64 + (paid.required - bank).max(0);
                            let priority = if turn == 0 {
                                weight + 0.5 * window.ready
                            } else {
                                weight * (1. - window.wins)
                            };
                            let value =
                                gain * priority / (1. + 0.1 * effort as f64 + 0.15 * turn as f64);
                            hits.push(Line {
                                kit,
                                fetch,
                                value,
                                #[cfg(test)]
                                paid,
                            });
                        }
                        let Some(best_line) =
                            hits.iter().rev().max_by(|a, b| a.value.total_cmp(&b.value))
                        else {
                            continue;
                        };
                        // Name the search target before observing a random draw.
                        // The rest of the kit may depend on which cards arrive.
                        let value = if drawn + n == 0 {
                            best_line.value
                        } else {
                            let mut outcomes = draw::Outcomes::default();
                            for line in &hits {
                                if line.fetch == best_line.fetch {
                                    outcomes.offer(line.needs(), line.value);
                                }
                            }
                            outcomes.expected(self.view.runner.deck as usize, (drawn + n) as usize)
                        };
                        let score = if funding {
                            6.4_f64.min(base.max(2.5) + value * 3.2)
                        } else {
                            7.8_f64.min(
                                base.max(if drawn > 0 { step.draw_floor(3.2) } else { 2.5 })
                                    + value * 6.,
                            )
                        };
                        if value > 0. && score > best {
                            best = score;
                            let kit = best_line.kit;
                            plan = Some(Plan {
                                action,
                                score: (score * 100.).round() as i64,
                                tools: [
                                    kit.tools.first().map(|t| t.id),
                                    kit.tools.get(1).map(|t| t.id),
                                ],
                                #[cfg(test)]
                                turn: turn as i64,
                                #[cfg(test)]
                                bank: best_line.paid.required,
                                #[cfg(test)]
                                reach: Some(best_line.paid.mass),
                            });
                        }
                    }
                }
            }
        }
        plan
    }

    fn kits<'a>(
        &self,
        index: usize,
        tools: &'a [Tool],
        pool: &List,
        staged: bool,
        max_bank: i64,
    ) -> Vec<Kit<'a>> {
        let site = &self.view.servers[index];
        let worlds = assignments(site, pool, 6);
        if worlds.is_empty() {
            return vec![];
        }
        let prices = self.steal_prices(site);
        if prices.is_empty() {
            return vec![];
        }
        let bank = self.view.corp.credits
            + if staged && site.ice.iter().any(|ice| !ice.rezzed) {
                2 + self.start_income()
            } else {
                0
            };
        let worlds = defense::worlds(self, site, &worlds, bank, 0);
        let mut result = Vec::new();
        let mut quotes = Vec::<BreakQuotes>::new();
        let mut kits = vec![Vec::new()];
        let mut ranked = tools
            .iter()
            .filter_map(|tool| {
                let weight: f64 = tool
                    .gaps
                    .iter()
                    .filter(|g| g.site == index)
                    .filter_map(|g| {
                        Some(
                            g.weight
                                / (1. + 0.1 * g.now.into_iter().chain(g.opening).min()? as f64),
                        )
                    })
                    .sum();
                (weight > 0.).then_some((tool, weight))
            })
            .collect::<Vec<_>>();
        ranked.sort_by(|(a, x), (b, y)| {
            b.held
                .is_some()
                .cmp(&a.held.is_some())
                .then_with(|| y.total_cmp(x))
        });
        for (candidate, _) in ranked.into_iter().take(draw::TITLES) {
            for i in 0..kits.len() {
                if kits[i].len() < 2 {
                    let mut kit = kits[i].clone();
                    kit.push(candidate);
                    kits.push(kit);
                }
            }
        }
        for kit in kits {
            let grip = (self.hand.len() + kit.iter().filter(|t| t.held.is_none()).count()) as i16;
            if !self.programs_fit(grip, kit.iter().map(|t| t.id)) {
                continue;
            }
            // Both programs must be paid from one turn's balances. Price
            // each window independently before evaluating the attack.
            let uninstalled =
                self.hand.len() - kit.iter().filter(|tool| tool.held.is_some()).count();
            let even = self.hand.iter().enumerate().any(|(index, face)| {
                !kit.iter().any(|tool| tool.held == Some(index)) && routes::even_cost(face)
            });
            let mut affordable = 0.;
            let mut forecast = |opening: bool| -> Option<Vec<Route>> {
                let (mut price, mut paid) = match kit.first() {
                    Some(first) if opening => first.opening.clone(),
                    Some(first) => (first.price, first.committed.clone()),
                    None if opening => (0, crate::accounts::InstallSpend::opening()),
                    None => (0, Default::default()),
                };
                if let [_, second] = kit.as_slice() {
                    let (cash, used) = if opening {
                        self.opening_install_price(second.id, None, Some(&paid))?
                    } else {
                        self.install_price(second.id, InstallFrom::Standard(0), None, Some(&paid))?
                    };
                    price += cash;
                    paid = used;
                }
                if price > max_bank {
                    return Some(Vec::new());
                }
                let mut accounts = self.funded_accounts(site, None, None, &paid);
                accounts.program.preserve_stealth |=
                    kit.iter().any(|t| Self::stealth_breaker(t.id));
                let mut routes = vec![];
                let live = kit.is_empty() && !opening;
                for world in &worlds {
                    let mut grip = uninstalled as i64;
                    let mut replies = Vec::new();
                    for reply in &world.replies {
                        let mut projected =
                            Passage::new(max_bank - price, self.view.corp.bad_pub, &accounts);
                        let mut now = live
                            .then(|| Passage::new(self.credits, self.view.corp.bad_pub, &accounts));
                        let mut remaining = uninstalled as i64;
                        let passed =
                            LayerCost::bypass(tolls::passing(site) * site.ice.len() as i64);
                        projected.pay(passed);
                        if let Some(path) = now.as_mut() {
                            path.pay(passed);
                        }
                        let mut pass_hit = false;
                        let mut tags = routes::EncounterTags::default();
                        for guard in &reply.guards {
                            let guard = guard.as_ref();
                            remaining -= self.pass_loss(tolls::layer_damage(guard), &mut pass_hit);
                            let Some(entry) = tags.enter(self, &site.id, guard, None) else {
                                projected.clicks = 4;
                                if let Some(path) = now.as_mut() {
                                    path.clicks = 4;
                                }
                                break;
                            };
                            projected.pay(entry);
                            if let Some(path) = now.as_mut() {
                                path.pay(entry);
                            }
                            if guard.suppressed || impact(guard) == 0. {
                                continue;
                            }
                            let tag_fee = routes::tag_passage(guard, &self.view.runner);
                            // Different hidden layouts can assign different prints to the same handle.
                            let slot = quotes
                                .iter()
                                .position(|q| std::ptr::eq(q.guard, guard))
                                .unwrap_or_else(|| {
                                    quotes.push(BreakQuotes::new(self, guard, tag_fee));
                                    quotes.len() - 1
                                });
                            let damage = self.unbroken_damage(guard);
                            let allow_hit =
                                (remaining >= 3 && even && routes::odd_cost_stop(guard))
                                    || guard.subs.iter().all(|row| {
                                        row.effect.end.is_none()
                                            && !row.effect.no_steal
                                            && !row.effect.trash
                                    });
                            let mut cross = |path: &mut Passage| {
                                let bill = quotes[slot].cheapest(self, site, &kit, path);
                                path.cross(self, guard, bill, allow_hit)
                            };
                            if cross(&mut projected) {
                                remaining -= damage;
                            }
                            if let Some(path) = now.as_mut() {
                                cross(path);
                            }
                            if projected.clicks > 3 {
                                break;
                            }
                        }
                        projected.approach(self, site);
                        if let Some(path) = now.as_mut() {
                            path.approach(self, site);
                        }
                        grip = grip.min(remaining);
                        replies.push((projected, now));
                    }
                    // All alternatives must fit the same opening bank. No
                    // debit from one reply can carry into another reply.
                    for &(chance, fee, extra, damage) in &prices {
                        let clicks =
                            1 + replies.iter().map(|(p, _)| p.clicks).max().unwrap_or(0) + extra;
                        let credits = price
                            + replies
                                .iter()
                                .map(|(p, _)| p.needed(fee))
                                .max()
                                .unwrap_or(fee);
                        if clicks <= 4 && credits <= max_bank && grip >= damage {
                            let weight = world.chance * chance;
                            if live
                                && replies.iter().all(|(_, p)| {
                                    p.as_ref().is_some_and(|path| {
                                        1 + path.clicks + extra <= 4
                                            && path.needed(fee) <= self.credits
                                    })
                                })
                            {
                                affordable += weight;
                            }
                            routes.push(Route {
                                weight,
                                clicks,
                                credits,
                            });
                        }
                    }
                }
                Some(routes)
            };
            let Some(now) = forecast(false) else { continue };
            let Some(opening) = forecast(true) else {
                continue;
            };
            if !now.is_empty() || !opening.is_empty() || kit.is_empty() {
                let covered = kit.is_empty()
                    && [&now, &opening]
                        .into_iter()
                        .all(|routes| routes.iter().map(|r| r.weight).sum::<f64>() >= 0.99);
                result.push(Kit {
                    tools: kit,
                    now,
                    opening,
                    affordable,
                });
                if covered {
                    break;
                }
            }
        }
        result
    }

    fn steal_prices(&self, site: &Server) -> Vec<(f64, i64, i64, i64)> {
        let actual = site.root_contents().find_map(|f| {
            f.print()
                .or_else(|| self.memory.knowledge.known_root(&f.uid))
                .filter(|id| id.card().kind == Kind::Agenda)
        });
        let mut prices = Vec::new();
        let mut total = 0.;
        for &id in self.opponent.into_iter().flat_map(|list| list.keys()) {
            if id.card().kind != Kind::Agenda || actual.is_some_and(|p| p != id) {
                continue;
            }
            let count = if actual.is_some() {
                1.
            } else {
                f64::from(self.memory.knowledge.copies(self.opponent, id))
            };
            if count == 0. {
                continue;
            }
            total += count;
            if let Some((cost, clicks, damage)) = self.future_steal(site, id) {
                prices.push((count, cost, clicks, damage));
            }
        }
        for p in &mut prices {
            p.0 /= total;
        }
        prices
    }
}

/// Use a common sample for every proposed set of tools. Remove copies as
/// they are assigned so one unseen guard cannot occupy two layers.
pub(in crate::runner) fn assignments(
    site: &Server,
    pool: &List,
    limit: usize,
) -> Vec<(Vec<PrintId>, f64)> {
    let hidden = site.ice.iter().filter(|p| p.print().is_none()).count();
    if hidden == 0 {
        return vec![(vec![], 1.)];
    }
    let mut ids = pool
        .iter()
        .map(|(&p, &n)| (p, usize::from(n)))
        .collect::<Vec<_>>();
    ids.sort_unstable_by_key(|(id, _)| id.name());
    let count = ids.iter().map(|(_, n)| n).sum::<usize>();
    if hidden > 5 || count < hidden {
        return vec![];
    }
    if ids.len() <= limit
        && let Some(layouts) = defense::exact_layouts(&mut ids, count, hidden, limit)
    {
        return layouts;
    }
    let stride = [
        1. / limit as f64,
        2_f64.sqrt(),
        3_f64.sqrt(),
        5_f64.sqrt(),
        7_f64.sqrt(),
    ];
    (0..limit)
        .map(|i| {
            let mut left = ids.clone();
            let mut picks = Vec::with_capacity(hidden);
            for (j, step) in stride.iter().take(hidden).enumerate() {
                let quantile = ((i as f64 + 0.5) * step).fract();
                let mut draw = (quantile * (count - j) as f64) as usize;
                for (id, n) in &mut left {
                    if draw < *n {
                        picks.push(*id);
                        *n -= 1;
                        break;
                    }
                    draw -= *n;
                }
            }
            (picks, 1. / limit as f64)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    fn active(name: &str) -> Seen {
        let mut p = possible_layer(&Seen::default(), id(name).unwrap(), "hq");
        p.rezzed = true;
        p
    }

    #[test]
    fn candidate_strength_uses_the_protected_server_and_respects_blanking() {
        for (name, site, gain) in [
            ("palisade", "remote1", 2),
            ("turing", "remote2", 3),
            ("gutenberg", "rd", 3),
            ("crick", "archives", 3),
            ("meru_mati", "hq", 3),
            ("bathynomus", "archives", 3),
        ] {
            let print = id(name).unwrap();
            let base = i64::from(print.card().strength.unwrap());
            let mut hidden = Seen::default();
            let other = if site == "hq" { "rd" } else { "hq" };
            assert_eq!(
                possible_layer(&hidden, print, site).strength,
                Some(base + gain),
                "{name}"
            );
            assert_eq!(
                possible_layer(&hidden, print, other).strength,
                Some(base),
                "{name}"
            );
            hidden.suppressed = true;
            assert_eq!(
                possible_layer(&hidden, print, site).strength,
                Some(base),
                "{name}"
            );
        }
    }

    #[test]
    fn the_encounter_uses_the_bank_left_after_the_rez() {
        let face = id("reboot_dark_pool").unwrap();
        let slot = Seen {
            seen_id: Some(face),
            ..Default::default()
        };
        let site = Server::default();
        let mut v = position(Runner, "action");
        let memory = Memory::default();
        for (pool, strength) in [(10, 2), (13, 3)] {
            v.corp.credits = pool;
            let seat = Seat::new(&v, &memory, Context::default());
            assert_eq!(seat.guard_strength(&slot, &site), Some(strength));
            assert_eq!(seat.rez_layer(&slot, face, &site).strength, Some(strength));
            // A discounted rez left exactly ten credits.
            assert_eq!(seat.paid_layer(&slot, face, &site, 10).strength, Some(3));
        }
    }

    #[test]
    fn a_layout_commits_faces_while_each_reply_prices_its_own_rezzes() {
        let pool = id("reboot_dark_pool").unwrap();
        let mut v = position(Runner, "action");
        v.corp.credits = 13;
        let memory = Memory::default();
        let seat = Seat::new(&v, &memory, Context::default());
        for known in [false, true] {
            let site = Server {
                id: "hq".into(),
                ice: vec![
                    Seen {
                        uid: "inner".into(),
                        seen_id: known.then_some(pool),
                        ..Default::default()
                    },
                    Seen {
                        uid: "outer".into(),
                        seen_id: Some(id("ice_wall").unwrap()),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            };
            let layouts = assignments(&site, &List::from([(pool, 1)]), 6);
            let worlds = defense::worlds(&seat, &site, &layouts, 13, 0);
            assert_eq!(worlds.len(), 1);
            let quotes: Vec<_> = worlds[0]
                .replies
                .iter()
                .map(|r| {
                    let inner = r.guards.last().unwrap();
                    assert_eq!(inner.id, Some(pool));
                    (r.spent, inner.strength)
                })
                .collect();
            // 13 - 1 - 3 leaves nine. Declining Ice Wall leaves ten.
            assert_eq!(quotes, [(4, Some(2)), (3, Some(3))]);
            let taxed = defense::worlds(&seat, &site, &layouts, 13, 1);
            assert_eq!(taxed[0].replies[0].spent, 6);
            assert_eq!(taxed[0].replies[0].guards.last().unwrap().strength, Some(2));
            assert_eq!(site.ice[0].id, None);
            assert_eq!(site.ice[0].seen_id.is_some(), known);
        }
    }

    #[test]
    fn spending_updates_public_credit_bonuses_without_losing_other_live_strength() {
        let mut v = position(Runner, "action");
        v.corp.credits = 10;
        let mut live = active("reboot_dark_pool");
        live.strength = Some(7); // printed two, one from pool, two from Sandburg, two temporary
        live.temporary_strength = 2;
        v.servers.push(Server {
            id: "hq".into(),
            root: vec![Seen {
                id: Some(id("sandburg").unwrap()),
                rezzed: true,
                ..Default::default()
            }],
            ice: vec![live],
            ..Default::default()
        });
        let memory = Memory::default();
        let seat = Seat::new(&v, &memory, Context::default());
        let site = seat.server("hq");
        let ice = &site.ice[0];
        let layer = seat.defending_layer(ice, ice.id.unwrap(), site, 9);
        assert_eq!(layer.strength, Some(4));
        assert_eq!(layer.temporary_strength, 2);
        assert_eq!(ice.strength, Some(7));
    }

    #[test]
    fn a_new_rez_preserves_public_power_on_the_same_layer() {
        let v = position(Runner, "action");
        let memory = Memory::default();
        let seat = Seat::new(&v, &memory, Context::default());
        let face = id("quicksand").unwrap();
        let base = i64::from(face.card().strength.unwrap());
        let mut site = Server {
            id: "hq".into(),
            ice: vec![Seen {
                seen_id: Some(face),
                ..Default::default()
            }],
            ..Default::default()
        };
        for power in [0, 3] {
            site.ice[0].counters.power = power;
            let layer = seat.rez_layer(&site.ice[0], face, &site);
            assert_eq!(layer.strength, Some(base + power));
            assert_eq!(layer.counters.power, power);
            assert!(!site.ice[0].rezzed);
        }
    }

    #[test]
    fn saving_for_a_break_is_redundant_when_clicks_already_cover_the_route() {
        let mut v = position(Runner, "action");
        v.runner.credits = 4;
        v.servers = vec![Server {
            id: "remote1".into(),
            ice: vec![active("bran_1_0"), active("diviner")],
            ..Default::default()
        }];
        v.rig.push(Seen {
            id: Some(id("cleaver").unwrap()),
            ..Default::default()
        });
        v.hand = ["diesel", "sure_gamble", "mayfly"]
            .map(|name| Seen {
                id: Some(id(name).unwrap()),
                ..Default::default()
            })
            .into();
        let memory = Memory::default();
        let list = List::from([(id("project_beale").unwrap(), 1)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let inspect = |v: &Observation| {
            let seat = Seat::new(v, &memory, ctx);
            let kits = seat.kits(0, &[], &List::new(), false, 20);
            (
                kits[0]
                    .reach(v.runner.credits, 4, 0, InstallWindow::Current)
                    .mass,
                kits[0].affordable,
            )
        };
        // The program is too expensive but three clicks cover all
        // of the bioroid rows, with one click left to start the run.
        assert_eq!(inspect(&v), (0., 1.));
        // A click break cannot make the outer conditional stop safe.
        v.hand.pop();
        assert_eq!(inspect(&v), (0., 0.));
    }

    #[test]
    fn a_decoder_only_opens_a_new_route_when_saving_alone_cannot_cover_it() {
        let mut v = position(Runner, "action");
        v.runner.max_memory = 4;
        v.hand.push(Seen {
            id: Some(id("unity").unwrap()),
            ..Default::default()
        });
        v.servers.push(Server {
            id: "remote1".into(),
            ice: vec![active("whitespace"), active("whitespace")],
            ..Default::default()
        });
        let list = List::from([(id("project_beale").unwrap(), 1)]);
        let memory = Memory::default();
        let seat = Seat::new(
            &v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&list),
                ..Default::default()
            },
        );
        let mut tools = seat.tools();
        seat.coverage(&mut tools, &List::new());
        let can_open_route = |bank| {
            seat.kits(0, &tools, &List::new(), false, bank)
                .into_iter()
                .any(|kit| {
                    !kit.tools.is_empty() && kit.reach(bank, 4, 0, InstallWindow::Current).mass > 0.
                })
        };
        assert!(can_open_route(12));
        assert!(!can_open_route(13));
    }

    #[test]
    fn a_small_hidden_pool_is_enumerated_without_replacement_or_sampling_bias() {
        let wall = id("ice_wall").unwrap();
        let gate = id("enigma").unwrap();
        let pool = List::from([(wall, 3), (gate, 1)]);
        let site = Server {
            id: "rd".into(),
            ice: vec![Seen::default(), Seen::default()],
            ..Default::default()
        };
        let hidden = assignments(&site, &pool, 6);
        assert_eq!(hidden.len(), 3);
        for (path, weight) in hidden {
            assert_eq!(path.len(), 2);
            let gates = path.iter().filter(|&&p| p == gate).count();
            assert!(gates <= 1);
            assert_eq!(weight, if gates == 0 { 0.5 } else { 0.25 });
        }
    }

    #[test]
    fn the_corp_can_decline_a_cheap_outer_gate_to_afford_a_stop() {
        let mut v = position(Runner, "action");
        v.corp.credits = 3;
        let mut inner = active("ice_wall");
        let mut outer = active("tithe");
        inner.rezzed = false;
        outer.rezzed = false;
        inner.rez_cost = Some(3);
        outer.rez_cost = Some(1);
        v.servers = vec![Server {
            id: "rd".into(),
            ice: vec![inner, outer],
            ..Default::default()
        }];
        v.hand = vec![active("sure_gamble")];
        let list = List::from([(id("project_beale").unwrap(), 1)]);
        let memory = Memory::default();
        let reach = |v: &Observation| {
            let seat = Seat::new(v, &memory, crate::runner::fixtures::listed(&list));
            seat.kits(0, &[], &List::new(), false, 10)[0]
                .reach(10, 4, 0, InstallWindow::Current)
                .mass
        };
        assert_eq!(reach(&v), 0.);
        v.corp.credits = 2;
        assert_eq!(reach(&v), 1.);
    }

    #[test]
    fn a_live_tag_layer_does_not_require_cash_to_remove_the_tag() {
        let mut v = position(Runner, "action");
        v.runner.credits = 0;
        v.servers = vec![Server {
            id: "rd".into(),
            ice: vec![active("funhouse")],
            ..Default::default()
        }];
        let list = List::from([(id("project_beale").unwrap(), 1)]);
        let memory = Memory::default();
        let seat = Seat::new(&v, &memory, crate::runner::fixtures::listed(&list));
        let kits = seat.kits(0, &[], &List::new(), false, 10);
        assert_eq!(kits[0].affordable, 1.);
        assert_eq!(kits[0].reach(2, 1, 0, InstallWindow::Current).mass, 1.);
        assert_eq!(kits[0].reach(1, 1, 0, InstallWindow::Current).mass, 0.);
    }

    #[test]
    fn a_click_break_means_the_runner_must_bank_for_the_approach_toll() {
        let mut v = position(Runner, "action");
        v.runner.credits = 4;
        v.servers = vec![Server {
            id: "remote1".into(),
            ice: vec![active("eli_1_0")],
            root: vec![active("manegarm_skunkworks")],
            ..Default::default()
        }];
        let list = List::from([(id("project_beale").unwrap(), 1)]);
        let memory = Memory::default();
        let seat = Seat::new(&v, &memory, crate::runner::fixtures::listed(&list));
        let kits = seat.kits(0, &[], &List::new(), false, 10);
        assert_eq!(kits[0].reach(4, 4, 0, InstallWindow::Current).mass, 0.);
        assert_eq!(kits[0].affordable, 0.);
        assert_eq!(kits[0].reach(5, 3, 0, InstallWindow::Current).mass, 1.);
    }

    #[test]
    fn passing_a_hidden_gate_keeps_its_reserve_until_the_check_before_paying_for_the_root() {
        let mut v = position(Runner, "action");
        v.corp.credits = 8;
        v.runner.credits = 2;
        v.runner.hand_size = 3;
        v.hand = ["smartware_distributor", "carmen", "cleaver"]
            .map(|name| Seen {
                id: id(name).ok(),
                uid: name.to_owned(),
                ..Default::default()
            })
            .into();
        v.servers = vec![Server {
            id: "remote1".into(),
            ice: vec![
                active("diviner"),
                Seen {
                    uid: "outer".into(),
                    ..Default::default()
                },
            ],
            root: vec![active("manegarm_skunkworks")],
            ..Default::default()
        }];
        let pool = List::from([(id("whitespace").unwrap(), 2), (id("bran_1_0").unwrap(), 2)]);
        let list = List::from([(id("offworld_office").unwrap(), 1)]);
        let memory = Memory::default();
        let seat = Seat::new(&v, &memory, crate::runner::fixtures::listed(&list));
        let kits = seat.kits(0, &[], &pool, false, 14);
        // The bioroid can be crossed with clicks. The loss plus the toll
        // total eight, but the other route needs ten on entering the ice.
        assert_eq!(kits[0].reach(8, 4, 0, InstallWindow::Current).mass, 0.5);
        assert_eq!(kits[0].reach(9, 4, 0, InstallWindow::Current).mass, 0.5);
        assert_eq!(kits[0].reach(10, 4, 0, InstallWindow::Current).mass, 1.);
    }

    #[test]
    fn a_credit_loss_gate_requires_cash_but_leaves_the_reserve_for_later_costs() {
        let mut v = position(Runner, "action");
        v.corp.bad_pub = 3;
        v.servers = vec![Server {
            id: "remote1".into(),
            ice: vec![active("whitespace"), active("whitespace")],
            ..Default::default()
        }];
        let list = List::from([(id("project_beale").unwrap(), 1)]);
        let memory = Memory::default();
        let seat = Seat::new(
            &v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&list),
                ..Default::default()
            },
        );
        let kits = seat.kits(0, &[], &List::new(), false, 20);
        // Each ice takes three from the pool. Both check seven remaining.
        assert!(kits[0].reach(12, 4, 0, InstallWindow::Current).mass == 0.);
        assert!(kits[0].reach(13, 4, 0, InstallWindow::Current).mass == 1.);
    }
}
