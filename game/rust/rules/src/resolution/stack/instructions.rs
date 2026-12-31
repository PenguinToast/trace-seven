//! Active instructions lend out only the part a decision can change.
//! A return address refers to the exact instruction above its caller.
use super::{Game, Stack, Task};
use crate::{
    Effect, Result, Side, Uid, cards, corp, prevention, resolution::Boundary, run, runner, state,
};

impl Game {
    /// Install terms initially name the incoming card, which may still be in
    /// HQ during replacement and payment. Bind the granting instruction and
    /// any split rez allowance or same-server continuation at placement,
    /// before install reactions run.
    pub(crate) fn bind_install_followups(&mut self, uid: Uid, server: &str) -> Result<()> {
        use cards::Orders::{AfterInstall, DiscountedRez};
        let mut pending = Vec::new();
        let mut sequence = None;
        // An automatic destination inherits its triggering event. A picked
        // destination often arrives through a new prompt with no event.
        // Both instructions name the same incoming card explicitly.
        for (slot, task) in self.current_instructions() {
            if let Task::Apply { mut effect, .. } = *task
                && corp::install::bind_site(&mut effect, uid, server)?
            {
                sequence = Some((slot, effect));
                break;
            }
            match *task {
                Task::Apply {
                    source,
                    effect: effect @ Effect::Corp(cards::CorpEffect::Orders(order)),
                    ..
                } => {
                    match order {
                        DiscountedRez(_) if source == uid => {}
                        AfterInstall { target } if target == uid => {}
                        _ => break,
                    }
                    pending.push((slot, self.on_installation(source, uid, |_| effect)?));
                    if matches!(order, AfterInstall { .. }) {
                        break;
                    }
                }
                // A charge can have earned observers above the installer.
                Task::RunnerTriggers(_) | Task::Triggers { .. } => continue,
                _ => break,
            }
        }
        if let Some((slot, bound)) = sequence {
            let Some(Task::Apply { effect, .. }) = self.active_task_mut(slot) else {
                return Err("Missing same-server follow-up");
            };
            *effect = bound;
        }
        for (slot, bound) in pending {
            *self
                .active_task_mut(slot)
                .ok_or("Missing install follow-up")? = bound;
        }
        Ok(())
    }

    pub(crate) fn top_cost_mut(&mut self) -> Option<&mut crate::resolution::cost::CostObservers> {
        match self.active_top_mut()? {
            Task::CostObservers(group) => Some(group),
            _ => None,
        }
    }

    /// Only the current ability bill can consume this older outstanding
    /// sacrifice. Leave the frame and its original return scope in place.
    pub(crate) fn consume_interface_sacrifice(
        &mut self,
        source: Uid,
        target: crate::InstallationId,
    ) -> Result<()> {
        let Some(Task::ResolveInterface(payment)) = self.active_top_mut() else {
            return Err("Missing interface payment");
        };
        if payment.source != source || payment.outstanding_card()? != Some(target.uid) {
            return Err("Invalid interface payment");
        }
        payment.picked.clear();
        Ok(())
    }

    pub(crate) fn paid_rez_mut(&mut self, uid: Uid) -> Option<(&mut corp::RezPrice, &mut bool)> {
        match self.active_top_mut()? {
            Task::RevealPaid {
                source,
                quote,
                random_trash,
                ..
            } if *source == uid => Some((quote, random_trash)),
            _ => None,
        }
    }

    pub(crate) fn paid_activation_mut(
        &mut self,
        base: Boundary,
    ) -> Option<&mut run::PaidActivation> {
        match self.active_task_mut(base.depth())? {
            Task::PaidActivation(paid) => Some(paid),
            _ => None,
        }
    }

    pub(crate) fn break_plan_mut(&mut self) -> Option<&mut run::Batch> {
        let (slot, _) = self.planned_break()?;
        run::Batch::pending_mut(self.active_task_mut(slot)?)
    }

    pub(crate) fn protect_break_row(&mut self, id: run::RowId) -> Result<()> {
        let (slot, _, _) = self.pending_break().ok_or("No pending break")?;
        let Some(Task::ConfirmBreak { rows, .. }) = self.active_task_mut(slot) else {
            return Err("No pending break");
        };
        let i = rows
            .iter()
            .position(|&row| row == id)
            .ok_or("Not a pending break")?;
        rows.remove(i);
        Ok(())
    }

