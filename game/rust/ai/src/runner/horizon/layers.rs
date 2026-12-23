//! Price a complete approach with one bank for all layers. Only a route
//! that becomes more reachable than the existing rig justifies setup.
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
    routes: Vec<Route>,
}

impl Kit<'_> {
    fn reach(&self, bank: i64, clicks: i64, rate: i64) -> Reach {
        let mut r = Reach::default();
        for p in &self.routes {
            if p.clicks <= clicks.min(4) && p.credits <= bank + rate * (clicks - p.clicks) {
                r.mass += p.weight;
                r.required = r.required.max(p.credits);
            }
        }
        r
    }
}

// Use the exact unordered distribution for a pair of distinct titles.
// Each physical copy is drawn without replacement.
fn acquire(deck: i64, draws: i64, missing: &[u16]) -> f64 {
    let miss = |n: i64| {
        (0..draws.min(deck)).fold(1., |p, i| {
            p * (deck - n - i).max(0) as f64 / (deck - i) as f64
        })
    };
    match missing {
        [] => 1.,
        [a] => 1. - miss(i64::from(*a)),
        [a, b] => {
            1. - miss(i64::from(*a)) - miss(i64::from(*b)) + miss(i64::from(*a) + i64::from(*b))
        }
        _ => 0.,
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
        for (index, site) in self.view.servers.iter().enumerate() {
            if site.ice.len() < 2 || site.id == "archives" {
                continue;
            }
            let remote = !matches!(site.id.as_str(), "hq" | "rd");
            let staged = remote && site.root.is_empty();
            let kits = self.kits(index, tools, pool, staged);
            let Some(current) = kits.first() else {
                continue;
            };
            let now = current.reach(self.credits, 4, 0).mass;
            if now >= 0.98 {
                continue;
            }
            for &(action, step, base) in steps {
                let funding = matches!(step.choice, Preparation::Fund);
                let install = matches!(step.choice, Preparation::Install(_));
                let drawn = if let Preparation::Draw(n) = step.choice {
                    n
                } else {
                    0
                };
                for kit in &kits {
                    let mut missing = kit
                        .tools
                        .iter()
                        .filter(|t| t.held.is_none())
                        .map(|t| t.count)
                        .collect::<Vec<_>>();
                    match step.choice {
                        Preparation::Install(i) if !kit.tools.iter().any(|t| t.held == Some(i)) => {
                            continue;
                        }
                        Preparation::Fund if !missing.is_empty() => continue,
                        Preparation::Draw(_) if missing.is_empty() => continue,
                        Preparation::Search if missing.is_empty() => continue,
                        // The tutor commits to the first missing tool, before
                        // any draws. Keep this in sync with breaker_tutor.
                        Preparation::Search => {
                            missing.remove(0);
                        }
                        _ => (),
                    }
                    for (turn, &income) in payouts.iter().enumerate().skip(usize::from(staged)) {
                        let bank = self.credits + income + if install { 0 } else { step.income };
                        let clicks = self.clicks - step.clicks + turn as i64 * 4;
                        let extra = if missing.is_empty() {
                            0
                        } else {
                            4.min(self.view.runner.deck - drawn).min(clicks - 1)
                        };
                        for n in 0..=extra {
                            if drawn + n < missing.len() as i64 {
                                continue;
                            }
                            let spare = clicks - n - kit.tools.len() as i64 + i64::from(install);
                            let paid = kit.reach(bank, spare, 1);
                            let before = if funding {
                                kit.reach(self.credits + income, 4, 0)
                            } else {
                                current.reach(bank, spare, 1)
                            };
                            let gain = paid.mass - now.max(before.mass);
                            if gain <= 0. {
                                continue;
                            }
                            let effort = n + kit.tools.len() as i64 + (paid.required - bank).max(0);
                            let weight = if remote { 1.1 } else { 0.8 };
                            let probability = acquire(self.view.runner.deck, drawn + n, &missing);
                            let value = probability * gain * weight
                                / (1. + 0.1 * effort as f64 + 0.15 * turn as f64);
                            let score = if funding {
                                6.4_f64.min(base.max(2.5) + value * 3.2)
                            } else {
                                7.8_f64
                                    .min(base.max(if drawn > 0 { 3.2 } else { 2.5 }) + value * 6.)
                            };
                            if value > 0. && score > best {
                                best = score;
                                plan = Some(Plan {
                                    action,
                                    tools: [
                                        kit.tools.first().map(|t| t.id),
                                        kit.tools.get(1).map(|t| t.id),
                                    ],
                                    #[cfg(test)]
                                    turn: turn as i64,
                                    #[cfg(test)]
                                    bank: paid.required,
                                    #[cfg(test)]
                                    reach: Some(paid.mass),
                                });
                            }
                        }
                    }
                }
            }
        }
        plan
    }

    fn kits<'a>(&self, index: usize, tools: &'a [Tool], pool: &List, staged: bool) -> Vec<Kit<'a>> {
        let site = &self.view.servers[index];
        let worlds = assignments(site, pool);
        if worlds.is_empty() {
            return vec![];
        }
        let prices = self.steal_prices(site);
        let bank = self.view.corp.credits + if staged { 2 } else { 0 };
        let mut result = Vec::new();
        let mut kits = vec![Vec::new()];
        let mut ranked = tools
            .iter()
            .filter_map(|tool| {
                let weight: f64 = tool
                    .gaps
                    .iter()
                    .filter(|g| g.site == index)
                    .map(|g| g.weight / (1. + 0.1 * g.cost as f64))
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
        for (candidate, _) in ranked.into_iter().take(4) {
            for i in 0..kits.len() {
                if kits[i].len() < 2 {
                    let mut kit = kits[i].clone();
                    kit.push(candidate);
                    kits.push(kit);
                }
            }
        }
        for kit in kits {
            let memory = kit
                .iter()
                .map(|t| i64::from(t.id.card().memory.unwrap_or(0)))
                .sum::<i64>();
            if self.view.runner.memory + memory > self.view.runner.max_memory {
                continue;
            }
            let price = kit
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    if i == 0 {
                        t.price
                    } else {
                        t.price.max(i64::from(t.id.card().cost.unwrap_or(0)))
                    }
                })
                .sum::<i64>();
            let cards = kit
                .iter()
                .map(|t| Seen {
                    id: Some(t.id),
                    ..Default::default()
                })
                .collect::<Vec<_>>();
            let mut routes = vec![];
            for (assignment, probability) in &worlds {
                let (mut cash, mut clicks, mut grip, mut corp) =
                    (0, 1, self.hand.len() as i64, bank);
                let mut hidden = assignment.iter();
                for layer in site.ice.iter().rev() {
                    let remembered;
                    let p = match layer.print() {
                        None => hidden.next().unwrap(),
                        Some(id) if !layer.rezzed && layer.subs.is_empty() => {
                            remembered = possible_layer(layer, id);
                            &remembered
                        }
                        Some(_) => layer,
                    };
                    if !p.rezzed {
                        let cost = p
                            .rez_cost
                            .unwrap_or_else(|| printed(p).and_then(|f| f.cost).unwrap_or(0).into());
                        if cost > corp {
                            continue;
                        }
                        corp -= cost;
                    }
                    if p.suppressed || impact(p) == 0. {
                        continue;
                    }
                    if let Some(fee) = self
                        .rig()
                        .chain(&cards)
                        .filter_map(|t| {
                            let rule = rules(t)?.breaker?;
                            if rule.pump.counter().is_some()
                                || !matches!(
                                    rule.payment,
                                    BreakPayment::Credits | BreakPayment::OncePerEncounter
                                )
                            {
                                return None;
                            }
                            self.breaker_price(t, p)
                        })
                        .min()
                    {
                        cash += fee;
                    } else if let Some(b) =
                        rules(p).and_then(|d| d.ice).filter(|b| b.break_clicks > 0)
                    {
                        clicks += p.subs.len().div_ceil(usize::from(b.break_count.max(1))) as i64
                            * i64::from(b.break_clicks);
                    } else if p
                        .subs
                        .iter()
                        .all(|r| r.effect.end.is_none() && !r.effect.no_steal && !r.effect.trash)
                    {
                        grip -= self.unbroken_damage(p);
                    } else {
                        clicks = 5;
                        break;
                    }
                }
                for &(chance, fee, extra, damage) in &prices {
                    if clicks + extra <= 4 && grip >= damage {
                        routes.push(Route {
                            weight: probability * chance,
                            clicks: clicks + extra,
                            credits: price + (cash + fee - self.view.corp.bad_pub).max(0),
                        });
                    }
                }
            }
            if !routes.is_empty() || kit.is_empty() {
                result.push(Kit { tools: kit, routes });
            }
        }
        result
    }

    fn steal_prices(&self, site: &Server) -> Vec<(f64, i64, i64, i64)> {
        let actual = site.root.iter().find_map(|f| {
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
                f64::from(self.memory.knowledge.possible(self.opponent, id.name()))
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
fn assignments(site: &Server, pool: &List) -> Vec<(Vec<Seen>, f64)> {
    let hidden = site
        .ice
        .iter()
        .rev()
        .filter(|p| p.print().is_none())
        .collect::<Vec<_>>();
    if hidden.is_empty() {
        return vec![(vec![], 1.)];
    }
    let mut ids = pool
        .iter()
        .map(|(&p, &n)| (p, usize::from(n)))
        .collect::<Vec<_>>();
    ids.sort_unstable_by_key(|(id, _)| id.name());
    let count = ids.iter().map(|(_, n)| n).sum::<usize>();
    if hidden.len() > 5 || count < hidden.len() {
        return vec![];
    }
    if hidden.len() == 1 && ids.len() <= 6 {
        return ids
            .into_iter()
            .map(|(id, n)| (vec![possible_layer(hidden[0], id)], n as f64 / count as f64))
            .collect();
    }
    let stride = [
        1. / 6.,
        2_f64.sqrt(),
        3_f64.sqrt(),
        5_f64.sqrt(),
        7_f64.sqrt(),
    ];
    (0..6)
        .map(|i| {
            let mut left = ids.clone();
            let mut picks = Vec::with_capacity(hidden.len());
            for (j, layer) in hidden.iter().enumerate() {
                let quantile = ((i as f64 + 0.5) * stride[j]).fract();
                let mut draw = (quantile * (count - j) as f64) as usize;
                for (id, n) in &mut left {
                    if draw < *n {
                        picks.push(possible_layer(layer, *id));
                        *n -= 1;
                        break;
                    }
                    draw -= *n;
                }
            }
            (picks, 1. / 6.)
        })
        .collect()
}
