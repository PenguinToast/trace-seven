//! A breach retains only its last result. Keep the chosen quote and the
//! original reasons, even if a reaction changes the board before the next
//! decision. No current handle, executable offer or translated text is stored.
use super::*;
use crate::{Location, PrintId};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PriorAccess {
    pub id: PrintId,
    pub index: usize,
    pub result: AccessResult,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub paid: i16,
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
    /// A run-wide lock takes precedence over an agenda-only restriction.
    pub fn access_restriction(&self, p: &Piece) -> Restriction {
        let Some(r) = &self.run else {
            return Restriction::Prohibited;
        };
        if let Some(source) = r.lock_source {
            return Restriction::Run(source);
        }
        if r.locked
            && r.single_access
            && r.access == Some(p.uid)
            && p.id.card().kind == Kind::Agenda
            && let Some(source) = r.active_source(self)
            && definition(source.id)
                .is_some_and(|d| d.modifiers.contains(&Modifier::OtherRootAccess))
        {
            return Restriction::Access(source.id);
        }
        if let Some((_, source)) = r.protected_prints.iter().find(|(id, _)| *id == p.id) {
            return Restriction::Copies(source.print);
        }
        Restriction::Prohibited
    }
}

fn leave(g: &Game, p: &Piece) -> AccessResult {
    let left = || AccessResult::Left(g.location_before_move(p.uid));
    if p.id.card().kind != Kind::Agenda {
        return left();
    }
    let q = g.steal_quote(p);
    if g.runner_trash_blocked(p) || q.restricted {
        return AccessResult::Blocked(vec![g.access_restriction(p)]);
    }
    if q.payable(g) {
        return left();
    }
    let mut reasons = Vec::new();
    let grip = usize::from(q.taxes.grip);
    if grip > 0 {
        reasons.push(Restriction::Grip {
            sources: q.taxes.grip_prints(),
            count: q.taxes.grip,
            short: grip > g.runner.hand.len(),
        });
    }
    if !q.taxes.credit_sources.is_empty() {
        reasons.push(Restriction::Fee {
            sources: q.taxes.credit_sources.iter().map(|s| s.print).collect(),
            amount: q.taxes.credits,
        });
    }
    if q.fee > q.available {
        reasons.push(Restriction::Credits {
            fee: q.fee,
            available: q.available,
        });
    }
    if q.clicks > g.runner.clicks
        || q.missing_target
        || q.net > 0
            && (g.net_damage_cost_blocked() || grip + usize::from(q.net) > g.runner.hand.len())
    {
        reasons.push(Restriction::AdditionalCost);
    }
    AccessResult::Blocked(reasons)
}

/// Both waived and purchased steals pass their actual charge. Do not
/// requote the agenda for the log or disclose standalone accesses.
pub(super) fn stolen(g: &mut Game, agenda: crate::Source, paid: i16) {
    if let Some(run) = g
        .run
        .as_mut()
        .filter(|r| !r.single_access && r.access == Some(agenda.uid))
    {
        run.prior_access = Some(Box::new(PriorAccess {
            id: agenda.print,
            index: run.index,
            result: AccessResult::Stolen,
            paid,
        }));
    }
}

pub(super) fn remember(g: &mut Game, uid: Uid, choice: Choice) -> Result<()> {
    use AccessResult::*;
    // Set-aside and standalone accesses are not steps of the active breach.
    let Some(r) = g
        .run
        .as_ref()
        .filter(|r| !r.single_access && r.access == Some(uid))
    else {
        return Ok(());
    };
    let p = g.piece(uid).ok_or("Missing access target")?;
    let tool = |uid| g.piece(uid).map(|p| p.id).ok_or("Missing access tool");
    let (result, paid) = match choice {
        Choice::Leave => (leave(g, p), 0),
        Choice::HostAccess { uid, cost } => (Hosted(tool(uid)?), cost),
        Choice::Trash(cost) => (Trashed(None), cost),
        Choice::TrashWithStealth { uid, cost } => (Trashed(Some(tool(uid)?)), cost),
        Choice::TrashWithGrip { .. } if g.runner_trash_blocked(p) => (Accessed, 0),
        Choice::FreeTrash(uid)
        | Choice::TrashToDraw { uid, .. }
        | Choice::TrashWithVirus(uid)
        | Choice::TrashWithGrip { uid, .. } => (Trashed(Some(tool(uid)?)), 0),
        Choice::RemoveAccess { .. } => (Accessed, 0),
        _ => return Err("Unexpected access choice"),
    };
    let prior = PriorAccess {
        id: p.id,
        index: r.index,
        result,
        paid,
    };
    if g.activity.is_some() && choice == Choice::Leave && p.id.card().kind == Kind::Agenda {
        let restrictions = match &prior.result {
            Blocked(reasons) => reasons.clone(),
            _ => Vec::new(),
        };
        g.record_reminder(crate::Occurrence::StealDeclined {
            id: prior.id,
            restrictions,
            from: Some(g.location_before_move(uid)),
        });
    }
    current(g)?.prior_access = Some(Box::new(prior));
    Ok(())
}

pub(crate) fn did_not_trash(g: &mut Game, uid: Uid) {
    if let Some(r) = &mut g.run
        && r.visited.last().is_some_and(|&(last, _)| last == uid)
        && let Some(prior) = r.prior_access.as_deref_mut()
        && prior.index == r.index
        && matches!(prior.result, AccessResult::Trashed(_))
    {
        prior.result = AccessResult::Accessed;
    }
}
