//! Turn zero is the current turn. Fresh opportunities can wait until
//! three finishing advances fit. A commitment now can require defending
//! the exposed prize for another turn.
use super::*;
use trace7_rules::cards::{
    Event, RunnerEffect, effects,
    selection::{BoardAction, BoardCard, BoardTiming},
};
use trace7_rules::{Side, observation::Orientation};

#[derive(Debug, Clone, Copy)]
pub(super) struct Bank {
    pub credits: i64,
    pub clicks: i64,
    pub points: i64,
    pub deck: i64,
    pub goal: trace7_rules::observation::PointGoal,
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

/// Fixed older-target placements replace two basic advances with one paid
/// action. The inventory is shared by consecutive scoring windows.
#[derive(Clone, Copy)]
pub(super) struct Advances {
    pub actions: i64,
    pub spent: i64,
}

impl Advances {
    pub(super) fn finishing(needed: i64, available: i64) -> Self {
        let spent = available.min(needed / 2);
        Self {
            actions: needed - spent,
            spent,
        }
    }

    /// Minimum counters to expose before giving the Runner priority for a turn.
    pub(super) fn early(needed: i64, available: i64) -> i64 {
        (needed - 3 - available.min(3)).max(0)
    }
}

pub(super) struct Followup {
    pub now: i64,
    pub wins: bool,
}

pub(super) fn mandatory_draw(agenda: &Seen) -> i64 {
    agenda
        .id
        .into_iter()
        .flat_map(|id| effects(id, Event::Scored))
        .filter_map(|e| match e {
            Effect::Draw(n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

pub(super) fn regular(card: &Seen) -> bool {
    (3..=5).contains(&left(card)) && fixed_cost(card)
}

pub(super) fn fixed_cost(card: &Seen) -> bool {
    agenda(card)
        && card.counters.advancement == 0
        && rules(card).is_some_and(|d| {
            d.requirement.is_none()
                && !d.scoring.is_some_and(|s| s.cost_restriction.is_some())
                && !d
                    .modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::AdvanceAtPoints(_)))
        })
}

impl Seat<'_> {
    pub(crate) fn first_advance_income(&self) -> i64 {
        self.view
            .corp
            .active_identity
            .into_iter()
            .flat_map(|id| effects(id, Event::AdvancedFromZero))
            .filter_map(|e| e.credit_gain().map(i64::from))
            .sum()
    }

    pub(super) fn bank(&self) -> Bank {
        let c = &self.view.corp;
        Bank {
            credits: self.credits,
            clicks: self.clicks,
            deck: c.deck,
            points: c.points,
            goal: c.point_goal(),
            refund: self.first_advance_income(),
        }
    }
}

/// Only paid advances earn this income. A counter placement is
/// different, and an advance must be funded before its rebate.
pub(super) fn advance_receipt(extra: Option<fn(usize) -> i16>, refund: i64, previous: i64) -> i64 {
    extra.map_or(0, |amount| i64::from(amount(previous as usize + 1)))
        + if previous == 0 { refund } else { 0 }
}

/// A future scoring budget spends the same first credit as a live
/// advance. Only check the sequence when it needs a rebate.
pub(crate) fn advances_fit(id: PrintId, refund: i64, cash: i64, from: i64, need: i64) -> bool {
    if cash >= need {
        return true;
    }
    let extra = definition(id).and_then(Definition::advancement_income);
    (extra.is_some() || refund > 0 && from == 0)
        && paid_advances(extra, refund, cash, from, from + need).is_some()
}

pub(super) fn paid_advances(
    extra: Option<fn(usize) -> i16>,
    refund: i64,
    cash: i64,
    from: i64,
    to: i64,
) -> Option<i64> {
    (from..to).try_fold(cash, |cash, n| {
        (cash >= 1).then(|| cash - 1 + advance_receipt(extra, refund, n))
    })
}

impl Bank {
    /// Project a score from the resources left after its last paid action.
    /// Do not count an intervening draw as money or another accelerator.
    pub(super) fn scored(mut self, id: PrintId, draws: i64) -> Self {
        self.points += i64::from(id.card().points.unwrap_or_default());
        self.deck -= draws;
        for effect in effects(id, Event::Scored) {
            if let Some(n) = effect.credit_gain() {
                self.credits += i64::from(n);
            }
            if let Effect::GainClicks(n) = effect {
                self.clicks += i64::from(n);
            }
        }
        for income in definition(id)
            .into_iter()
            .flat_map(|d| d.income_on(Event::Scored))
        {
            if let trace7_rules::cards::economy::Income::BonusOrLosePool { minimum, bonus } = income
            {
                self.credits = if self.credits >= i64::from(minimum) {
                    self.credits + i64::from(bonus)
                } else {
                    0
                };
            }
        }
        self
    }

    /// After choosing to stage now, earning the missing advances
    /// may take a second turn. Pay for each layer once before the
    /// first attack; only the remaining bank carries into scoring.
    pub(super) fn committed_window(
        mut self,
        timeline: &crate::plans::budget::Timeline<'_>,
        funds: crate::plans::budget::Budget,
        target: &Seen,
        rez: i64,
        receipts: [i64; 4],
    ) -> Option<(Self, Window)> {
        let id = target.id?;
        let mut b = funds.pay(1, 0)?;
        let need = left(target);
        let exposed = b.clicks;
        let mut n = 0;
        let extra = rules(target).and_then(Definition::advancement_income);
        let advance = |b: crate::plans::budget::Budget, n| {
            Some(b.pay(1, 1)?.gain(advance_receipt(extra, self.refund, n)))
        };
        while n < exposed {
            b = advance(b, n)?;
            n += 1;
        }
        let at_install = b.cash;
        b = b.pay(0, rez)?;
        // A defended room can shelter an unadvanced agenda while
        // the first later turn replenishes the bank. Reserve enough
        // R&D and reprice every intervening Runner turn.
        let can_wait = exposed == 0
            && rules(target).is_some_and(|d| !d.modifiers.contains(&Modifier::InstallFaceup));
        for score in 1..=2 + i64::from(can_wait) {
            b = timeline
                .next(b)?
                .gain(receipts[score as usize] - receipts[score as usize - 1]);
            while b.clicks > 0 && n < need {
                if b.cash < 1 {
                    b = timeline.earn(b, 1)?;
                } else {
                    b = advance(b, n)?;
                    n += 1;
                }
            }
            if n == need {
                let wins = self.goal.wins(self.points + i64::from(id.card().points?));
                let draws = score + if wins { 0 } else { mandatory_draw(target) };
                if self.deck < draws {
                    return None;
                }
                self.credits = b.cash;
                self.clicks = b.clicks;
                let paid = self.scored(id, draws);
                return Some((
                    paid,
                    Window {
                        install: 0,
                        score,
                        exposed,
                        at_install,
                        after_score: paid.credits,
                        points: paid.points,
                    },
                ));
            }
        }
        None
    }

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
            let Some((after, window)) = self.window(target, rez, turn, 5) else {
                break;
            };
            self = after;
            turn = window.score;
            rez = 0;
            *slot = Some(window);
            if self.goal.wins(self.points) {
                break;
            }
        }
        result
    }

