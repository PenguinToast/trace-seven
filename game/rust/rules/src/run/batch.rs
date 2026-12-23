//! A selected break uses the same paid activations and subroutine choices
//! as manual play. Preserve remaining targets across a payment prompt.
use super::*;
use trace7_cards::ability::Encounter as Interaction;

const INVALID: &str = "Invalid subroutine selection";

fn distinct_rows<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<RowId>, D::Error> {
    let rows = Vec::<RowId>::deserialize(d)?;
    // IDs need not be monotonic. A restored purchase may never spend twice
    // on the same row, even if the encounter changed while paying.
    let mut unique = std::collections::HashSet::with_capacity(rows.len());
    if rows.iter().any(|id| !unique.insert(*id)) {
        return Err(serde::de::Error::custom("Duplicate pending break target"));
    }
    Ok(rows)
}

/// While paying pumps, keep the authorized activation count and the
/// subsequent break terms. A changed price must never buy a different break.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Pumps {
    remaining: i16,
    price: i16,
    per: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Batch {
    ice: Uid,
    source: Uid,
    activation: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pumps: Option<Pumps>,
    // Reverse activation order. Positions in the menu are valid only until
    // the next grant, replacement or reaction changes the encounter.
    #[serde(deserialize_with = "distinct_rows")]
    rows: Vec<RowId>,
    // The activation can add a pending instruction at this depth and
    // queue reactions above it. Only that instruction can own this plan.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    base: usize,
    // Each card can be declined for this plan independently.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    declined: Option<Vec<Uid>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResumeBreak(Batch);

impl ResumeBreak {
    pub(crate) fn resume(self, g: &mut Game) -> Result<()> {
        let mut batch = self.0;
        if g.phase != Phase::Run
            || g.side != Side::Runner
            || !batch.available(g)
            || !g.actions().contains(&batch.activation)
        {
            return Ok(());
        }
        batch.base = g.queue.len();
        apply(g, batch.activation.clone())?;
        batch.finish(g)
    }
}

fn has_reactions(g: &Game) -> bool {
    crate::runner::active(g).any(|p| g.matches_trigger(p, Event::PartialBreak))
        || g.attacked_root_observers(Event::OutsideSpent)
            .next()
            .is_some()
}

impl Game {
    fn planned_break(&self) -> Option<&[Uid]> {
        let ice = self.run.as_ref()?.ice?;
        self.queue.iter().rev().find_map(|task| match task {
            crate::effects::Task::ResumeBreak(plan) if plan.0.ice == ice => {
                plan.0.declined.as_deref()
            }
            _ => None,
        })
    }

    pub fn group_break_declines(&self) -> bool {
        self.automation().smart(Side::Runner) && self.planned_break().is_some()
    }

    pub(super) fn declined_extra_break(&self, source: Uid) -> bool {
        self.planned_break()
            .is_some_and(|group| group.contains(&source))
    }

    pub(crate) fn decline_extra_break(&mut self, source: Uid) {
        if !self.group_break_declines() {
            return;
        }
        let ice = self.run.as_ref().and_then(|r| r.ice);
        for task in self.queue.iter_mut().rev() {
            if let crate::effects::Task::ResumeBreak(plan) = task
                && Some(plan.0.ice) == ice
                && let Some(group) = &mut plan.0.declined
            {
                if !group.contains(&source) {
                    group.push(source);
                }
                break;
            }
        }
    }
}

fn activation(g: &Game, uid: Uid, cost: i16, count: u8) -> Result<Choice> {
    let p = g.piece(uid).ok_or(INVALID)?;
    Ok(if g.preferred_break(p).is_some() {
        Choice::Alternate { uid, cost }
    } else {
        Choice::Break { uid, cost, count }
    })
}

/// The one-row offer belongs to the answer being paid for. A funding
/// question or another interrupt ends the row shortcut; it cannot authorize
/// a later activation, even from the same card.
pub struct ExtraBreak {
    pub source: Uid,
    pub ice: Uid,
    pub price: i16,
    pub eligible: Vec<usize>,
}

impl Game {
    pub(crate) fn extra_break(&self, source: Uid, price: i16) -> Option<ExtraBreak> {
        let r = self.run.as_ref()?;
        let ice = r.ice?;
        if !self.piece(ice)?.rezzed
            || r.phase != Window::EncounterIce
            || !self.rig.iter().any(|p| p.uid == source && p.faceup)
            || self.suppressed(source)
            || crate::pay::ability(self, source) < price
        {
            return None;
        }
        let limits = self.break_limits(source);
        let eligible: Vec<_> = r
            .subs
            .iter()
            .enumerate()
            .filter_map(|(i, row)| limits.eligible(row).then_some(i))
            .collect();
        (!eligible.is_empty()).then_some(ExtraBreak {
            source,
            ice,
            price,
            eligible,
        })
    }

    pub(crate) fn breaks_by(&self, source: Uid) -> usize {
        self.run.as_ref().map_or(0, |r| {
            r.subs
                .iter()
                .filter(|row| row.broken && row.by == Some(source))
                .count()
        })
    }

    pub fn offered_break(&self) -> Option<ExtraBreak> {
        let prompt = self.prompt?;
        let crate::Effect::OfferExtraBreak(price) = prompt.effect else {
            return None;
        };
        self.extra_break(prompt.source, price)
    }
}

fn reacts(g: &Game, ice: Uid) -> bool {
    g.piece(ice).is_some_and(|p| {
        g.matches_trigger(p, Event::EachBreak) || g.matches_trigger(p, Event::EachPrintedBreak)
    })
}

/// A full break authorizes a sequence of ordinary activations. Each pump
/// and break has its own cost, funding decision, invocation and reactions.
pub(super) fn full_break(g: &mut Game, uid: Uid) -> Result<()> {
    let r = active(g)?;
    let ice = r.ice.ok_or(INVALID)?;
    let p = g.piece(uid).ok_or(INVALID)?;
    let action = if let Some((index, _)) = breakers::tool_activation(g, p) {
        Action::Ability { uid, index }
    } else {
        let b = g
            .preferred_break(p)
            .or_else(|| breaker(g, p.id))
            .ok_or(INVALID)?;
        let plan = break_plan(g, uid).ok_or(INVALID)?;
        Action::Encounter(if plan.times > 0 {
            Choice::Pump {
                uid,
                cost: b.pump_cost,
                amount: breakers::amount(g, b.pump),
            }
        } else {
            activation(g, uid, plan.price, plan.per)?
        })
    };
    let rows = r
        .subs
        .iter()
        .enumerate()
        .filter_map(|(i, s)| breakers::live(s).then_some(i))
        .collect();
    let batch = Batch::new(g, &action, &g.uid(ice), rows)?;
    apply(g, action)?;
    batch.finish(g)
}

impl Batch {
    pub(crate) fn new(g: &Game, action: &Action, target: &str, rows: Vec<usize>) -> Result<Self> {
        let run = active(g)?;
        let ice = run.ice.ok_or(INVALID)?;
        if *action == Action::Answer(true) && g.side == Side::Runner {
            let quote = g.offered_break().ok_or(INVALID)?;
            if g.uid(ice) != target || rows.len() != 1 || !quote.eligible.contains(&rows[0]) {
                return Err(INVALID);
            }
            return Ok(Self {
                ice,
                source: quote.source,
                activation: action.clone(),
                pumps: None,
                rows: vec![run.row_id(rows[0]).ok_or(INVALID)?],
                base: g.queue.len(),
                declined: None,
            });
        }
        if g.side != Side::Runner
            || g.phase != Phase::Run
            || run.phase != Window::EncounterIce
            || g.uid(ice) != target
            || rows.is_empty()
            || rows.windows(2).any(|pair| pair[0] >= pair[1])
            || rows
                .iter()
                .any(|&i| !run.subs.get(i).is_some_and(breakers::live))
        {
            return Err(INVALID);
        }
        let mut pumps = None;
        let (source, max) = match *action {
            Action::Encounter(Choice::Pump { uid, .. }) => {
                let plan = break_plan(g, uid).filter(|p| p.times > 0).ok_or(INVALID)?;
                pumps = Some(Pumps {
                    remaining: plan.times,
                    price: plan.price,
                    per: plan.per,
                });
                (uid, plan.max)
            }
            Action::Encounter(Choice::Break { uid, .. }) => {
                let p = g.piece(uid).ok_or(INVALID)?;
                if g.preferred_break(p).is_some() {
                    return Err(INVALID);
                }
                let plan = break_plan(g, uid).filter(|p| p.times == 0).ok_or(INVALID)?;
                if breaker(g, p.id).is_some_and(|b| b.fixed_batch)
                    && rows.len() != plan.max
                    && !rows.len().is_multiple_of(usize::from(plan.per))
                {
                    return Err(INVALID);
                }
                (uid, plan.max)
            }
            Action::Encounter(Choice::Alternate { uid, cost }) => {
                // Both primary and alternate may match a dual-subtype ice.
                // The alternate always buys a single row at its own price.
                let available = crate::pay::ability(g, uid);
                (
                    uid,
                    available
                        .checked_div(cost)
                        .map_or(usize::MAX, |n| n as usize),
                )
            }
            Action::Encounter(
                Choice::PerRow { uid, count, .. }
                | Choice::Granted {
                    uid,
                    grant: Grant::PerRow { count, .. },
                    ..
                },
            ) => {
                if rows.len() != usize::from(count) {
                    return Err(INVALID);
                }
                (uid, rows.len())
            }
            Action::Encounter(Choice::Granted {
                uid,
                from,
                grant: Grant::Break { cost, count },
            }) => {
                let p = g.piece(uid).ok_or(INVALID)?;
                let b = breaker(g, g.piece(from).ok_or(INVALID)?.id).ok_or(INVALID)?;
                let plan = breakers::Target::new(g, run)
                    .and_then(|target| target.plan(g, p, b, 0, crate::pay::ability(g, uid)))
                    .ok_or(INVALID)?;
                if (plan.price, plan.per) != (cost, count)
                    || rows.len() > usize::from(count)
                    || (b.fixed_batch
                        && rows.len() != plan.max
                        && !rows.len().is_multiple_of(usize::from(count)))
                {
                    return Err(INVALID);
                }
                (uid, plan.max)
            }
            Action::Encounter(
                Choice::Interface(uid)
                | Choice::Granted {
                    uid,
                    grant: Grant::Interface,
                    ..
                },
            ) => {
                let from = match *action {
                    Action::Encounter(Choice::Granted { from, .. }) => from,
                    _ => uid,
                };
                let printed = g.manual_interface(from, false).ok_or(INVALID)?;
                if !matches!(printed.cost, trace7_cards::ice::InterfaceCost::TrashGrip(_)) {
                    return Err(INVALID);
                }
                (uid, usize::from(printed.amount))
            }
            Action::Encounter(Choice::CreditBreak(cost)) => (
                ice,
                available(g)
                    .checked_div(cost)
                    .map_or(usize::MAX, |n| n as usize),
            ),
            // One grip card pays for one row. Never let a single selection
            // commit the Runner to a second, unspecified trash cost.
            Action::Encounter(Choice::GripBreak) => (ice, 1),
            Action::Encounter(Choice::ClickBreak(cost)) => (
                ice,
                usize::from(g.runner.clicks.checked_div(cost).ok_or(INVALID)?)
                    * usize::from(encounter::ice(g)?.1.break_count),
            ),
            Action::Ability { uid, index }
            | Action::Encounter(Choice::Granted {
                uid,
                grant: Grant::Ability(index),
                ..
            }) => {
                let from = match *action {
                    Action::Encounter(Choice::Granted { from, .. }) => from,
                    _ => uid,
                };
                let a = granted::ability(g, uid, from, index).ok_or(INVALID)?;
                let Some(
                    Interaction::BreakType { count, .. }
                    | Interaction::Break { count, .. }
                    | Interaction::Interface(count),
                ) = a.encounter()
                else {
                    return Err(INVALID);
                };
                let max = breakers::tool_plan(g, g.piece(uid).ok_or(INVALID)?, a)
                    .map_or(usize::from(count), |plan| plan.max);
                (uid, max)
            }
            _ => return Err(INVALID),
        };
        if rows.len() > max || !g.break_limits(source).permits(run, &rows) {
            return Err(INVALID);
        }
        let rows = rows
            .into_iter()
            .rev()
            .map(|i| run.row_id(i).ok_or(INVALID))
            .collect::<Result<_>>()?;
        Ok(Self {
            ice,
            source,
            activation: action.clone(),
            pumps,
            rows,
            base: g.queue.len(),
            declined: has_reactions(g).then(Vec::new),
        })
    }

    /// A completed cost stands if its reaction invalidates a later break.
    /// A removed target cannot authorize a new row or a smaller purchase.
    pub(crate) fn available(&self, g: &Game) -> bool {
        let Some(r) = g.run.as_ref() else {
            return false;
        };
        if self.rows.is_empty()
            || r.phase != Window::EncounterIce
            || r.ice != Some(self.ice)
            || r.redirecting.is_some()
            || !g.piece(self.ice).is_some_and(|p| p.rezzed)
        {
            return false;
        }
        let limits = g.break_limits(self.source);
        let mut printed = 0;
        self.rows.len() <= limits.total
            && self.rows.iter().all(|&id| {
                let Some(i) = r.row_index(id) else {
                    return false;
                };
                let row = &r.subs[i];
                printed += usize::from(!row.granted);
                breakers::live(row) && printed <= limits.printed
            })
    }

    // Recheck a suspended payment before debiting. A pump can remain a
    // legal standalone action even after the original plan becomes stale.
    pub(crate) fn validate(&self, g: &Game, action: &Action) -> Result<()> {
        if self.activation != *action || !self.available(g) {
            return Err(INVALID);
        }
        let r = active(g)?;
        let rows = self
            .rows
            .iter()
            .rev()
            .map(|&id| r.row_index(id).ok_or(INVALID))
            .collect::<Result<_>>()?;
        let current = Self::new(g, action, &g.uid(self.ice), rows)?;
        if self.source != current.source || self.pumps != current.pumps || self.base != current.base
        {
            return Err(INVALID);
        }
        Ok(())
    }

    pub(super) fn pending_grip_break(&self, g: &Game, ice: Uid) -> bool {
        self.activation == Action::Encounter(Choice::GripBreak)
            && self.ice == ice
            && self.source == ice
            && self.rows.len() == 1
            && self.pumps.is_none()
            && self.base.checked_add(1) == Some(g.queue.len())
            && self.available(g)
    }

    pub(super) fn resume_paid(self, g: &mut Game) -> Result<()> {
        // The paid boost stands even if a payment reaction changed
        // eligibility or the cost of the next activation.
        if let Some(pumps) = &self.pumps
            && break_plan(g, self.source).is_none_or(|live| {
                live.price != pumps.price || live.per != pumps.per || live.max < self.rows.len()
            })
        {
            return Ok(());
        }
        self.finish(g)
    }

    pub(crate) fn finish(mut self, g: &mut Game) -> Result<()> {
        if self.activation == Action::Answer(true) && (g.funding.is_some() || g.phase != Phase::Run)
        {
            return Ok(());
        }
        loop {
            if let Some(crate::runner::Pending::InterfaceCost(payment)) = &mut g.runner_pending {
                payment.batch = Some(self);
                return Ok(());
            }
            if let Some(crate::runner::Pending::SpendVirus(payment)) = &mut g.runner_pending {
                payment.batch = Some(self);
                return Ok(());
            }
            if let Some(funding) = &mut g.funding {
                funding.batch = Some(self);
                return Ok(());
            }
            if let Some(crate::effects::Task::PaidActivation(paid)) =
                g.queue.iter_mut().nth(self.base)
                && paid.source == self.source
                && paid.plan.is_none()
            {
                paid.plan = Some(self);
                return Ok(());
            }
            let r = active(g)?;
            if r.ice != Some(self.ice) || g.side != Side::Runner {
                return Err(INVALID);
            }
            if let Some(pumps) = &mut self.pumps {
                let plan = break_plan(g, self.source).ok_or(INVALID)?;
                if plan.times >= pumps.remaining
                    || plan.price != pumps.price
                    || plan.per != pumps.per
                    || self.rows.len() > plan.max
                {
                    return Err(INVALID);
                }
                if plan.times > 0 {
                    pumps.remaining = plan.times;
                } else {
                    // Never fall through to FullBreak, even when all rows
                    // are affordable. Only the selected indices are signed.
                    self.activation =
                        Action::Encounter(activation(g, self.source, pumps.price, pumps.per)?);
                    self.pumps = None;
                }
            } else if r.phase == Window::Break {
                while active(g)?.phase == Window::Break {
                    let choice = match self.rows.pop() {
                        Some(id) => Choice::Sub(active(g)?.row_index(id).ok_or(INVALID)?),
                        None => Choice::Done,
                    };
                    apply(g, Action::Encounter(choice))?;
                }
                // A mandatory final row is applied without a second prompt.
                let run = active(g)?;
                if self
                    .rows
                    .last()
                    .and_then(|&id| run.row_index(id))
                    .is_some_and(|i| run.subs[i].broken && run.subs[i].by == Some(self.source))
                {
                    self.rows.pop();
                }
            } else {
                // A lone remaining row is broken automatically.
                let i = r
                    .row_index(self.rows.pop().ok_or(INVALID)?)
                    .ok_or(INVALID)?;
                if !r
                    .subs
                    .get(i)
                    .is_some_and(|s| s.broken && s.by == Some(self.source))
                {
                    return Err(INVALID);
                }
            }
            // A payment can trigger a decision before the next pump,
            // even if no row has been selected yet. Preserve the remaining
            // plan below the reaction just as for an extra break.
            if self.declined.is_some() && (self.pumps.is_none() || g.queue.len() > self.base) {
                let depth = self.base.min(g.queue.len());
                g.queue.insert(
                    depth,
                    crate::effects::Task::ResumeBreak(Box::new(ResumeBreak(self))),
                );
                return Ok(());
            }
            if self.rows.is_empty() {
                return Ok(());
            }
            if reacts(g, self.ice) {
                g.settle()?;
                // A paid activation stands even if its consequence makes
                // the next one impossible. Do not charge the stale quote.
                if !self.available(g) || !g.actions().contains(&self.activation) {
                    return Ok(());
                }
            } else if !self.available(g) || !g.actions().contains(&self.activation) {
                return Err(INVALID);
            }
            apply(g, self.activation.clone())?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        test_support::{install, restore, table},
        view,
    };

    fn encounter(ice: &str, device: &str) -> (Game, String, Uid) {
        let mut g = table();
        let ice = install(&mut g, ice);
        let uid = install(&mut g, device);
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            if active(&g).unwrap().phase == Window::EncounterIce {
                let target = g.uid(ice);
                return (g, target, uid);
            }
            g.apply(Action::Continue).unwrap();
        }
        panic!("No encounter");
    }

    fn pump_action(g: &Game) -> Action {
        g.actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
            .unwrap()
    }

    #[test]
    fn grip_cost_tracks_a_selected_row_through_an_interrupted_trash() {
        let (mut g, ice, _) = encounter("reboot_thicket", "stick_and_poke");
        assert!(active(&g).unwrap().subs[0].granted);
        g.runner.hand[0].id = crate::id("steelskin_scarring").unwrap();
        let cost = g.runner.hand[0].uid;
        let pay = Action::Select(cost);
        let activate = Action::Encounter(Choice::GripBreak);
        for index in [0, 1] {
            let mut branch = g.clone();
            let target = active(&branch).unwrap().row_id(index).unwrap();
            branch
                .apply_break(activate.clone(), &ice, vec![index])
                .unwrap();
            let mut pending = restore(&branch);
            if index == 0 {
                // Losing a grant before payment invalidates the quote. It
                // must not become a purchase of the first printed row.
                let mut stale = pending.clone();
                current(&mut stale).unwrap().grants.clear();
                encounter::refresh_rows(&mut stale).unwrap();
                assert!(stale.bind("production-rules", ["starter"; 2]).is_err());
                assert!(stale.apply(pay.clone()).is_err());
                assert!(stale.runner.hand.iter().any(|p| p.uid == cost));
            }
            pending.apply(pay.clone()).unwrap();
            assert!(active(&pending).unwrap().subs.iter().all(breakers::live));
            let mut paid = restore(&pending);
            // The cost now stands. Drop the grant while the trash
            // reaction waits and move the surviving printed rows up.
            current(&mut paid).unwrap().grants.clear();
            encounter::refresh_rows(&mut paid).unwrap();
            paid.apply(Action::Runner(crate::runner::Choice::Confirm(false)))
                .unwrap();
            assert_eq!(
                paid.runner.discard.iter().filter(|p| p.uid == cost).count(),
                1
            );
            let run = active(&paid).unwrap();
            assert_eq!(run.subs.len(), 2);
            assert_eq!(run.row_index(target), (index == 1).then_some(0));
            for row in &run.subs {
                assert_eq!(row.broken, row.id == target);
            }
        }
    }

    #[test]
    fn resumed_clicks_follow_the_two_selected_rows_when_a_prefix_appears() {
        let (mut g, target, _) = encounter("eli_1_0", "e3_feedback_implants");
        let first = active(&g).unwrap().row_id(0).unwrap();
        let second = active(&g).unwrap().row_id(1).unwrap();
        assert_ne!(first, second);
        let clicks = g.runner.clicks;
        g.manual_windows[Side::Runner as usize] = false;
        g.apply_break(
            Action::Encounter(Choice::ClickBreak(1)),
            &target,
            vec![0, 1],
        )
        .unwrap();
        assert!(g.offered_break().is_some());
        assert_eq!(g.runner.clicks, clicks - 1);
        install(&mut g, "warden_fatuma");
        encounter::refresh_rows(&mut g).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(g.runner.clicks, clicks - 2);
        let r = active(&g).unwrap();
        assert_eq!(r.row_index(first), Some(1));
        assert_eq!(r.row_index(second), Some(2));
        assert!(!r.subs[0].broken);
        assert!(r.subs[1].broken && r.subs[2].broken);
    }

    #[test]
    fn funding_does_not_purchase_a_recreated_grant_in_the_same_position() {
        let (mut g, target, _) = encounter("eli_1_0", "corroder");
        let warden = install(&mut g, "warden_fatuma");
        encounter::refresh_rows(&mut g).unwrap();
        let row = active(&g).unwrap().row_id(0).unwrap();
        for _ in 0..2 {
            g.apply(pump_action(&g)).unwrap();
        }
        current(&mut g).unwrap().credits = 1;
        g.manual_funding[Side::Runner as usize] = true;
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Break { .. })))
            .unwrap();
        g.apply_break(action, &target, vec![0]).unwrap();
        let mut g = restore(&g);
        assert!(g.actions().contains(&Action::Funding(1)));
        g.derez(warden).unwrap();
        encounter::refresh_rows(&mut g).unwrap();
        g.activate(warden, 0).unwrap();
        encounter::refresh_rows(&mut g).unwrap();
        assert_eq!(active(&g).unwrap().row_index(row), None);
        assert!(active(&g).unwrap().subs[0].granted);
        // A frozen board is still displayable, but live resumption must
        // reject the grant change before offering this split again.
        let saved = serde_json::to_vec(&g).unwrap();
        let mut stale: Game = serde_json::from_slice(&saved).unwrap();
        let formats = [g.formats[0].as_str(), g.formats[1].as_str()];
        stale.bind_recording("production-rules", formats).unwrap();
        assert!(stale.bind("production-rules", formats).is_err());
        assert_eq!(serde_json::to_vec(&stale).unwrap(), saved);
        let credits = g.runner.credits;
        assert!(g.apply(Action::Funding(1)).is_err());
        assert_eq!(serde_json::to_vec(&g).unwrap(), saved);
        assert_eq!(g.runner.credits, credits);
        let r = active(&g).unwrap();
        assert_eq!(r.credits, 1);
        assert!(r.subs.iter().all(super::breakers::live));
    }

    #[test]
    fn counter_tools_charge_once_per_batch_and_reject_a_stale_full_break() {
        let (mut g, ice, uid) = encounter("pharos", "endurance");
        g.piece_mut(uid).unwrap().power = 4;
        let full = Action::Encounter(Choice::FullBreak {
            uid,
            cost: 0,
            boost: 0,
        });
        let manual = Action::Ability { uid, index: 0 };
        assert!(g.actions().contains(&full));
        assert_eq!(
            view::action(&g, &full)["breakCounter"],
            serde_json::json!({"type":"power","count":4})
        );
        assert_eq!(view::action(&g, &manual)["breakQuote"]["max"], 3);
        let mut poorer = restore(&g);
        poorer.piece_mut(uid).unwrap().power = 3;
        assert!(!poorer.actions().contains(&full));
        assert!(poorer.apply(full.clone()).is_err());
        assert!(
            poorer
                .apply_break(manual.clone(), &ice, vec![0, 1, 2])
                .is_err()
        );
        assert_eq!(poorer.piece(uid).unwrap().power, 3);
        poorer.apply_break(manual, &ice, vec![0, 2]).unwrap();
        assert_eq!(poorer.piece(uid).unwrap().power, 1);
        assert!(!active(&poorer).unwrap().subs[1].broken);
        g.apply(full).unwrap();
        assert_eq!(g.piece(uid).unwrap().power, 0);
        assert!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .all(|s| s.broken && s.by == Some(uid))
        );
    }

    #[test]
    fn quoted_boosts_buy_only_the_selected_row_even_when_a_full_break_is_available() {
        for (breaker, boost, price) in [("cleaver", 8, 1), ("battering_ram", 4, 2)] {
            let (mut g, ice, uid) = encounter("hadrians_wall", breaker);
            let pump = pump_action(&g);
            let before = g.runner.credits;
            let quote = view::action(&g, &pump);
            assert_eq!(
                quote["breakQuote"],
                serde_json::json!({
                    "ice": ice, "eligible":[0,1], "boost":boost, "price":price, "per":2, "max":2
                })
            );
            assert!(quote["fullBreakActivation"].is_null());
            let full = g
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
                .unwrap();
            assert!(g.apply_break(full, &ice, vec![1]).is_err());
            g.apply_break(pump.clone(), &ice, vec![1]).unwrap();
            let mut g = restore(&g);
            assert_eq!(g.runner.credits, before - boost - price);
            assert!(view::action(&g, &pump)["breakQuote"].is_null());
            assert!(g.apply_break(pump, &ice, vec![0]).is_err());
            let r = active(&g).unwrap();
            assert_eq!(r.subs[1].by, Some(uid));
            assert!(!r.subs[0].broken);
            assert_eq!(strength(&g, uid), strength(&g, r.ice.unwrap()));
        }
    }

    #[test]
    fn a_legal_standalone_boost_cannot_start_an_unaffordable_or_incompatible_plan() {
        let (mut g, ice, _) = encounter("pharos", "cleaver");
        let pump = pump_action(&g);
        g.runner.credits = 4;
        assert!(g.actions().contains(&pump));
        assert!(view::action(&g, &pump)["breakQuote"].is_null());
        assert!(g.apply_break(pump.clone(), &ice, vec![1]).is_err());
        g.runner.credits = 5;
        assert_eq!(view::action(&g, &pump)["breakQuote"]["max"], 2);
        assert!(
            !g.actions()
                .iter()
                .any(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
        );
        assert!(g.apply_break(pump.clone(), &ice, vec![0, 1, 2]).is_err());
        assert_eq!(g.runner.credits, 5);
        g.apply_break(pump, &ice, vec![1, 2]).unwrap();
        assert_eq!(g.runner.credits, 0);
        assert_eq!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, true]
        );

        let (mut g, ice, _) = encounter("hadrians_wall", "echelon");
        let pump = pump_action(&g);
        assert!(view::action(&g, &pump)["breakQuote"].is_null());
        assert!(g.apply_break(pump, &ice, vec![1]).is_err());
    }

    #[test]
    fn full_break_resumes_each_activation_without_prepaying_the_remainder() {
        let (mut g, _, uid) = encounter("pharos", "cleaver");
        g.runner.credits = 6;
        current(&mut g).unwrap().credits = 2;
        g.manual_funding[Side::Runner as usize] = true;
        let full = g.actions().into_iter().find(|a|
            matches!(a, Action::Encounter(Choice::FullBreak { uid: source, cost: 6, .. }) if *source == uid)
        ).unwrap();
        g.apply(full).unwrap();
        // Two pumps, then two activations breaking two rows and one row.
        // Keep both accounts available until the last payment.
        for (price, paid, power, broken, part) in [
            (2, 0, 3, 0, 1),
            (2, 2, 4, 0, 0),
            (1, 4, 5, 0, 0),
            (1, 5, 5, 2, 1),
        ] {
            g = restore(&g);
            assert_eq!(g.funding.as_ref().unwrap().cost, price);
            assert_eq!(g.runner.credits + active(&g).unwrap().credits, 8 - paid);
            assert_eq!(strength(&g, uid), Some(power));
            assert_eq!(
                active(&g).unwrap().subs.iter().filter(|s| s.broken).count(),
                broken
            );
            g.apply(Action::Funding(part)).unwrap();
        }
        assert!(g.funding.is_none());
        assert_eq!(g.runner.credits, 2);
        assert_eq!(active(&g).unwrap().credits, 0);
        assert!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .all(|s| s.broken && s.by == Some(uid))
        );
    }

    #[test]
    fn selective_pumps_and_break_each_resume_their_own_payment() {
        let (mut g, ice, uid) = encounter("pharos", "cleaver");
        let pump = pump_action(&g);
        g.runner.credits = 4;
        current(&mut g).unwrap().credits = 2;
        g.manual_funding[Side::Runner as usize] = true;
        g.apply_break(pump, &ice, vec![1]).unwrap();
        for (cost, part, power) in [(2, 1, 3), (2, 0, 4), (1, 1, 5)] {
            g = restore(&g);
            assert_eq!(g.funding.as_ref().unwrap().cost, cost);
            assert_eq!(strength(&g, uid), Some(power));
            assert!(active(&g).unwrap().subs.iter().all(|s| !s.broken));

            let mut stale = g.clone();
            current(&mut stale).unwrap().subs[1].fired = true;
            assert!(stale.apply(Action::Funding(part)).is_err());
            assert_eq!(stale.runner.credits, g.runner.credits);
            assert_eq!(active(&stale).unwrap().credits, active(&g).unwrap().credits);
            g.apply(Action::Funding(part)).unwrap();
        }
        assert!(g.funding.is_none());
        assert_eq!(g.runner.credits, 1);
        assert_eq!(active(&g).unwrap().credits, 0);
        assert_eq!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, false]
        );
    }

    #[test]
    fn manual_splits_resume_only_the_signed_rows_and_charge_once_per_activation() {
        let (mut g, target, _) = encounter("bran_1_0", "cleaver");
        loop {
            let menu = g.actions();
            if menu
                .iter()
                .any(|a| matches!(a, Action::Encounter(Choice::Break { .. })))
            {
                break;
            }
            let pump = pump_action(&g);
            g.apply(pump).unwrap();
        }
        g.runner.credits = 4;
        current(&mut g).unwrap().credits = 2;
        g.manual_funding[Side::Runner as usize] = true;
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Break { .. })))
            .unwrap();
        let before = g.generation;
        assert!(g.apply_break(action.clone(), "other", vec![0]).is_err());
        for bad in [vec![], vec![1, 0], vec![1, 1], vec![3]] {
            assert!(g.apply_break(action.clone(), &target, bad).is_err());
            assert_eq!(g.generation, before);
            assert_eq!(g.runner.credits, 4);
        }
        let mut partial = g.clone();
        partial
            .apply_break(action.clone(), &target, vec![1])
            .unwrap();
        partial.apply(Action::Funding(1)).unwrap();
        assert_eq!(active(&partial).unwrap().phase, Window::EncounterIce);
        assert_eq!(
            active(&partial)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, false]
        );
        assert!(
            partial
                .apply_break(action.clone(), &target, vec![1])
                .is_err()
        );

        g.apply_break(action, &target, vec![0, 1, 2]).unwrap();
        assert!(active(&g).unwrap().subs.iter().all(|s| !s.broken));
        let mut g = restore(&g);
        g.apply(Action::Funding(0)).unwrap();
        assert!(g.funding.is_some());
        assert_eq!(g.runner.credits, 3);
        let mut g = restore(&g);
        g.apply(Action::Funding(1)).unwrap();
        assert!(g.funding.is_none());
        assert!(active(&g).unwrap().subs.iter().all(|s| s.broken));
        assert_eq!(g.runner.credits, 3);
        assert_eq!(active(&g).unwrap().credits, 1);
    }

    #[test]
    fn hq_limit_applies_to_the_offer_and_counter_payment() {
        let (mut g, target, uid) = encounter("afshar", "endurance");
        g.piece_mut(uid).unwrap().power = 3;
        let action = Action::Ability { uid, index: 0 };
        assert_eq!(view::action(&g, &action)["breakQuote"]["max"], 1);
        assert!(g.apply_break(action.clone(), &target, vec![0, 1]).is_err());
        assert_eq!(g.piece(uid).unwrap().power, 3);
        g.apply_break(action, &target, vec![1]).unwrap();
        assert_eq!(g.piece(uid).unwrap().power, 1);
        assert!(active(&g).unwrap().subs[1].broken);
        assert!(!active(&g).unwrap().subs[0].broken);
    }

    #[test]
    fn click_break_cannot_overdraw() {
        let (mut g, target, _) = encounter("bran_1_0", "endurance");
        let action = Action::Encounter(Choice::ClickBreak(1));
        g.runner.clicks = 2;
        assert!(
            g.apply_break(action.clone(), &target, vec![0, 1, 2])
                .is_err()
        );
        g.apply_break(action, &target, vec![0, 2]).unwrap();
        assert_eq!(g.runner.clicks, 0);
        assert_eq!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [true, false, true]
        );
    }
}
