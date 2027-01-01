//! A pile is sampled without replacement. Only remembered R&D positions
//! are fixed. Remaining cards come from the registered list after subtracting
//! every known physical copy, including a known card deeper than a breach.
use super::*;

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) struct Cost {
    pub credits: i64,
    pub clicks: usize,
    pub programs: usize,
    pub cards: i64,
    pub saved: i64,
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
    pub(super) fn chance(&self, draws: usize, need: usize) -> f64 {
        if need == 0 {
            return 1.;
        }
        let draws = draws.min(self.cap);
        if draws == 0 {
            return 0.;
        }
        let mut tails = self.tails.borrow_mut();
        let values = tails.entry(draws).or_insert_with(|| vec![1.]);
        while values.len() <= need {
            if values.last() == Some(&0.) {
                return 0.;
            }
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

    /// Expected points up to the goal plus one extra point for finishing.
    /// The caller supplies distinct piles and settles their prices first.
    pub(super) fn reward(&self, draws: usize, other: Option<(&Self, usize)>, need: usize) -> f64 {
        let mut total = 0.;
        for n in 1..=need {
            let chance = match other {
                Some((other, b)) => self.paired(draws, other, b, n),
                None => self.chance(draws, n),
            };
            if chance == 0. {
                break;
            }
            total += chance;
            if n == need {
                total += chance;
            }
        }
        total
    }

    /// A one-card R&D access can reveal a fresh top card on a second
    /// visit only after the first one leaves play. Price this follow-up
    /// conditional on a nonwinning theft. The fixed prefix and the
    /// unknown pool remain separate even when the second card is known.
    pub(super) fn after_steal(&self, need: usize) -> Option<(f64, f64)> {
        if self.single || self.cap < 2 || need < 2 {
            return None;
        }
        let first = self.chance(1, 1);
        let again = first - self.chance(1, need);
        if again <= 0. {
            return None;
        }
        // The two-card expectation includes the second card even on a
        // miss. Remove exactly those outcomes since a blank stays on top.
        let prize = |n: usize| (need.min(n) + usize::from(n >= need)) as f64;
        let blank = if let Some(&Some(n)) = self.fixed.get(1) {
            prize(n)
        } else {
            let sampled = usize::from(self.fixed.first().is_none_or(Option::is_none));
            self.points.iter().map(|&n| prize(n)).sum::<f64>()
                / self.unknown.saturating_sub(sampled).max(1) as f64
        };
        let gain = self.reward(2, None, need) - self.reward(1, None, need) - (1. - first) * blank;
        (gain > 0.).then_some((again, gain))
    }

    pub(super) fn paired(&self, a: usize, other: &Self, b: usize, need: usize) -> f64 {
        let mut total = 0.;
        let mut prior = 1.;
        for n in 0..need {
            let next = self.chance(a, n + 1);
            if prior != next {
                total += (prior - next) * other.chance(b, need - n);
            }
            prior = next;
            if next == 0. {
                break;
            }
        }
        total + prior
    }
}

/// HQ already reflects each defensive purchase. Supply the complete
/// local tax for this rez choice, including any active or lingering tax.
/// Each quote reserves one payment, and admits all cheaper targets too.
/// Only an entirely free quote may collect multiple prizes.
pub(super) fn defended_targets(
    x: &Seat<'_>,
    site: &Server,
    local: crate::prizes::SiteTax,
) -> Vec<Prizes> {
    let Some(mut pile) = Pile::new(x, site, None) else {
        return vec![];
    };
    if site.id == "hq" {
        // The hand-limit forecast may discard blanks only. The sample
        // must still have a slot for each physical prize in the pool.
        let held = x.hand.iter().filter(agenda).count();
        pile.unknown = x.reply_hq_size(pile.unknown).max(held);
    }
    let archives = site.id == "archives";
    let all = !matches!(site.id.as_str(), "hq" | "rd");
    let tax = x.taxes_with_local(local);
    let advance = site
        .root
        .iter()
        .filter(agenda)
        .map(|p| p.counters.advancement)
        .max()
        .unwrap_or(0);
    let mut offers = BTreeMap::new();
    let mut costs = Vec::new();
    for &id in pile
        .pool
        .iter()
        .filter(|(_, n)| **n > 0)
        .map(|(id, _)| id)
        .chain(pile.fixed.iter().flatten())
    {
        let Some(points) = prize(id, archives) else {
            continue;
        };
        let points = points as i64 - tax.points;
        if points <= 0 || offers.contains_key(&id) {
            continue;
        }
        let Some(d) = definition(id) else { continue };
        if d.psi.is_some()
            || d.steal_requirement.shuffle_count().is_some()
            || x.steal_rig_shortfall(d) > 0
            || !local.permits(x, id, archives, Some(d))
        {
            continue;
        }
        let grip = x.contest_grip(site, Some(id), d, x.credits, advance);
        let due = tax.steal_cost(advance, Some(d));
        let cost = Cost {
            credits: x.root_entry_fee(site) + due.credits,
            clicks: due.clicks.max(0) as usize,
            programs: usize::from(d.steal_requirement.trash_target().is_some()),
            cards: tax.grip + grip.required(true),
            saved: grip.required(true) - grip.required(false),
        };
        offers.insert(id, (cost, points as usize));
        if !costs.contains(&cost) {
            costs.push(cost);
        }
    }
    let capped = x.steal_once(archives);
    costs
        .into_iter()
        .map(|price| {
            let roll = |id| {
                offers
                    .get(&id)
                    .filter(|(fee, _)| {
                        fee.credits <= price.credits
                            && fee.clicks <= price.clicks
                            && fee.programs <= price.programs
                            && fee.cards <= price.cards
                            && fee.cards - fee.saved <= price.cards - price.saved
                    })
                    .map_or(0, |(_, n)| *n)
            };
            pile.grade(price, capped || price != Cost::default(), all, roll)
        })
        .collect()
}

pub(super) fn targets(x: &Seat<'_>, site: &Server, removed: Option<&Seen>) -> Vec<Prizes> {
    let Some(pile) = Pile::new(x, site, removed) else {
        return vec![];
    };
    let archives = site.id == "archives";
    let pool = &pile.pool;
    let fixed = &pile.fixed;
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
    let local = crate::prizes::SiteTax::active(site);
    let tax = x.taxes_with_local(local);
    let paid = |id| {
        definition(id)
            .is_some_and(|d| d.steal_fee > 0 || d.steal_clicks > 0 || d.steal_requirement.trashes())
    };
    let mut costs = vec![None];
    for id in possible().filter(|&id| paid(id)) {
        if !costs.contains(&Some(id)) {
            costs.push(Some(id));
        }
    }
    let all = !matches!(site.id.as_str(), "hq" | "rd");
    costs
        .into_iter()
        .map(|title| {
            let text = title.and_then(definition);
            let due = tax.steal_cost(max_advance, text);
            let price = Cost {
                credits: due.credits,
                clicks: due.clicks as usize,
                programs: usize::from(
                    text.and_then(|d| d.steal_requirement.trash_target())
                        .is_some(),
                ),
                ..Cost::default()
            };
            let value = |id| {
                let Some(reward) = prize(id, archives) else {
                    return 0;
                };
                let damage = tax.grip
                    + definition(id).map_or(0, |d| x.entry_grip(site, d, x.credits, max_advance));
                if (paid(id) && Some(id) != title)
                    || damage > x.view.runner.hand_size as i64
                    || !local.permits(x, id, archives, definition(id))
                {
                    return 0;
                }
                reward
            };
            let single = x.steal_once(archives) || price != Cost::default() || title.is_some();
            pile.grade(price, single, all, value)
        })
        .collect()
}

struct Pile {
    pool: List,
    fixed: Vec<Option<PrintId>>,
    unknown: usize,
}

impl Pile {
    fn new(x: &Seat<'_>, site: &Server, removed: Option<&Seen>) -> Option<Self> {
        let rd = site.id == "rd";
        let mut pool = List::new();
        let mut fixed = vec![];
        let mut unknown = 0;
        if rd {
            pool = x.remaining_corp_deck()?;
            for &position in x
                .memory
                .knowledge
                .depths()
                .iter()
                .take(x.view.corp.deck as usize)
            {
                if let Some(id) = position {
                    let n = pool.get_mut(&id).filter(|n| **n > 0)?;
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

        Some(Self {
            pool,
            fixed,
            unknown,
        })
    }

    fn grade(
        &self,
        price: Cost,
        single: bool,
        all: bool,
        value: impl Fn(PrintId) -> usize + Copy,
    ) -> Prizes {
        let Self {
            fixed,
            pool,
            unknown,
        } = self;
        let unknown = *unknown;
        let mut points = Vec::new();
        for (&id, &copies) in pool {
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
            single,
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
    }
}