    /// Pay the early counters and new defense before yielding. Waiting
    /// uses basic credits and another compulsory draw, never a guessed
    /// income card. Return the whole scored budget for the next window.
    pub(super) fn window(
        self,
        target: &Seen,
        rez: i64,
        turn: i64,
        horizon: i64,
    ) -> Option<(Self, Window)> {
        self.funded_window(target, rez, turn, horizon, |_, spare| {
            (self.credits + spare, 0)
        })
    }

    /// Quote a stage with a finite income inventory. The callback
    /// receives the installation turn and the total number of clicks
    /// available for income up to then. Return that balance and *only*
    /// the additional payout between the install and the score.
    pub(super) fn funded_window(
        mut self,
        target: &Seen,
        rez: i64,
        mut turn: i64,
        horizon: i64,
        mut income: impl FnMut(i64, i64) -> (i64, i64),
    ) -> Option<(Self, Window)> {
        let mut accrued = 0;
        let id = target.id?;
        let exposed = Advances::early(left(target), 0);
        let value = i64::from(id.card().points.unwrap_or_default());
        let wins = self.goal.wins(self.points + value);
        let draws = 1 + if wins { 0 } else { mandatory_draw(target) };
        let extra = rules(target).and_then(Definition::advancement_income);
        let advance = |cash, from, to| paid_advances(extra, self.refund, cash, from, to);
        while turn < horizon && self.deck >= draws {
            let spare = self.clicks - 1 - exposed;
            let (available, refresh) = income(turn, (accrued + spare).max(0));
            if spare >= 0
                && let Some(at_install) = advance(available, 0, exposed)
                && at_install >= rez
                && let Some(next) = advance(at_install - rez + refresh, exposed, exposed + 3)
            {
                self.credits = next;
                self.clicks = 0;
                self = self.scored(id, draws);
                let window = Window {
                    install: turn,
                    score: turn + 1,
                    exposed,
                    at_install,
                    after_score: self.credits,
                    points: self.points,
                };
                return Some((self, window));
            }
            accrued += self.clicks;
            self.clicks = 3;
            self.deck -= 1;
            turn += 1;
        }
        None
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
        let gain = (w.points.min(bank.goal.target) - points) as f64;
        let finish = if bank.goal.wins(w.points) {
            bank.goal.target as f64 / w.score as f64
        } else {
            0.
        };
        result += (1. - risk) * (gain / (w.score as f64).sqrt() + finish);
        points = w.points;
    }
    result
        - bank.goal.target as f64 * central_win.max(reply_win / (1. + first.score as f64))
        - central_hit * first.score as f64 / 2.
}

