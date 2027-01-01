//! A breach owns the charge for its open access. Payment can suspend, the
//! destination can change, and the effect can fail. Finalize a receipt only
//! at the actual outcome. Never look up an earlier command or translated text.
use super::*;
use crate::{Location, PrintId};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PriorAccess {
    pub id: PrintId,
    pub index: usize,
    pub result: AccessResult,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub paid: i16,
    /// Removal is an untrashed access to older readers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_by: Option<PrintId>,
    /// Earlier saves carry only the generic AdditionalCost marker.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unpaid: Vec<UnpaidStealCost>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum AccessResult {
    Left(Location),
    Blocked(Vec<Restriction>),
    Stolen,
    Hosted(PrintId),
    Trashed(Option<PrintId>),
    Accessed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Restriction {
    Run(PrintId),
    Copies(PrintId),
    Prohibited,
    AdditionalCost,
    Grip {
        sources: Vec<PrintId>,
        count: u8,
        short: bool,
    },
    Fee {
        sources: Vec<PrintId>,
        amount: i16,
    },
    Credits {
        fee: i16,
        available: i16,
    },
    // Standalone accesses have no retained prior step.
    Access(PrintId),
}

impl Game {
    /// Explain a prohibition already established for the accessed copy.
    // An instruction can protect the accessed agenda against both
    // operations. An agenda's own steal prohibition still allows trashing.
    pub(crate) fn protected_on_access(&self, p: &Piece) -> Option<PrintId> {
        let r = self.run.as_ref()?;
        if !r.breach.prevent_steal
            || !r.breach.single_access
            || r.breach.access != Some(p.uid)
            || p.id.card().kind != Kind::Agenda
        {
            return None;
        }
        let id = r.instruction_source(self)?.id;
        definition(id)?
            .modifiers
            .contains(&Modifier::OtherRootAccess)
            .then_some(id)
    }

    /// A run-wide lock takes precedence over an agenda-only restriction.
    pub fn access_restriction(&self, p: &Piece) -> Restriction {
        let Some(r) = &self.run else {
            return Restriction::Prohibited;
        };
        if let Some(source) = r.run_effects().lock_source {
            return Restriction::Run(source);
        }
        if let Some(source) = self.protected_on_access(p) {
            return Restriction::Access(source);
        }
        if let Some((_, source)) = r.copy_protections().find(|(id, _)| *id == p.id) {
            return Restriction::Copies(source.print);
        }
        Restriction::Prohibited
    }
}

impl PriorAccess {
    fn new(id: PrintId, index: usize, paid: i16) -> Self {
        Self {
            id,
            index,
            result: AccessResult::Accessed,
            paid,
            removed_by: None,
            unpaid: Vec::new(),
        }
    }

    fn leave(&mut self, g: &Game, p: &Piece) {
        self.result = AccessResult::Left(g.location_before_move(p.uid));
        if p.id.card().kind != Kind::Agenda {
            return;
        }
        let q = g.steal_quote(p);
        let Some(block) = q.block else { return };
        let mut reasons = Vec::new();
        match block {
            StealBlock::Prohibited(rule) => reasons.push(rule),
            StealBlock::Cost {
                credits,
                grip,
                unpaid,
            } => {
                // Include visible contributors alongside the actual shortfall.
                if q.due.taxes.grip > 0 {
                    reasons.push(Restriction::Grip {
                        sources: q.due.taxes.grip_prints(),
                        count: q.due.taxes.grip,
                        short: grip,
                    });
                }
                let sources = q.due.taxes.credit_prints();
                if !sources.is_empty() {
                    reasons.push(Restriction::Fee {
                        sources,
                        amount: q.due.taxes.credits,
                    });
                }
                if credits {
                    reasons.push(Restriction::Credits {
                        fee: q.due.fee(),
                        available: q.available,
                    });
                }
                if !unpaid.is_empty() {
                    reasons.push(Restriction::AdditionalCost);
                    self.unpaid = unpaid;
                }
            }
        }
        self.result = AccessResult::Blocked(reasons);
    }
}

/// Captured during execution after manual funding has returned to the
/// accepted choice. The named tool may itself leave play as a cost.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Pending {
    uid: Uid,
    id: PrintId,
    index: usize,
    tool: Option<PrintId>,
    paid: i16,
}

