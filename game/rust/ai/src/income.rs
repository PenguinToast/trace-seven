//! Public contributions a single Corp root can make to the next score.
//! Use the card's own turn steps with the current visible hand sizes and
//! hosted balance. The cost of buying or denying them belongs to each seat.
use super::*;
use trace7_rules::cards::{Cost, Event, economy::start::Counts, effects};

impl Seat<'_> {
    pub(crate) fn next_payment(&self, d: &Definition, hosted: i64) -> i64 {
        d.start_income(Counts {
            hq: self.view.corp.hand_size,
            grip: self.view.runner.hand_size,
            hosted,
        })
    }

    /// An installed host can take several other sources with it.
    pub(crate) fn root_income(&self, source: &Seen) -> i64 {
        std::iter::once(source)
            .chain(&source.hosted)
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(|p| Some(self.next_payment(rules(p)?, p.counters.credit)))
            .sum()
    }

    /// Only include cash available before paying for advances. A loaded
    /// but uncollected balance or a hypothetical rez isn't spendable cash.
    pub(crate) fn start_income(&self) -> i64 {
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .map(|p| self.root_income(p))
            .sum()
    }

    /// Conservative ceiling on the remaining economic benefit of a pure
    /// finite source. Leave other effects to their specialized evaluations.
    /// Already paid rez costs are sunk. For a click bank compare each use
    /// to taking one credit, including the partial last installment.
    pub(crate) fn remaining_bank_value(&self, p: &Seen) -> Option<i64> {
        if !p.rezzed || !p.hosted.is_empty() || p.suppressed {
            return None;
        }
        let id = p.id?;
        let d = definition(id)?;
        if id.card().kind != Kind::Asset
            || d.credits_loaded_on_rez() <= 0
            || !d.modifiers.is_empty()
            || d.triggers
                .iter()
                .any(|t| !matches!(t.on, Event::Rezzed | Event::Emptied | Event::TurnStarted))
        {
            return None;
        }
        let mut draw = 0i64;
        let mut self_trash = false;
        for effect in effects(id, Event::Emptied) {
            match effect {
                Effect::Draw(n) => draw += i64::from(n),
                Effect::TrashSelf => self_trash = true,
                _ => return None,
            }
        }
        if !self_trash {
            return None;
        }
        let bank = p.counters.credit;
        let turns = d
            .triggers
            .iter()
            .filter(|t| t.on == Event::TurnStarted)
            .count();
        let surplus = match d.abilities {
            [] if turns == 1
                && effects(id, Event::TurnStarted).any(|t| matches!(t, Effect::Take(1..))) =>
            {
                bank.min(self.next_payment(d, bank) * self.view.corp.deck)
            }
            [a] if turns == 0
                && matches!(a.cost, Cost::Click(1))
                && matches!(a.effects(), [Effect::Take(1..)]) =>
            {
                let Payout::FromCounters(n) = a.payout? else {
                    return None;
                };
                let n = i64::from(n).max(1);
                bank - (bank + n - 1) / n
            }
            _ => return None,
        };
        Some(surplus + draw.min(self.view.corp.deck))
    }
}
