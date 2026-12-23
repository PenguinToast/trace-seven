//! Side benefits of equal-point scoring lines. Only count recipients and
//! amounts visible to the acting Corp at this decision.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, effects, orders::Rule};
mod followthrough;

impl Seat<'_> {
    /// The initial offer reveals no card identities. Preserve a mandatory
    /// draw and avoid putting a winning agenda into unprotected Archives.
    /// Once committed the cards left over will be trashed even on decline.
    pub(super) fn free_ice_from_top(&self, a: &Offer) -> Option<i64> {
        let v = self.view;
        let count = rules(v.focus.as_ref()?)?
            .ai
            .iter()
            .find_map(|hint| match hint {
                Hint::FreeIceFromTop(n) => Some(i64::from(*n)),
                _ => None,
            })?;
        let ice = |o: &Offer| o.pick_purpose == Some("install") && o.deck_position.is_some();
        if ice(a) {
            return Some(60 + 10 * i64::from(printed(a)?.cost.unwrap_or(0)));
        }
        let yes = a.answer?;
        if v.offers.iter().any(ice) {
            return Some(7);
        }
        let rescue = v
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|p| !p.suppressed && rules(p).and_then(research::recycler).is_some());
        let safe = v.corp.deck > count
            && !self.spends_last_turns(count)
            && (!near_win(&v.runner, 3) || rescue);
        Some(if yes == safe { 100 } else { 0 })
    }

    /// Spend spare clicks only when they can unlock the entire reward.
    pub(super) fn improve_score(&self, p: &Seen, d: &Definition) -> Option<usize> {
        if self.clicks <= 0 {
            return None;
        }
        if let Some(goal) = d.ai.iter().find_map(|hint| match hint {
            Hint::ScoreBankThreshold(n) => Some(i64::from(*n)),
            _ => None,
        }) && self.credits < goal
        {
            return self
                .view
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| legal(a) && a.click_cost <= self.clicks && cost(a) <= self.credits)
                .filter_map(|(i, a)| {
                    let gain = match a.kind {
                        "credit" => 1,
                        "play" => self.cash_gain(a),
                        _ => return None,
                    };
                    (gain > 0 && self.credits + gain + self.clicks - a.click_cost.max(1) >= goal)
                        .then_some((gain, i))
                })
                .max()
                .map(|(_, i)| i);
        }
        if !d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::IceRezDiscountPerAgendaCounter(1..)))
        {
            return None;
        }
        let step = i64::from(d.scoring?.overadvance?).max(1);
        let extra = (p.counters.advancement - p.advancement?).max(0);
        let needed = step - extra % step;
        let useful = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| {
                !p.rezzed
                    && printed(*p)
                        .and_then(|c| c.cost)
                        .is_some_and(|n| i64::from(n) > extra / step)
            })
            .count() as i64;
        if useful <= needed || self.credits < needed || self.clicks < needed {
            return None;
        }
        self.offer("advance", p)
    }

    pub(super) fn score_opportunity(&self, agenda: &Seen) -> i64 {
        let Some(d) = rules(agenda) else {
            return 0;
        };
        let mut gain = 0;
        for hint in d.ai {
            match *hint {
                Hint::FreeRootsOnScore(limit) => {
                    let mut costs: Vec<_> = self
                        .hand
                        .iter()
                        .chain(&self.view.corp.discard)
                        .filter_map(printed)
                        .filter(|p| matches!(p.kind, Kind::Asset | Kind::Upgrade))
                        .filter_map(|p| p.cost)
                        .collect();
                    costs.sort_unstable_by_key(|&n| std::cmp::Reverse(n));
                    gain += costs
                        .into_iter()
                        .take(limit.into())
                        .map(i64::from)
                        .sum::<i64>();
                }
                Hint::DrainGripOnScore => {
                    gain += self
                        .view
                        .runner
                        .credits
                        .min(self.view.runner.hand_size as i64)
                }
                _ => {}
            }
        }
        for modifier in d.modifiers {
            gain += match *modifier {
                Modifier::MaxRunnerHand(n) => i64::from(n),
                Modifier::MaxHandWhileTagged(n) if self.view.runner.tagged() => i64::from(n),
                _ => 0,
            };
        }
        gain
    }
}
