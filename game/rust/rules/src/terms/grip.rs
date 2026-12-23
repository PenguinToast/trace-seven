//! A grip pump grants one paid activation. Only a live quote against the
//! same ice can be chained to a second activation or a virus-funded break.
use super::encounter::BreakTerms;
use crate::{
    Action, Game, Piece, Uid,
    run::{self, Choice, Window},
    runner,
};
use serde::Serialize;
use trace7_cards::ice::BreakPayment;

#[derive(Debug, Serialize)]
pub struct GripPump {
    pub source: Uid,
    pub amount: i16,
    pub combo: Option<Combo>,
}

#[derive(Debug, Serialize)]
pub struct Combo {
    pub ice: Uid,
    pub cards: usize,
    pub per: u8,
    pub viruses: u8,
    pub selection: BreakTerms,
}

pub enum GripFollow {
    Activate,
    PickRows,
}

impl Combo {
    fn new(g: &Game, p: &Piece, amount: i16) -> Option<Self> {
        let run = g.run.as_ref().filter(|r| r.phase == Window::EncounterIce)?;
        let ice = run.ice?;
        let breaker = run::breaker(g, p.id)?;
        let BreakPayment::Virus(viruses) = breaker.payment else {
            return None;
        };
        let counters = g.viruses(p).checked_div(i16::from(viruses))?;
        if amount <= 0 || counters <= 0 || !g.pump_can_help(p) || g.run_breaker_tax() > 0 {
            return None;
        }
        let gap = i32::from(run::strength(g, ice)?) - i32::from(run::strength(g, p.uid)?);
        if gap <= 0 {
            return None;
        }
        let cards = usize::try_from((gap - 1) / i32::from(amount) + 1).ok()?;
        if cards > g.runner.hand.len() {
            return None;
        }
        let per = breaker.break_count;
        let selection = g.break_terms(run, p.uid, usize::from(per) * counters as usize);
        (selection.max != 0).then_some(Self {
            ice,
            cards,
            per,
            viruses,
            selection,
        })
    }
}

impl BreakTerms {
    // Grip chains never include click, exact-count or fixed-batch costs.
    fn accepts_grip(&self, rows: &[usize]) -> bool {
        !rows.is_empty()
            && rows.len() <= self.max
            && rows.windows(2).all(|w| w[0] < w[1])
            && rows.iter().all(|i| self.eligible.contains(i))
            && rows.iter().filter(|i| self.printed.contains(i)).count() <= self.limit
    }
}

impl GripPump {
    pub(super) fn new(g: &Game, p: &Piece, amount: i16) -> Box<Self> {
        Box::new(Self {
            source: p.uid,
            amount,
            combo: Combo::new(g, p, amount),
        })
    }

    pub fn accepts(&self, g: &Game, ice: &str, cards: usize, rows: &[usize]) -> bool {
        self.combo.as_ref().is_some_and(|q| {
            q.cards == cards && g.uid(q.ice) == ice && q.selection.accepts_grip(rows)
        })
    }

    /// The next live menu must still offer the same source, price, counter
    /// payment and rows. Any new payment or reaction stops automation.
    pub fn follow(
        &self,
        g: &Game,
        action: &Action,
        remaining: usize,
        rows: &[usize],
    ) -> Option<GripFollow> {
        let q = self.combo.as_ref()?;
        let run = g.run.as_ref()?;
        if run.phase != Window::EncounterIce || run.ice != Some(q.ice) {
            return None;
        }
        if remaining > 0 {
            let Action::Ability { uid, .. } = *action else {
                return None;
            };
            if uid != self.source {
                return None;
            }
            let next = g.action_terms(action).grip_pump?;
            let quote = next.combo?;
            return (next.amount == self.amount
                && quote.cards == remaining
                && quote.per == q.per
                && quote.viruses == q.viruses
                && quote.selection.accepts_grip(rows))
            .then_some(GripFollow::Activate);
        }
        let step = match *action {
            Action::Encounter(Choice::Break { uid, cost: 0, .. }) if uid == self.source => {
                GripFollow::PickRows
            }
            Action::Encounter(Choice::FullBreak {
                uid,
                cost: 0,
                boost: 0,
            }) if uid == self.source && run.subs.len() == 1 => GripFollow::Activate,
            _ => return None,
        };
        let p = g.piece(self.source)?;
        let plan = run::break_plan(g, self.source)?;
        if g.preferred_break(p).is_some()
            || plan.price != 0
            || plan.boost != 0
            || plan.payment != BreakPayment::Virus(q.viruses)
            || plan.per != q.per
            || !g.break_terms(run, self.source, plan.max).accepts_grip(rows)
        {
            return None;
        }
        Some(step)
    }
}

impl Game {
    pub fn grip_payment(&self, source: &str, action: &Action, card: &str) -> bool {
        let Some(runner::Pending::TrashGrip { source: uid, .. }) = self.runner_pending.as_ref()
        else {
            return false;
        };
        let Action::Runner(runner::Choice::Pick(selected)) = *action else {
            return false;
        };
        self.uid(*uid) == source
            && self
                .runner
                .hand
                .iter()
                .any(|p| p.uid == selected && self.handle(p) == card)
    }
}
