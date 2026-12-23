//! Pump and break activations priced in cards or adjusted by an actual
//! payment source. Defer all benefits until costs and their reactions settle.
use super::{Action, Batch, Game, Piece, Result, Uid, Window, breakers, definition};
use crate::{
    effects::Task,
    pay,
    runner::{self, Choice, Pending},
};
use serde::{Deserialize, Serialize};
use trace7_cards::{
    Modifier, Subroutine,
    ice::{Interface, InterfaceCost},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Payment {
    pub(crate) source: Uid,
    pub(crate) terms: Interface,
    pub(crate) picked: Vec<Uid>,
    pump: bool,
    ice: Option<Uid>,
    pub(crate) batch: Option<Batch>,
}

impl Game {
    pub fn manual_interface(&self, source: Uid, pump: bool) -> Option<Interface> {
        definition(self.piece(source)?.id)?
            .modifiers
            .iter()
            .find_map(|m| match *m {
                Modifier::ManualPump(terms) if pump => Some(terms),
                Modifier::ManualBreak(terms) if !pump => Some(terms),
                _ => None,
            })
    }

    pub fn interface_fee(&self, terms: Interface, pump: bool) -> i16 {
        let price = if let InterfaceCost::Credits(n) = terms.cost {
            n
        } else {
            0
        };
        if pump {
            price
        } else {
            price.saturating_add(self.run_breaker_tax())
        }
    }

    pub(super) fn can_pay_interface(&self, p: &Piece, terms: Interface, pump: bool) -> bool {
        if self.program_restriction(p).is_some()
            || pay::ability(self, p.uid) < self.interface_fee(terms, pump)
        {
            return false;
        }
        match terms.cost {
            InterfaceCost::Credits(_) => true,
            InterfaceCost::TrashGrip(n) => self.runner.hand.len() >= usize::from(n),
            InterfaceCost::TrashInstalled => !self.rig.is_empty(),
        }
    }

    pub(super) fn end_run_subroutine(&self, index: usize) -> bool {
        self.run
            .as_ref()
            .and_then(|r| self.piece(r.ice?))
            .and_then(|ice| super::live_subroutines(self, ice).nth(index))
            .is_some_and(|row| matches!(row.instruction, Subroutine::EndRun))
    }

    pub fn interface_rows(&self, source: Uid, end_only: bool) -> impl Iterator<Item = usize> + '_ {
        let limits = self.break_limits(source);
        self.run
            .iter()
            .flat_map(|r| r.subs.iter().enumerate())
            .filter(move |(index, s)| {
                limits.eligible(s) && (!end_only || self.end_run_subroutine(*index))
            })
            .map(|(i, _)| i)
    }
}

pub(super) fn activate(g: &mut Game, source: Uid, pump: bool) -> Result<()> {
    let terms = g
        .manual_interface(source, pump)
        .ok_or("Missing manual interface")?;
    activate_with(g, source, pump, terms)
}

pub(super) fn activate_with(g: &mut Game, source: Uid, pump: bool, terms: Interface) -> Result<()> {
    g.passed = false;
    let mut payment = Box::new(Payment {
        source,
        terms,
        pump,
        picked: Vec::new(),
        ice: g.run.as_ref().and_then(|r| r.ice),
        batch: None,
    });
    if matches!(terms.cost, InterfaceCost::Credits(_)) {
        let start = g.queue.len();
        let amount = g.interface_fee(terms, pump);
        if pay::pay_and_check_stealth(g, source, amount)?
            && let Some(n) = terms.with_stealth
        {
            payment.terms.amount = n;
        }
        g.queue.insert(start, Task::ResolveInterface(payment));
        Ok(())
    } else {
        runner::interrupt(g, Pending::InterfaceCost(payment))
    }
}

impl Payment {
    pub(crate) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        let cards = match self.terms.cost {
            InterfaceCost::TrashGrip(_) => &g.runner.hand,
            InterfaceCost::TrashInstalled => &g.rig,
            InterfaceCost::Credits(_) => return,
        };
        out.extend(
            cards
                .iter()
                .filter(|p| !self.picked.contains(&p.uid))
                .map(|p| Action::Runner(Choice::Pick(p.uid))),
        );
    }

    pub(crate) fn resume(mut self: Box<Self>, g: &mut Game, choice: &Choice) -> Result<()> {
        let Choice::Pick(uid) = *choice else {
            return Err("Missing trash target");
        };
        self.picked.push(uid);
        let installed = matches!(self.terms.cost, InterfaceCost::TrashInstalled);
        if let InterfaceCost::TrashGrip(n) = self.terms.cost
            && self.picked.len() < usize::from(n)
        {
            return runner::interrupt(g, Pending::InterfaceCost(self));
        }
        let fee = g.interface_fee(self.terms, self.pump);
        let source = self.source;
        let cards = std::mem::take(&mut self.picked);
        g.queue.push(Task::ResolveInterface(self));
        if fee > 0 {
            // Grip costs precede an additional break fee, paid after trash reactions.
            g.queue.push(Task::AbilityBalance { source, cost: fee });
        }
        if installed {
            g.trash_as_cost(uid)
        } else {
            g.trash_grip_cost(&cards)
        }
    }

    pub(crate) fn finish(self, g: &mut Game) -> Result<()> {
        if self.pump {
            breakers::apply_boost(g, self.source, i16::from(self.terms.amount));
            return Ok(());
        }
        if g.run
            .as_ref()
            .is_none_or(|r| r.phase != Window::EncounterIce || r.ice != self.ice)
            || g.interface_rows(self.source, self.terms.end_run_only)
                .next()
                .is_none()
        {
            return Ok(());
        }
        if self.terms.end_run_only {
            breakers::select_ending(g, self.source)?;
        } else {
            breakers::select(g, self.source, self.terms.amount)?;
        }
        if let Some(batch) = self.batch {
            batch.finish(g)?;
        }
        Ok(())
    }
}