    pub(crate) fn net_interrupt_mut(&mut self) -> Option<&mut prevention::Pending> {
        let (slot, _) = prevention::interrupt::net(self)?;
        match self.active_task_mut(slot)? {
            Task::Prevent(hit) => Some(hit),
            _ => None,
        }
    }

    pub(crate) fn paid_damage_mut(&mut self) -> Option<&mut prevention::Pending> {
        match self.active_top_mut()? {
            Task::Prevent(hit) => Some(hit),
            _ => None,
        }
    }

    pub(crate) fn stop_interrupt_mut(&mut self) -> Option<&mut prevention::interrupt::Stop> {
        let (slot, _) = prevention::interrupt::stop(self)?;
        match self.active_task_mut(slot)? {
            Task::ForcedStop(stop) => Some(stop),
            _ => None,
        }
    }

    pub(crate) fn set_trace_base(&mut self, value: i16) -> Result<()> {
        let slot = crate::trace::before_trace(self)
            .ok_or("Missing pending trace")?
            .slot;
        let Some(Task::TraceBids { bid, .. }) = self.active_task_mut(slot) else {
            return Err("Missing pending trace");
        };
        bid.base = value;
        Ok(())
    }

    pub(crate) fn guarded_exposure_mut(
        &mut self,
        source: Uid,
    ) -> Option<&mut runner::ExposureAttempt> {
        let slot = self.exposure_guard(source)?;
        match self.active_task_mut(slot)? {
            Task::CompleteExposure(attempt) => Some(attempt),
            _ => None,
        }
    }

    pub(crate) fn rig_protection_mut(&mut self) -> Option<&mut runner::protect::Batch> {
        match self.active_top_mut()? {
            Task::ProtectRig(batch) => Some(batch),
            _ => None,
        }
    }

    pub(crate) fn pending_bad_publicity_mut(&mut self) -> Option<&mut u8> {
        match self.active_mut(|_, t| matches!(t, Task::GainBadPublicity(_)))? {
            Task::GainBadPublicity(n) => Some(n),
            _ => None,
        }
    }

    pub(crate) fn trash_destination_mut(&mut self) -> Option<&mut state::TrashDestination> {
        match self.active_top_mut()? {
            Task::TrashDestination(pending) => Some(pending),
            _ => None,
        }
    }

    pub(crate) fn set_grip_destination(
        &mut self,
        choice: crate::effects::HeapDestination,
    ) -> Result<()> {
        match self.active_top_mut() {
            Some(
                Task::DamageLosses { destination, .. } | Task::GripPayment { destination, .. },
            ) if *destination == crate::effects::HeapDestination::Pending => {
                *destination = choice;
                Ok(())
            }
            _ => Err("Missing pending grip loss"),
        }
    }

    pub(crate) fn replace_event_trash(&mut self, uid: Uid) -> Result<()> {
        let Some(Task::FinishPlay {
            owner: Side::Runner,
            source,
            remove_after,
        }) = self.active_top_mut()
        else {
            return Err("Missing event cleanup");
        };
        if *source != uid || remove_after.is_some() {
            return Err("Unexpected event cleanup");
        }
        *remove_after = Some(cards::Removal::ReplaceTrash);
        Ok(())
    }

    pub(crate) fn store_play_payment(
        &mut self,
        source: Uid,
        paid: cards::payment::Payment,
    ) -> Result<()> {
        let Some(Task::AnnouncePlay { card, payment, .. }) =
            self.active_mut(|_, task| matches!(task, Task::AnnouncePlay { .. }))
        else {
            return Err("Missing play for additional cost");
        };
        if card.uid != source || payment.is_some() {
            return Err("Unexpected additional payment");
        }
        *payment = Some(paid);
        Ok(())
    }

    pub(crate) fn decline_operations(&mut self, source: Uid) -> Result<Vec<u64>> {
        crate::corp_extra::orders::top::handles(self, source)?;
        let Some(Task::ContinueTop { handles, .. }) = self.active_top_mut() else {
            return Err("Missing operation choices");
        };
        Ok(std::mem::take(handles))
    }
}

impl Stack {
    // A terminal cancels unchosen grants at *every* depth. Preserve the
    // associated cleanups, unchosen cards and earned reactions.
    pub(crate) fn cancel_granted_operations(&mut self) {
        self.pending.retain(|frame| {
            !matches!(
                frame.task,
                Task::ContinueTop { .. }
                    | Task::Apply {
                        effect: Effect::Corp(cards::CorpEffect::Orders(
                            cards::Orders::PlayOperations { .. }
                        )),
                        ..
                    }
            )
        });
    }
}
