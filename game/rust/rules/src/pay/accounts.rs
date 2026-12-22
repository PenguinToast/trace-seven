//! An account is identified by its physical card, never its position in
//! the rig. The two public accounts bracket the eligible installed cards.
use super::*;
use crate::{Kind, Piece};
use trace7_cards::Modifier::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum Purpose {
    Ordinary,
    Trash,
    Ability(Uid),
    Stealth(Uid),
    Install,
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
    fn card(p: &Piece, purpose: Purpose, kind: Option<Kind>, running: bool) -> Option<Self> {
        if !p.faceup || p.credits <= 0 {
            return None;
        }
        let mut a = Self::new(Source::Card(p.uid), p.credits);
        a.stealth = p.id.card().has_subtype("stealth");
        if matches!(purpose, Purpose::Stealth(_)) && !a.stealth {
            return None;
        }
        for modifier in definition(p.id)?.modifiers {
            match modifier {
                TrashCredits(_) if purpose == Purpose::Trash => a.recurring = true,
                AbilityCredits(_) if matches!(kind, Some(Kind::Program | Kind::Hardware)) => {
                    a.recurring = true
                }
                CompanionCredits if running && kind == Some(Kind::Program) => a.upkeep = true,
                RunCredits if running => a.empty = true,
                _ => continue,
            }
            return Some(a);
        }
        None
    }
}

pub(super) fn accounts(g: &Game, purpose: Purpose) -> impl Iterator<Item = Account> + '_ {
    let stealth = matches!(purpose, Purpose::Stealth(_));
    let kind = match purpose {
        Purpose::Ability(uid) | Purpose::Stealth(uid) => g.piece(uid).map(|p| p.id.card().kind),
        _ => None,
    };
    let run = g.run.as_ref().map_or(0, |r| r.credits);
    let own = g.runner.credits;
    let event = g
        .run
        .as_ref()
        .and_then(|r| r.source)
        .filter(|_| purpose == Purpose::Trash)
        .and_then(|uid| g.runner.resolving.iter().find(|p| p.uid == uid))
        .filter(|p| {
            p.credits > 0 && definition(p.id).is_some_and(|d| d.modifiers.contains(&TrashBudget))
        })
        .map(|p| Account::new(Source::Card(p.uid), p.credits));
    (!stealth && run > 0)
        .then(|| Account::new(Source::Run, run))
        .into_iter()
        .chain(event)
        .chain(
            g.rig
                .iter()
                .filter_map(move |p| Account::card(p, purpose, kind, g.run.is_some())),
        )
        .chain((!stealth && own > 0).then(|| Account::new(Source::Pool, own)))
}

fn needs_stealth(g: &Game) -> bool {
    g.rig
        .iter()
        .chain(&g.runner.hand)
        .chain(&g.runner.deck)
        .chain(&g.runner.discard)
        .any(|p| {
            definition(p.id).is_some_and(|d| {
                d.modifiers.iter().any(|m| {
                    matches!(
                        m,
                        StealthPump(_)
                            | OptionalBypassSentry(_)
                            | PayForCentralAccess { .. }
                            | RedirectArchivesWithStealth(_)
                    )
                })
            })
        })
}

/// Expiring credits are first. Avoid emptying a self-trashing source and
/// reserve stealth if it may be needed later. Suggestions never authorize a
/// debit and depend only on the owner's deck and visible balances.
pub(super) fn suggest(g: &Game, accounts: &[Account], owed: i16) -> (Vec<i16>, bool) {
    let stealth = accounts.iter().any(|a| a.stealth) && needs_stealth(g);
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
        let excess = if a.upkeep { (a.total - 2).max(0) } else { 0 };
        if excess > 0 {
            parts.push((2, i, excess));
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
    for (_, i, available) in parts {
        let paid = remaining.min(available);
        split[i] += paid;
        remaining -= paid;
        if remaining == 0 {
            break;
        }
    }
    for (i, a) in accounts.iter().enumerate() {
        ask |= a.empty && owed >= a.total && split[i] >= a.total - 1;
        ask |= a.upkeep
            && a.total >= 3
            && split[i] > 0
            && accounts.last().is_some_and(|p| p.source == Source::Pool);
    }
    (split, ask)
}
