//! Turn-zero is the current turn. Each installation is exposed for at most
//! one Runner turn, with three advances reserved for the scoring turn.
use super::*;
use trace7_rules::cards::{Event, effects};

#[derive(Debug, Clone, Copy)]
pub(super) struct Bank {
    pub credits: i64,
    pub clicks: i64,
    pub points: i64,
    pub deck: i64,
    pub goal: i64,
    pub refund: i64,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Window {
    pub install: i64,
    pub score: i64,
    pub exposed: i64,
    pub at_install: i64,
    pub after_score: i64,
    pub points: i64,
}

pub(super) fn mandatory_draw(agenda: &Seen) -> i64 {
    rules(agenda)
        .and_then(|d| {
            d.ai.iter().find_map(|h| match *h {
                Hint::ScoreDraw(n) => Some(i64::from(n)),
                _ => None,
            })
        })
        .unwrap_or(0)
}

pub(super) fn regular(card: &Seen) -> bool {
    agenda(card)
        && card.counters.advancement == 0
        && (3..=5).contains(&left(card))
        && rules(card).is_some_and(|d| {
            d.requirement.is_none() && !d.scoring.is_some_and(|s| s.cost_restriction.is_some())
        })
}

impl Seat<'_> {
    pub(super) fn bank(&self) -> Bank {
        let c = &self.view.corp;
        let refund = c
            .active_identity
            .into_iter()
            .flat_map(|id| effects(id, Event::AdvancedFromZero))
            .map(|e| {
                if let Effect::Gain(n) = e {
                    i64::from(n)
                } else {
                    0
                }
            })
            .sum();
        Bank {
            credits: self.credits,
            clicks: self.clicks,
            deck: c.deck,
            points: c.points,
            goal: c.goal,
            refund,
        }
    }
}

impl Bank {
    /// An installed layer gets paid for once, regardless of which access
    /// forces the rez. The second window inherits the exact first payout.
    pub(super) fn schedule<const N: usize>(
        mut self,
        order: [&Seen; N],
        mut rez: i64,
    ) -> [Option<Window>; N] {
        let mut result = [None; N];
        let mut turn = 0;
        for (slot, target) in result.iter_mut().zip(order) {
            let Some(id) = target.id else { break };
            let exposed = (left(target) - 3).max(0);
            let value = i64::from(id.card().points.unwrap_or_default());
            let wins = self.points + value >= self.goal;
            let draws = 1 + if wins { 0 } else { mandatory_draw(target) };
            while turn < 5 && self.deck >= draws {
                let spare = self.clicks - 1 - exposed;
                let available = self.credits + spare;
                let early = if exposed > 0 { self.refund } else { 0 };
                let at_install = available - exposed + early;
                let reserve = at_install - rez;
                let next = reserve + (self.refund - early);
                if spare >= 0 && (exposed == 0 || available >= 1) && reserve >= 1 && next >= 3 {
                    self.credits = next - 3;
                    self.clicks = 0;
                    for effect in effects(id, Event::Scored) {
                        match effect {
                            Effect::Gain(n) => self.credits += i64::from(n),
                            Effect::GainClicks(n) => self.clicks += i64::from(n),
                            _ => (),
                        }
                    }
                    self.points += value;
                    self.deck -= draws;
                    *slot = Some(Window {
                        install: turn,
                        score: turn + 1,
                        exposed,
                        at_install,
                        after_score: self.credits,
                        points: self.points,
                    });
                    turn += 1;
                    rez = 0;
                    break;
                }
                self.credits += self.clicks;
                self.clicks = 3;
                self.deck -= 1;
                turn += 1;
            }
            if slot.is_none() || wins {
                break;
            }
        }
        result
    }
}

/// Pair rewards are conditional, not independent. Use the worse of the
/// two contest risks and cap agenda points at the actual victory threshold.
pub(super) fn reward(
    bank: Bank,
    windows: [Option<Window>; 2],
    steal: [f64; 2],
    central_win: f64,
    central_hit: f64,
    reply_win: f64,
) -> f64 {
    let Some(first) = windows[0] else { return 0. };
    let mut result = 0.;
    let mut risk = 0_f64;
    let mut points = bank.points;
    for (window, exposure) in windows.into_iter().zip(steal) {
        let Some(w) = window else { break };
        risk = risk.max(exposure);
        let gain = (w.points.min(bank.goal) - points) as f64;
        let finish = if w.points >= bank.goal {
            bank.goal as f64 / w.score as f64
        } else {
            0.
        };
        result += (1. - risk) * (gain / (w.score as f64).sqrt() + finish);
        points = w.points;
    }
    result
        - bank.goal as f64 * central_win.max(reply_win / (1. + first.score as f64))
        - central_hit * first.score as f64 / 2.
}

impl Seat<'_> {
    /// A spare advance can leave a click to install the second agenda
    /// directly after scoring. Count acceleration only on the older card
    /// and reserve the entire rez liability before pricing either score.
    pub(super) fn advance_for_followup(&self, first: &Seen) -> Option<i64> {
        self.opponent?;
        let c = &self.view.corp;
        let points = i64::from(printed(first)?.points?);
        if self.view.phase != "action"
            || c.deck <= 1 + mandatory_draw(first)
            || near_win(c, points)
            || self.credits < 1
            || self.clicks < 1
            || first.cannot_score
            || !regular(first)
        {
            return None;
        }
        let site = self
            .view
            .servers
            .iter()
            .find(|s| !s.ice.is_empty() && s.root.iter().any(|p| p.uid == first.uid))?;
        let acceleration = self.delayed_advances();
        let actions = |n: i64| n - acceleration.min(n / 2);
        let remaining = left(first);
        // If this turn's advance doesn't bring the next install forward,
        // preserve the facedown card.
        if actions(remaining) != 3 || actions(remaining - 1) != 2 {
            return None;
        }
        let refund = self.bank().refund;
        let funds = self.credits - 1 + refund;
        let guard = self.coverage_after(site, funds, None);
        let spare = funds + self.start_income() - guard.paid - 2;
        if guard.tax == 0.
            || spare < 1
            || self.exposes_score(first.id?, site, guard)
            || (!guard.stop && guard.tax <= (self.contest_bank(3) + self.run_funding(site)) as f64)
        {
            return None;
        }
        let next = self
            .hand
            .iter()
            .filter(|p| regular(p) && left(p) == 3 && left(p) <= spare + refund)
            .filter_map(|p| Some(i64::from(printed(p)?.points?)))
            .max()?;
        if near_win(c, points + next) {
            Some(70)
        } else if remaining == 3 && refund == 0 {
            None
        } else {
            Some(48)
        }
    }
}
