//! Pump and break activations priced in cards or adjusted by an actual
//! payment source. Defer all benefits until costs and their reactions settle.
use super::{Action, Batch, Game, Piece, Result, Uid, breakers, definition};
use crate::{
    InstallationId,
    effects::Task,
    pay,
    runner::{self, Choice, Pending},
};
use serde::{Deserialize, Serialize};
use trace7_cards::{
    Modifier, Subroutine,
    ice::{BreakLimit, Interface, InterfaceCost},
};

// Deploy the funding reader before writing a split that still owns cards.
pub(super) const WRITE_INTERFACE_PAYMENTS: bool = cfg!(test);

/// While choosing cards, the signed prompt contains physical picks. Once
/// complete, the split owns the exact sacrifice until all costs are paid.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Payment<Cards = Vec<Uid>> {
    pub source: Uid,
    installation: u64,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    incarnation: u32,
    pub terms: Interface,
    pub picked: Cards,
    pump: bool,
    ice: Option<Uid>,
    // Only the committed task carries a window. The signed, pre-debit
    // question still has its original representation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    window: Option<breakers::PaidWindow>,
    pub(crate) batch: Option<Batch>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum Sacrifice {
    Installed(InstallationId),
    Grip(Vec<Uid>),
}

pub(crate) type Purchase = Payment<Sacrifice>;

impl<Cards> Payment<Cards> {
    fn replace_cards<T>(self, picked: T) -> (Payment<T>, Cards) {
        (
            Payment {
                source: self.source,
                installation: self.installation,
                incarnation: self.incarnation,
                terms: self.terms,
                picked,
                pump: self.pump,
                ice: self.ice,
                window: self.window,
                batch: self.batch,
            },
            self.picked,
        )
    }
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

