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
    /// The card can become public on movement. Preserve the audience of
    /// the access itself while the stolen agenda's instructions resolve.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(super) shared: bool,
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
}

fn leave(g: &Game, r: &Run, p: &Piece) -> AccessResult {
    let left = || AccessResult::Left(g.location_before_move(p.uid));
    if p.id.card().kind != Kind::Agenda {
        return left();
    }
    let q = g.steal_quote(p);
    if g.runner_trash_blocked(p) || g.cannot_steal(p, &q.taxes) {
        let rule = if let Some(source) = r.lock_source {
            Restriction::Run(source)
        } else if let Some(&(_, source)) = r.protected_prints.iter().find(|(id, _)| *id == p.id) {
            Restriction::Copies(source.print)
        } else {
            Restriction::Prohibited
        };
        return AccessResult::Blocked(vec![rule]);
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
    let mut sources = q.taxes.credit_sources;
    let mut amount = q.taxes.credits;
    for (id, tax) in g.steal_modifiers(p.advancement) {
        sources.push(id);
        amount = amount.saturating_add(tax);
    }
    if !sources.is_empty() {
        reasons.push(Restriction::Fee { sources, amount });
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

pub(super) fn remember(g: &mut Game, uid: Uid, choice: Choice, waived: bool) -> Result<()> {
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
        Choice::Leave => (leave(g, r, p), 0),
        Choice::Steal => (Stolen, if waived { 0 } else { g.steal_quote(p).fee }),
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
        shared: matches!(result, Stolen) && access_visible(g, Side::Corp),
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

pub(super) fn did_not_trash(g: &mut Game, uid: Uid) {
    if let Some(r) = &mut g.run
        && r.visited.last() == Some(&uid)
        && let Some(prior) = r.prior_access.as_deref_mut()
        && prior.index == r.index
        && matches!(prior.result, AccessResult::Trashed(_))
    {
        prior.result = AccessResult::Accessed;
    }
}
