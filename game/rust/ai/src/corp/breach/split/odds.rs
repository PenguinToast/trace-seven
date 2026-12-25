//! A pile is sampled without replacement. Only remembered R&D positions
//! are fixed. Remaining cards come from the registered list after subtracting
//! every known physical copy, including a known card deeper than a breach.
use super::*;

#[derive(Default, Clone, Copy)]
pub(super) struct Cost {
    pub credits: i64,
    pub clicks: usize,
    pub programs: usize,
}

pub(super) struct Prizes {
    pub price: Cost,
    fixed: Vec<Option<usize>>,
    unknown: usize,
    points: Vec<usize>,
    cap: usize,
    single: bool,
    tails: std::cell::RefCell<BTreeMap<usize, Vec<f64>>>,
}

impl Prizes {
    fn chance(&self, draws: usize, need: usize) -> f64 {
        if need == 0 {
            return 1.;
        }
        let draws = draws.min(self.cap);
        let mut tails = self.tails.borrow_mut();
        let values = tails.entry(draws).or_insert_with(|| vec![1.]);
        while values.len() <= need {
            let n = values.len();
            let fixed = self.fixed.iter().take(draws).flatten().copied();
            let count = fixed.clone().count();
            let known = if self.single {
                fixed.max().unwrap_or(0)
            } else {
                fixed.sum::<usize>()
            };
            let chance = if known >= n {
                1.
            } else if self.single {
                let winning = self.points.iter().filter(|&&points| points >= n).count();
                1. - combinations(self.unknown - winning, draws - count)
                    / combinations(self.unknown, draws - count)
            } else {
                sample(self.unknown, draws - count, &self.points, n - known).1
            };
            values.push(chance);
        }
        values[need]
    }
    pub(super) fn paired(&self, a: usize, other: &Self, b: usize, need: usize) -> f64 {
        let mut total = 0.;
        let mut prior = 1.;
        for n in 0..need {
            let next = self.chance(a, n + 1);
            total += (prior - next) * other.chance(b, need - n);
            prior = next;
            if next == 0. {
                break;
            }
        }
        total + prior
    }
}

pub(super) fn targets(x: &Seat<'_>, site: &Server, removed: Option<&Seen>) -> Vec<Prizes> {
    let rd = site.id == "rd";
    let archives = site.id == "archives";
    let mut pool = List::new();
    let mut fixed = vec![];
    let mut unknown = 0;
    if rd {
        let Some(deck) = x.remaining_corp_deck() else {
            return vec![];
        };
        pool = deck;
        for &position in x
            .memory
            .knowledge
            .depths()
            .iter()
            .take(x.view.corp.deck as usize)
        {
            if let Some(id) = position {
                let Some(n) = pool.get_mut(&id).filter(|n| **n > 0) else {
                    return vec![];
                };
                *n -= 1;
            }
            fixed.push(position);
        }
        unknown = pool.values().map(|n| usize::from(*n)).sum();
    } else {
        let cards = match site.id.as_str() {
            "hq" => x.hand,
            "archives" => &x.view.corp.discard,
            _ => &site.root,
        };
        for p in cards {
            if removed.is_some_and(|ice| ice.uid == p.uid) {
                continue;
            }
            if let Some(id) = p.id {
                *pool.entry(id).or_default() += 1;
            }
            unknown += 1;
        }
    }
    let possible = || pool.keys().copied().chain(fixed.iter().flatten().copied());
    if !possible().any(|id| prize(id, archives).is_some()) {
        return vec![];
    }
    let max_advance = site
        .root
        .iter()
        .filter(agenda)
        .map(|f| f.counters.advancement)
        .max()
        .unwrap_or(0);
    let tax = x.steal_taxes(site);
    let fee = tax.pool + tax.advancement * max_advance;
    let paid = |id| {
        definition(id)
            .is_some_and(|d| d.steal_fee > 0 || d.steal_clicks > 0 || d.steal_trash.is_some())
    };
    let mut costs = vec![None];
    for id in possible().filter(|&id| paid(id)) {
        if !costs.contains(&Some(id)) {
            costs.push(Some(id));
        }
    }
    let all = !rd && site.id != "hq";
    costs
        .into_iter()
        .map(|title| {
            let mut price = Cost {
                credits: fee,
                clicks: tax.clicks as usize,
                programs: 0,
            };
            if let Some(d) = title.and_then(definition) {
                price.credits += i64::from(d.steal_fee);
                price.clicks += usize::from(d.steal_clicks);
                price.programs = usize::from(crate::prizes::steal_target(d).is_some());
            }
            let value = |id| {
                let Some(reward) = prize(id, archives) else {
                    return 0;
                };
                let damage = tax.grip
                    + definition(id).map_or(0, |d| x.entry_grip(site, d, x.credits, max_advance));
                if (paid(id) && Some(id) != title) || damage > x.view.runner.hand_size as i64 {
                    return 0;
                }
                reward
            };
            let mut points = Vec::new();
            for (&id, &copies) in &pool {
                let n = value(id);
                if n > 0 {
                    points.extend(std::iter::repeat_n(n, usize::from(copies)));
                }
            }
            let fixed: Vec<_> = fixed.iter().map(|p| p.map(value)).collect();
            let cap = unknown + fixed.iter().flatten().count();
            // Every card in Archives is accessible, but one fee cannot be
            // reused on two paid steals during the same visit.
            let mut prizes = Prizes {
                price,
                points,
                cap,
                unknown,
                fixed,
                single: fee > 0 || title.is_some(),
                tails: Default::default(),
            };
            if all {
                let points = if prizes.single {
                    prizes.points.iter().max().copied().unwrap_or(0)
                } else {
                    prizes.points.iter().sum()
                };
                prizes.fixed = vec![Some(points)];
                prizes.cap = 1;
                prizes.points.clear();
                prizes.unknown = 0;
            }
            prizes
        })
        .collect()
}