    pub(crate) fn validate_interface_payment(&self) -> Result<()> {
        if self.funding.is_some() {
            for task in self.queue.iter() {
                if let Task::ResolveInterface(p) = task
                    && let InterfaceCost::TrashInstalled = p.terms.cost
                    && !p.picked.is_empty()
                    && !matches!(p.picked.as_slice(), [uid] if self.rig.iter().any(|piece| piece.uid == *uid))
                {
                    return Err("Invalid installed card");
                }
            }
        }
        Ok(())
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
    let p = g.piece(source).ok_or("Missing interface source")?;
    let mut payment = Box::new(Payment {
        source,
        installation: p.handle,
        incarnation: p.incarnation,
        terms,
        pump,
        picked: Vec::new(),
        ice: g.run.as_ref().and_then(|r| r.ice),
        window: None,
        batch: None,
    });
    if matches!(terms.cost, InterfaceCost::Credits(_)) {
        payment.window = Some(breakers::PaidWindow::capture(g)?);
        let checkpoint = g.before_cost();
        let amount = g.interface_fee(terms, pump);
        if pay::pay_and_check_stealth(g, source, amount)?
            && let Some(n) = terms.with_stealth
        {
            payment.terms.amount = n;
        }
        checkpoint.defer(g, Task::ResolveInterface(payment));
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
        if self.batch.as_ref().is_some_and(|batch| !batch.available(g)) {
            return Err("Invalid subroutine selection");
        }
        self.window = Some(breakers::PaidWindow::capture(g)?);
        if WRITE_INTERFACE_PAYMENTS && fee > 0 {
            let cards = if installed {
                let p = g
                    .rig
                    .iter()
                    .find(|p| p.uid == uid)
                    .ok_or("Invalid sacrifice")?;
                Sacrifice::Installed(p.installation_id())
            } else {
                Sacrifice::Grip(std::mem::take(&mut self.picked))
            };
            let (purchase, _) = self.replace_cards(cards);
            return pay::interface(g, Box::new(purchase));
        }
        if installed && fee > 0 {
            // A trashed card can pay the same ability's surcharge. Keep the
            // physical target while the payment and its interrupts resolve.
            g.queue.push(Task::ResolveInterface(self));
            g.queue.push(Task::AbilityBalance { source, cost: fee });
            return Ok(());
        }
        let cards = std::mem::take(&mut self.picked);
        self.enqueue(g)?;
        if fee > 0 {
            // Earlier writers committed grip cards before the credit split.
            g.queue.push(Task::AbilityBalance { source, cost: fee });
        }
        if installed {
            g.trash_as_cost(uid)
        } else {
            g.trash_grip_cost(&cards)
        }
    }

    fn enqueue(self: Box<Self>, g: &mut Game) -> Result<()> {
        if !self.pump && !self.terms.end_run_only {
            // Trash reactions or a surcharge can outlive this encounter.
            let count = BreakLimit::Fixed(usize::from(self.terms.amount));
            let selection = breakers::PaidInteraction::selection(g, count, false)?;
            if self.ice != g.run.as_ref().and_then(|run| run.ice) {
                return Err("Invalid interface target");
            }
            selection.enqueue(g, self.source, self.batch);
        } else {
            g.queue.push(Task::ResolveInterface(self));
        }
        Ok(())
    }

    pub(crate) fn finish(mut self, g: &mut Game) -> Result<()> {
        if matches!(self.terms.cost, InterfaceCost::TrashInstalled)
            && let Some(uid) = self.picked.pop()
            && g.rig.iter().any(|p| p.uid == uid)
        {
            g.queue.push(Task::ResolveInterface(Box::new(self)));
            return g.trash_as_cost(uid);
        }
        if self.pump {
            // A memory check can trash the breaker during its own payment.
            // The cost stands, but no boost follows a new installation.
            let window = match self.window {
                Some(window) => window,
                None => breakers::PaidWindow::capture(g)?,
            };
            let owner = breakers::BoostOwner::new(self.installation, self.incarnation, window);
            g.paid_boost(
                self.source,
                i16::from(self.terms.amount),
                None,
                Some(owner),
                false,
            )?;
            return Ok(());
        }
        if self.window.is_some_and(|window| !window.current(g))
            || self.ice.and_then(|ice| g.interaction_target(ice)).is_none()
            || g.interface_rows(self.source, self.terms.end_run_only)
                .next()
                .is_none()
        {
            return Ok(());
        }
        let limit = BreakLimit::Fixed(usize::from(self.terms.amount));
        let batch = self.batch.and_then(|b| b.paid_rows(g, limit));
        if self.terms.end_run_only {
            breakers::select_ending(g, self.source)?;
        } else {
            breakers::select(g, self.source, limit)?;
        }
        if let Some(batch) = batch {
            batch.finish(g)?;
        }
        Ok(())
    }
}

impl Purchase {
    pub(crate) fn fee(&self, g: &Game) -> i16 {
        g.interface_fee(self.terms, self.pump)
    }

    pub(crate) fn valid(&self, g: &Game) -> bool {
        let breaker = InstallationId {
            uid: self.source,
            incarnation: self.incarnation,
        };
        breaker
            .in_rig(g)
            .is_some_and(|p| p.faceup && p.handle == self.installation)
            && self.window.is_some()
            && match (&self.picked, self.terms.cost) {
                (Sacrifice::Installed(id), InterfaceCost::TrashInstalled) => id.in_rig(g).is_some(),
                (Sacrifice::Grip(cards), InterfaceCost::TrashGrip(n)) => {
                    cards.len() == usize::from(n)
                        && cards.iter().enumerate().all(|(i, uid)| {
                            !cards[..i].contains(uid) && g.runner.hand.iter().any(|p| p.uid == *uid)
                        })
                }
                _ => false,
            }
    }

    pub(crate) fn pay(self, g: &mut Game) -> Result<()> {
        if !self.valid(g) {
            return Err("Invalid interface cost");
        }
        let source = self.source;
        let fee = self.fee(g);
        // A committed cost stands even when its encounter has expired.
        let (effect, cards) = self.replace_cards(Vec::new());
        if effect.window.is_some_and(|window| window.current(g)) {
            Box::new(effect).enqueue(g)?;
        }
        // An installed sacrifice may supply the very last credit. Neither
        // its empty reaction nor the opponent can act mid-payment.
        let _ = g.begin_cost_group();
        pay::ability_pay(g, source, fee)?;
        match cards {
            Sacrifice::Installed(id) => g.trash_as_cost(id.uid),
            Sacrifice::Grip(cards) => g.trash_grip_cost(&cards),
        }
    }
}