impl Seat<'_> {
    /// A steal elsewhere can undo the remote investment. Project the root
    /// as it would look to the Runner, including when planning from HQ.
    fn steal_can_return(&self, first: &Seen, faceup: bool) -> bool {
        self.rig().any(|source| {
            let Some(id) = source.id.filter(|_| !source.suppressed) else {
                return false;
            };
            let Some(rule) = definition(id).and_then(|d| d.board_target) else {
                return false;
            };
            rule.side == Side::Corp
                && matches!(rule.timing, BoardTiming::Any)
                && matches!(rule.action, BoardAction::ReturnToHq)
                && effects(id, Event::Stolen)
                    .any(|e| matches!(e, Effect::Runner(RunnerEffect::BoardTarget)))
                && (rule.filter)(BoardCard {
                    print: first.id.filter(|_| faceup),
                    ice: false,
                    remote: true,
                    rezzed: first.rezzed,
                    faceup,
                })
        })
    }

    pub(super) fn advance_for_followup(&self, first: &Seen) -> Option<i64> {
        let site = self
            .view
            .servers
            .iter()
            .find(|s| s.root_contents().any(|p| p.uid == first.uid))?;
        let next = self.next_score(site, first, false)?;
        (next.now > 0).then_some(if next.wins { 70 } else { 48 })
    }

    /// Find the fewest advances now that let the Corp score, install in the
    /// same remote and finish the next agenda on the following turn. This is
    /// the same question before the first install and after each paid click.
    pub(super) fn next_score(
        &self,
        site: &Server,
        first: &Seen,
        install: bool,
    ) -> Option<Followup> {
        self.opponent?;
        let c = &self.view.corp;
        let id = first.id?;
        let points = i64::from(id.card().points?);
        let draws = 1 + mandatory_draw(first);
        if self.view.phase != "action"
            || site.ice.is_empty()
            || c.deck <= draws
            || near_win(c, points)
            || first.cannot_score
            || rules(first)?.requirement.is_some()
            || rules(first)?
                .scoring
                .is_some_and(|s| s.cost_restriction.is_some())
        {
            return None;
        }
        let targets = || {
            self.hand
                .iter()
                .filter(|p| p.uid != first.uid && regular(p))
        };
        let value = |p: &Seen| printed(p).and_then(|card| card.points).map_or(0, i64::from);
        let best = targets().map(value).max()?;
        let remaining = left(first);
        let bank = self.bank();
        let available = self.delayed_advances();
        let required = Advances::early(remaining, available);
        let limit = (bank.clicks - i64::from(install)).min(remaining - 1);
        let income = self.start_income();
        for now in required..=limit {
            let finish = Advances::finishing(remaining - now, available);
            let refund = if now > 0 && first.counters.advancement == 0 {
                bank.refund
            } else {
                0
            };
            let funds = bank.credits - now + refund;
            if funds < 0 || (now > 0 && bank.credits == 0) {
                break;
            }
            let route = self.coverage_after(site, funds, None);
            let guard = if route.stop {
                route
            } else {
                self.scoring_guard(site, route, funds)
            };
            // Keep the same defensive layer across both contests. Reserve its
            // rez before scoring, and never debit that layer a second time.
            let credits = funds + income - guard.paid - finish.actions;
            if guard.tax == 0. || credits < 0 {
                continue;
            }
            let after = Bank {
                clicks: 3 - finish.actions,
                credits,
                ..bank
            }
            .scored(id, draws);
            let unused = available - finish.spent;
            let Some(second) = targets()
                .filter(|p| {
                    let needed = left(p);
                    let early = Advances::early(needed, unused);
                    after.clicks > early
                        && after.credits > 0
                        && after.credits + after.refund >= needed
                        && (after.goal.wins(after.points + value(p))
                            || after.deck > mandatory_draw(p))
                })
                .max_by_key(|p| value(p))
            else {
                continue;
            };
            if !guard.stop
                && guard.tax <= (self.contest_bank(3) + self.run_funding(site)) as f64
                && !self.stops_by_clicks(site, defense::Layer::Current, id, funds)
                || self.exposes_score_behind(id, site, defense::Layer::Current, guard, funds)
            {
                return None;
            }
            let wins = after.goal.wins(after.points + value(second));
            if now > required {
                // No benefit from accelerating a smaller agenda ahead of a
                // winning one, or from staging a card that can score from HQ.
                if (!wins && after.goal.wins(after.points + best))
                    || self.fast_from_hand(second, after.credits)
                {
                    return None;
                }
                let faceup = if install {
                    rules(first)?.modifiers.contains(&Modifier::InstallFaceup)
                } else {
                    first.rezzed || first.orientation == Some(Orientation::Faceup)
                };
                let signal = required == 0
                    && first.counters.advancement == 0
                    && !faceup
                    && self.own.is_none_or(|list| {
                        list.keys()
                            .any(|id| matches!(id.card().kind, Kind::Asset | Kind::Upgrade))
                    });
                if signal && remaining == 3 && !wins && refund == 0 {
                    return None;
                }
                let mut risk = self.reveal_risk(site, defense::Layer::Current, funds, 0, first);
                if risk > 0. && near_win(&self.view.runner, points) {
                    return None;
                }
                if self.steal_can_return(first, faceup) {
                    for central in ["hq", "rd"] {
                        let location = self.server(central);
                        if let Some((hit, _)) = self.central_odds(
                            location,
                            self.guard(location, funds),
                            install.then_some(first),
                        ) {
                            risk = risk.max(hit);
                        }
                    }
                }
                let loss = 2 * (now - required) - refund + if signal { 1 + remaining } else { 0 };
                if risk * (loss as f64) >= (1. - risk) * if wins { 1. } else { 0.5 } {
                    return None;
                }
            }
            return Some(Followup { now, wins });
        }
        None
    }
}
