//! A retained top card only rules out accesses to that depth. A wider
//! R&D interface can still reach a fresh draw without paying the entry
//! cost of another HQ run or risking a repeat of a known HQ miss.
use super::*;
use crate::runner::access::Funding;

impl Seat<'_> {
    pub(super) fn fresh_before_repeat(&self, pilot: usize, line: Line) -> Option<Proposal> {
        let known = self.memory.knowledge.prefix().count();
        if known == 0
            || self.clicks < 2
            || self
                .memory
                .knowledge
                .prefix()
                .any(|id| id.card().kind == Kind::Agenda)
        {
            return None;
        }
        let rd = self.trip("rd")?;
        let hq = self.trip("hq")?;
        if line.first != hq.run
            || known >= rd.first
            || rd.pass.clicks + hq.pass.clicks > self.clicks
            || rd.pass.credits + hq.pass.credits > self.credits
            || rd.pass.cards + hq.pass.cards > self.hand.len() as i64
        {
            return None;
        }
        // Leave a profitable first visit to a different central intact.
        // When both have been tried the more reliable new sample can
        // displace the next repeated visit, subject to real access costs.
        let retry = self.memory.runs.reached_server("hq");
        if pilot != rd.run && !retry {
            return None;
        }

        let estimate = |trip: &Trip<'_>| {
            let goal = self.breach_goal(trip.site, trip.first)?;
            let paid = goal.evaluate(
                self,
                Funding {
                    cash: self.credits - trip.pass.credits,
                    cards: self.hand.len() as i64 - trip.pass.cards,
                    ..Default::default()
                },
                self.clicks - trip.pass.clicks,
                0,
            );
            if !paid.safe || paid.fatal > 0. || paid.win <= 0. {
                return None;
            }
            Some(
                paid.value
                    - 0.25 * paid.win
                    - (1. - paid.win) * trip.pass.sequence_cost(self, 1, false),
            )
        };
        let first = estimate(&rd)?;
        if first < MIN_VALUE
            || first < estimate(&hq)?
            || pilot != rd.run
                && first <= self.menu_score(&self.view.offers[pilot]) as f64 / 100. + 0.25
        {
            return None;
        }
        let goal = if retry {
            self.memory.runs.plan(Central::Hq, 2)
        } else {
            self.memory.runs.plan(Central::Rd, 1)
        };
        Some(Proposal {
            index: rd.run,
            value: first,
            goal,
        })
    }
}
