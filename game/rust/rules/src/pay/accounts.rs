//! An account is identified by its physical card, never its position in
//! the rig. The two public accounts bracket the eligible installed cards.
use super::*;
use crate::{Kind, Piece, PrintId};
use trace7_cards::Modifier::*;
use trace7_cards::bonuses::Spend;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum Purpose {
    Ordinary,
    RemoveTag,
    Trash,
    Ability(Uid),
    Stealth(Uid),
    Install(PrintId),
    PlayEvent,
    Trace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum Source {
    Run,
    Card(Uid),
    Pool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct Account {
    pub source: Source,
    pub total: i16,
    pub recurring: bool,
    pub upkeep: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub companion: bool,
    pub empty: bool,
    pub stealth: bool,
}

impl Account {
    fn new(source: Source, total: i16) -> Self {
        Self {
            source,
            total,
            recurring: false,
            upkeep: false,
            companion: false,
            empty: false,
            stealth: false,
        }
    }
    pub fn name(self, g: &Game) -> String {
        match self.source {
            Source::Run => "run".into(),
            Source::Pool => "pool".into(),
            Source::Card(uid) => g.uid(uid),
        }
    }
    pub(super) fn card(
        p: &Piece,
        purpose: Purpose,
        target: Option<PrintId>,
        server: Option<&str>,
    ) -> Option<Self> {
        if !p.faceup || p.credits <= 0 {
            return None;
        }
        let mut a = Self::new(Source::Card(p.uid), p.credits);
        a.stealth = p.id.card().has_subtype("stealth");
        a.companion = p.id.card().has_subtype("companion");
        if matches!(purpose, Purpose::Stealth(_)) && !a.stealth {
            return None;
        }
        let definition = definition(p.id)?;
        if let Some(recurring) = definition.bonuses.recurring {
            let spend = match purpose {
                Purpose::Trash => target.map_or(Spend::Ordinary, Spend::Trash),
                Purpose::Trace => Spend::Trace,
                Purpose::RemoveTag => Spend::RemoveTag,
                Purpose::PlayEvent => Spend::PlayEvent,
                Purpose::Install(id) => Spend::Install(id),
                Purpose::Ability(_) | Purpose::Stealth(_) => Spend::Ability(target?),
                Purpose::Ordinary => Spend::Ordinary,
            };
            if (recurring.accepts)(spend)
                || server.is_some_and(|site| {
                    (recurring.accepts)(Spend::Run {
                        central: crate::run::central(site),
                        hq: site == "hq",
                    })
                })
            {
                a.recurring = true;
                return Some(a);
            }
            return None;
        }
        let kind = target.map(|id| id.card().kind);
        for modifier in definition.modifiers {
            match modifier {
                TrashCredits(_) if purpose == Purpose::Trash => a.recurring = true,
                AbilityCredits(_) if matches!(kind, Some(Kind::Program | Kind::Hardware)) => {
                    a.recurring = true
                }
                CompanionCredits {
                    ability, run_only, ..
                } if kind == Some(*ability) && (!run_only || server.is_some()) => a.upkeep = true,
                RunCredits if server.is_some() => a.empty = true,
                _ => continue,
            }
            return Some(a);
        }
        None
    }

    // Pending splits already store a boolean. Derive the current threshold
    // from the card, including when a saved payment is reopened.
    fn excess(self, g: &Game) -> i16 {
        let Source::Card(uid) = self.source else {
            return 0;
        };
        if !self.upkeep {
            return 0;
        }
        g.piece(uid)
            .and_then(|p| definition(p.id))
            .and_then(|d| {
                d.modifiers.iter().find_map(|m| match *m {
                    CompanionCredits { upkeep, .. } if upkeep > 0 => Some(upkeep),
                    _ => None,
                })
            })
            .map_or(0, |threshold| (self.total - (threshold - 1)).max(0))
    }
}

pub(super) fn blocked(g: &Game) -> bool {
    // A nested prevention choice still resolves the same fired row. Check
    // its window, independently of the actor's current prompt.
    let Some(r) = g.run.as_ref() else {
        return false;
    };
    if r.no_spend {
        return true;
    }
    matches!(r.phase, crate::run::Window::Fire | crate::run::Window::IceToll)
        && r.ice
        .and_then(|id| g.piece(id))
        .and_then(|p| definition(p.id))
        .is_some_and(|d| d.modifiers.iter().any(|m| {
            matches!(m, BlocksSubSpending { threat } if g.runner.points.max(g.corp.points) >= *threat)
        }))
}

pub(super) fn accounts(g: &Game, purpose: Purpose) -> impl Iterator<Item = Account> + '_ {
    let blocked = blocked(g);
    let stealth = matches!(purpose, Purpose::Stealth(_));
    let target = match purpose {
        Purpose::Ability(uid) | Purpose::Stealth(uid) => g.piece(uid).map(|p| p.id),
        Purpose::Trash => g
            .run
            .as_ref()
            .and_then(|r| r.access)
            .and_then(|uid| g.piece(uid))
            .map(|p| p.id),
        _ => None,
    };
    let run = g.run.as_ref().map_or(0, |r| r.credits);
    let own = g.runner.credits;
    let event = g
        .run
        .as_ref()
        .filter(|_| !stealth)
        .and_then(|r| {
            r.funded_event(g).or_else(|| {
                if purpose != Purpose::Trash {
                    return None;
                }
                let uid = r.source?;
                g.runner.resolving.iter().find(|p| {
                    p.uid == uid
                        && p.credits > 0
                        && definition(p.id).is_some_and(|d| d.modifiers.contains(&TrashBudget))
                })
            })
        })
        .map(|p| Account::new(Source::Card(p.uid), p.credits));
    (!stealth && run > 0)
        .then(|| Account::new(Source::Run, run))
        .into_iter()
        .chain(event)
        .chain(
            std::iter::once(&g.runner.identity)
                .chain(&g.rig)
                .filter_map(move |p| {
                    Account::card(
                        p,
                        purpose,
                        target,
                        g.run.as_ref().map(|r| r.server.as_str()),
                    )
                }),
        )
        .chain((!stealth && own > 0).then(|| Account::new(Source::Pool, own)))
        .take(if blocked { 0 } else { usize::MAX })
}

fn needs_stealth(g: &Game) -> bool {
    g.rig
        .iter()
        .chain(&g.runner.hand)
        .chain(&g.runner.deck)
        .chain(&g.runner.discard)
        .any(|p| {
            definition(p.id).is_some_and(|d| {
                d.run_notes.redirect.is_some_and(|r| r.stealth() > 0)
                    || d.abilities
                        .iter()
                        .any(|a| matches!(a.cost, trace7_cards::Cost::Stealth(_)))
                    || d.bypass.is_some_and(|b| {
                        matches!(b.cost, trace7_cards::ice::BypassCost::Stealth(_))
                    })
                    || d.modifiers
                        .iter()
                        .any(|m| matches!(m, StealthPump(_) | PayForCentralAccess { .. }))
            })
        })
}

/// Expiring credits are first. Avoid emptying a self-trashing source and
/// reserve stealth if it may be needed later. Suggestions never authorize a
/// debit and depend only on the owner's deck and visible balances.
pub(super) fn suggest(g: &Game, accounts: &[Account], owed: i16) -> (Vec<i16>, bool) {
    const UPKEEP: u8 = 2;
    let stealth = accounts.iter().any(|a| a.stealth) && needs_stealth(g);
    let pool = accounts.last().is_some_and(|p| p.source == Source::Pool);
    let mut ask = stealth && accounts.iter().any(|a| !a.stealth);
    let mut parts = Vec::new();
    for (i, a) in accounts.iter().enumerate() {
        let rank = match a.source {
            Source::Run => 0,
            Source::Pool => 5,
            Source::Card(uid) if g.run.as_ref().and_then(|r| r.source) == Some(uid) => 1,
            Source::Card(_) if stealth && a.stealth && (g.run.is_some() || !a.recurring) => {
                if a.recurring { 7 } else { 8 }
            }
            Source::Card(_) if a.recurring => 3,
            Source::Card(_) => 4,
        };
        let excess = a.excess(g);
        if excess > 0 {
            parts.push((UPKEEP, i, excess));
        }
        let ordinary = a.total - excess - i16::from(a.empty);
        if ordinary > 0 {
            parts.push((rank, i, ordinary));
        }
        if a.empty {
            parts.push((9, i, 1));
        }
    }
    parts.sort_unstable();
    let mut split = vec![0; accounts.len()];
    let mut remaining = owed;
    for (rank, i, available) in parts {
        let paid = remaining.min(available);
        ask |= rank == UPKEEP && paid > 0 && accounts[i].stealth && pool;
        split[i] += paid;
        remaining -= paid;
        if remaining == 0 {
            break;
        }
    }
    for (i, a) in accounts.iter().enumerate() {
        ask |= a.empty && owed >= a.total && split[i] >= a.total - 1;
    }
    ask |= companion_rewards(g, accounts, &split).next().is_some();
    (split, ask)
}

/// Offer the bonus only when no proposed or committed credit would earn it.
/// An assigned source is never reconsidered on a later payment screen.
pub(crate) fn companion_rewards<'a>(
    g: &'a Game,
    sources: &[Account],
    split: &[i16],
) -> impl Iterator<Item = PrintId> + 'a {
    let missed = g.runner_state.companion != Some(g.serial)
        && sources.iter().any(|a| a.companion)
        && !sources
            .iter()
            .zip(split)
            .any(|(a, &n)| n > 0 && a.companion);
    let candidates: &[Piece] = if missed { &g.rig } else { &[] };
    candidates
        .iter()
        .filter(move |p| {
            p.faceup
                && p.used != Some(g.serial)
                && definition(p.id).is_some_and(|d| d.modifiers.contains(&CompanionReward))
        })
        .map(|p| p.id)
}