fn owner(g: &Game, uid: Uid) -> Option<&Run> {
    g.run.as_ref().filter(|r| {
        !r.breach.single_access
            && r.breach.access == Some(uid)
            && g.runner_state
                .aside
                .as_ref()
                .is_none_or(|a| a.current != Some(uid))
    })
}

pub(in crate::run) fn begin(g: &mut Game, target: crate::Source, tool: Option<PrintId>, paid: i16) {
    let Some(r) = owner(g, target.uid) else {
        return;
    };
    let pending = Pending {
        uid: target.uid,
        id: target.print,
        index: r.breach.index,
        tool,
        paid,
    };
    if let Some(breach) = g.run.as_mut().and_then(|r| r.breach.active.as_mut()) {
        breach.pending = Some(pending);
    }
}

pub(super) fn remember(g: &mut Game, uid: Uid, choice: &AccessDecision) -> Result<()> {
    let Some(r) = owner(g, uid) else {
        return Ok(());
    };
    let p = g.piece(uid).ok_or("Missing access target")?;
    if !matches!(choice, AccessDecision::Leave) {
        let tool = choice
            .source()
            .map(|id| g.piece(id).map(|p| p.id).ok_or("Missing access tool"))
            .transpose()?;
        begin(g, p.into(), tool, choice.credits().unwrap_or(0));
        return Ok(());
    }

    let mut prior = PriorAccess::new(p.id, r.breach.index, 0);
    prior.leave(g, p);
    if g.activity.is_some() && p.id.card().kind == Kind::Agenda {
        let restrictions = match &prior.result {
            AccessResult::Blocked(reasons) => reasons.clone(),
            _ => Vec::new(),
        };
        g.record_reminder(crate::Occurrence::StealDeclined {
            id: prior.id,
            restrictions,
            unpaid: prior.unpaid.clone(),
            from: Some(g.location_before_move(uid)),
        });
    }
    current(g)?.breach.prior_access = Some(Box::new(prior));
    Ok(())
}

/// The destination can be chosen after the access closes. The same
/// physical copy accessed again in a later slot is a different charge.
/// Older saves recorded a provisional result instead. Leave it intact
/// on success and correct averted moves on that path.
pub(super) fn settle(g: &mut Game, uid: Uid) -> Option<(&mut PriorAccess, Option<PrintId>)> {
    let r = g.run.as_mut()?;
    let pending = &mut r.breach.active.as_mut()?.pending;
    if !pending
        .as_ref()
        .is_some_and(|p| p.uid == uid && p.index == r.breach.index)
    {
        return None;
    }
    let p = pending.take()?;
    let receipt = r
        .breach
        .prior_access
        .insert(Box::new(PriorAccess::new(p.id, p.index, p.paid)));
    Some((receipt, p.tool))
}

pub(in crate::run) fn hosted(g: &mut Game, uid: Uid) {
    if let Some((prior, Some(tool))) = settle(g, uid) {
        prior.result = AccessResult::Hosted(tool);
    }
}

pub(crate) fn trashed(g: &mut Game, uid: Uid) {
    if let Some((prior, tool)) = settle(g, uid) {
        prior.result = AccessResult::Trashed(tool);
    }
}

pub(crate) fn averted(g: &mut Game, uid: Uid) {
    if settle(g, uid).is_none()
        && let Some(r) = &mut g.run
        && r.breach
            .visited
            .last()
            .is_some_and(|&(last, _)| last == uid)
        && let Some(prior) = r.breach.prior_access.as_deref_mut()
        && prior.index == r.breach.index
        && matches!(
            prior.result,
            AccessResult::Trashed(_) | AccessResult::Hosted(_) | AccessResult::Stolen
        )
    {
        prior.result = AccessResult::Accessed;
    }
}
