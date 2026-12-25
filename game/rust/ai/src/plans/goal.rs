//! Number of further successful contests to reach the goal. The
//! continuation knows which prizes remain, but assumes nothing about
//! the stability of today's prices or which contests a seat can win.
use crate::*;
use std::cell::RefCell;

type Award = [usize; 2];

pub(crate) struct Stakes {
    awards: Vec<(PrintId, Award)>,
    need: Award,
    quotes: RefCell<Vec<(Award, Award, [f64; 2])>>,
}

impl Stakes {
    fn remaining(s: &Seat<'_>) -> Option<Self> {
        let v = s.view;
        let list = if s.corp() { s.own } else { s.opponent }?;
        let need = [&v.corp, &v.runner].map(|p| (p.goal - p.points).max(0) as usize);
        if need.iter().any(|&n| n > 12) {
            return None;
        }
        let mut awards = Vec::new();
        for (&id, &count) in list {
            if id.card().kind != Kind::Agenda {
                continue;
            }
            let pair = [
                prizes::award(id, trace7_rules::Side::Corp, false)?,
                prizes::prize(id, false)?,
            ];
            if awards.len() + count as usize > 32 {
                return None;
            }
            awards.extend(std::iter::repeat_n((id, pair), count as usize));
        }
        for p in v
            .corp
            .scored
            .iter()
            .chain(&v.runner.scored)
            .chain(&v.corp.other)
        {
            if let Some(id) = p.id.filter(|id| id.card().kind == Kind::Agenda) {
                let i = awards.iter().position(|(q, _)| *q == id)?;
                awards.swap_remove(i);
            }
        }
        Some(Self {
            awards,
            need,
            quotes: RefCell::default(),
        })
    }

    fn price(&self, id: PrintId, amount: Award) -> Option<[f64; 2]> {
        let omit = self.awards.iter().position(|(q, _)| *q == id)?;
        let pair = self.awards[omit].1;
        let mut cache = self.quotes.borrow_mut();
        if let Some((_, _, value)) = cache.iter().find(|(a, b, _)| *a == pair && *b == amount) {
            return Some(*value);
        }
        let value = [0, 1].map(|s| {
            let rest = self
                .awards
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != omit)
                .map(|(_, (_, award))| award[s])
                .filter(|&n| n > 0);
            saved(self.need[s], amount[s], rest)
        });
        cache.push((pair, amount, value));
        Some(value)
    }
}

/// Sum the chances of being done after k other captures *only* if
/// this prize was won. Each k-subset is equally likely. Drop sums at
/// the goal and stop at goal-1 captures, since each contributes >=1.
/// Convert the contests saved to units of an average remaining prize.
fn saved(need: usize, reward: usize, others: impl Iterator<Item = usize>) -> f64 {
    if reward == 0 || need == 0 {
        return 0.;
    }
    let mut counts = [[0.; 12]; 12];
    counts[0][0] = 1.;
    let mut n = 0;
    let mut total = 0;
    for pts in others {
        n += 1;
        total += pts;
        for k in (1..=n.min(need - 1)).rev() {
            for sum in pts + k - 1..need {
                counts[k][sum] += counts[k - 1][sum - pts];
            }
        }
    }
    if total < need {
        return reward.min(need) as f64;
    }
    let mut ways = 1.;
    let mut captures = 0.;
    for (k, row) in counts.iter().enumerate().take(need.min(n + 1)) {
        captures += row[need.saturating_sub(reward)..need].iter().sum::<f64>() / ways;
        ways *= (n - k) as f64 / (k + 1) as f64;
    }
    captures * total as f64 / n as f64
}

impl Seat<'_> {
    fn remaining_stakes(&self) -> Option<&Stakes> {
        self.estimates
            .stakes
            .get_or_init(|| Stakes::remaining(self))
            .as_ref()
    }

    /// A remaining award can end the game in one score. Its location
    /// and the earliest funded scoring turn are separate questions.
    pub(crate) fn corp_match_point(&self) -> bool {
        self.remaining_stakes().map_or_else(
            || near_win(&self.view.corp, 3),
            |s| s.awards.iter().any(|(_, award)| award[0] >= s.need[0]),
        )
    }

    /// Both seats use the same fee and goal progress for a central
    /// steal. A credit-only forecast leaves the rig and grip intact.
    pub(crate) fn attack_stake(&self, site: &Server, id: PrintId) -> Option<(i64, f64)> {
        let (spend, _, stake) = self.priced_stake(site, id)?;
        (spend.clicks == 0 && spend.cards == 0).then_some((spend.credits, stake))
    }

    /// Price through the point award. Any reply to a nonwinning
    /// theft must then be settled against what this payment leaves.
    pub(crate) fn priced_stake(
        &self,
        site: &Server,
        id: PrintId,
    ) -> Option<(super::budget::Spend, i64, f64)> {
        let d = definition(id)?;
        if d.steal_shuffle.is_some() || prizes::steal_target(d).is_some() || d.psi.is_some() {
            return None;
        }
        let (credits, clicks, cards) = self.future_steal(site, id)?;
        let spend = super::budget::Spend {
            credits,
            clicks,
            cards,
        };
        let points = prizes::prize(id, false)? as i64 - self.steal_taxes(site).points;
        (points > 0).then(|| (spend, points, self.goal_stakes(id, 0, points).1))
    }

    /// A line which continues after a theft needs a surviving grip.
    /// Use this conservative budget only for the forecast. The live
    /// breach can buy or spend prevention from the actual remainder.
    pub(crate) fn continued_stake(
        &self,
        site: &Server,
        id: PrintId,
    ) -> Option<(super::budget::Spend, f64)> {
        if trace7_rules::cards::effects(id, trace7_rules::cards::Event::Stolen)
            .any(|e| matches!(e, Effect::Tag(_) | Effect::Damage(..)))
        {
            return None;
        }
        let (mut spend, points, value) = self.priced_stake(site, id)?;
        if self.view.runner.points + points < self.view.runner.goal {
            spend.cards += self.theft_hit(id, true, &mut 0, &mut 0);
        }
        Some((spend, value))
    }

    /// Conditional strategic utility only. Proofs and payments continue
    /// to use the actual points, never the expected number of captures.
    pub(crate) fn goal_stakes(&self, id: PrintId, gain: i64, stolen: i64) -> (f64, f64) {
        let v = self.view;
        let amount = [
            gain.min(v.corp.goal - v.corp.points).max(0) as usize,
            stolen.min(v.runner.goal - v.runner.points).max(0) as usize,
        ];
        let [a, b] = self
            .remaining_stakes()
            .and_then(|s| s.price(id, amount))
            .unwrap_or_else(|| amount.map(|n| n as f64));
        (a, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_point_can_save_a_whole_contest_at_the_opening() {
        // 7->6 leaves three successes instead of four. 6->5
        // still needs three. A different deck changes the threshold.
        assert_eq!(saved(7, 1, [2; 8].into_iter()), 2.);
        assert_eq!(saved(6, 1, [2; 8].into_iter()), 0.);
        assert_eq!(saved(7, 1, [3; 5].into_iter()), 3.);
        // Of the six orders of [1,2,3], two have 3 first and
        // two see 1 and 2 first. Each saves exactly one capture.
        assert!((saved(4, 1, [1, 2, 3].into_iter()) - 4. / 3.).abs() < 1e-12);
    }
}
