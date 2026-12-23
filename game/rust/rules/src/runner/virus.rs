//! Shared counters remain on their physical program. Only effects which
//! explicitly count or spend shared viruses use this view of the rig.
use super::*;

fn shared<'a>(g: &'a Game, p: &Piece) -> Option<&'a Piece> {
    if !p.faceup || p.id.card().kind != Kind::Program || !p.id.card().has_subtype("virus") {
        return None;
    }
    g.rig.iter().find(|other| {
        other.uid != p.uid
            && other.faceup
            && other.virus > 0
            && modifiers(other).contains(&Modifier::SharesViruses)
    })
}

/// Only a rezzed host can be weak because of its strength. A counter
/// threshold on the installed program can also remove hidden ice.
pub(super) fn vulnerable_host(g: &Game, source: &Piece) -> Option<Uid> {
    let uid = source.host?;
    if !source.faceup {
        return None;
    }
    let eligible = modifiers(source).iter().any(|m| match *m {
        Modifier::TrashHostAtStrength(max) => {
            g.piece(uid).is_some_and(|p| p.rezzed)
                && run::strength(g, uid).is_some_and(|strength| strength <= max)
        }
        Modifier::TrashHostAtViruses(min) => g.viruses(source) >= min,
        _ => false,
    });
    if !eligible {
        return None;
    }
    let ice = g
        .servers
        .iter()
        .flat_map(|site| &site.ice)
        .find(|p| p.uid == uid)?;
    (!g.runner_trash_blocked(ice) && g.trash_grip(ice) == 0).then_some(uid)
}

pub(super) fn check_host(g: &mut Game, source: Uid) -> Result<()> {
    // Other trigger orders may already have removed, protected or
    // strengthened the host. Re-evaluate immediately before trashing.
    if let Some(host) = g
        .rig
        .iter()
        .find(|p| p.uid == source)
        .and_then(|p| vulnerable_host(g, p))
    {
        run::before_paid_trash(g, host);
        g.trash_installed(Some(Runner), host)?;
    }
    Ok(())
}

pub(super) fn programs(g: &Game) -> impl Iterator<Item = &Piece> {
    g.rig.iter().filter(|p| {
        p.faceup && p.id.card().kind == Kind::Program && p.id.card().has_subtype("virus")
    })
}

pub(super) fn transfer(g: &mut Game, source: Uid, count: i16) -> Result<()> {
    let target = {
        let mut candidates = programs(g);
        let Some(uid) = candidates.next().map(|p| p.uid) else {
            return Ok(());
        };
        (candidates.next().is_none() && !g.manual_windows[Runner as usize]).then_some(uid)
    };
    if let Some(uid) = target {
        place(g, uid, count)
    } else {
        interrupt(g, Pending::TransferViruses { source, count })
    }
}

pub(super) fn place(g: &mut Game, target: Uid, count: i16) -> Result<()> {
    let p = g.piece_mut(target).ok_or(INVALID)?;
    p.virus = p.virus.checked_add(count).ok_or("Counter limit")?;
    Ok(())
}

impl Game {
    pub fn viruses(&self, p: &Piece) -> i16 {
        p.virus + shared(self, p).map_or(0, |s| s.virus)
    }

    pub(crate) fn clear_viruses(&mut self, uid: Uid) -> Result<()> {
        let p = self.piece(uid).ok_or(INVALID)?;
        if let Some(pool) = shared(self, p).map(|q| q.uid) {
            self.piece_mut(pool).ok_or(INVALID)?.virus = 0;
        }
        self.piece_mut(uid).ok_or(INVALID)?.virus = 0;
        Ok(())
    }
}

/// The cost and the rest of its activation are distinct. In particular a
/// break plan cannot consume a signed target before paying its counter.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Then {
    Done,
    Break(u8),
    Ability(usize),
    TrashAccess(Uid),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Payment {
    pub source: Uid,
    count: u8,
    #[serde(default)]
    any_installed: bool,
    then: Then,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) batch: Option<run::Batch>,
}

fn debit(g: &mut Game, uid: Uid, n: i16) -> Result<()> {
    let p = g.piece_mut(uid).ok_or(INVALID)?;
    if p.virus < n {
        return Err(INVALID);
    }
    p.virus -= n;
    Ok(())
}

pub(crate) fn spend(g: &mut Game, source: Uid, count: u8, then: Then) -> Result<()> {
    let n = i16::from(count);
    let p = g.piece(source).ok_or(INVALID)?;
    let own = p.virus;
    let pool = shared(g, p);
    if let Some(other) = pool {
        let total = own + other.virus;
        if n > total {
            return Err(INVALID);
        }
        if own > 0 && total > n && n > 0 {
            return interrupt(
                g,
                Pending::SpendVirus(Box::new(Payment {
                    source,
                    count,
                    any_installed: false,
                    then,
                    batch: None,
                })),
            );
        }
        if n > own {
            debit(g, other.uid, n - own)?;
        }
    } else if n > own {
        return Err(INVALID);
    }
    debit(g, source, own.min(n))?;
    match then {
        Then::Done => Ok(()),
        Then::TrashAccess(target) => run::trash_with_virus(g, target),
        Then::Break(rows) => run::select(g, source, rows),
        Then::Ability(index) => run::resume_virus_ability(g, source, index),
    }
}

/// A cost payable from any installed card is a physical counter choice.
/// Do not count a shared virus twice, or charge a particular pool first.
pub(crate) fn spend_any(g: &mut Game, source: Uid, then: Then) -> Result<()> {
    let payment = Payment {
        source,
        count: 1,
        any_installed: true,
        then,
        batch: None,
    };
    let only = {
        let mut targets = payment.targets(g);
        let first = targets.next().ok_or(INVALID)?;
        (targets.next().is_none() && !g.manual_windows[Runner as usize]).then_some(first)
    };
    if let Some(target) = only {
        debit(g, target, 1)?;
        spend(g, source, 0, then)
    } else {
        interrupt(g, Pending::SpendVirus(Box::new(payment)))
    }
}

impl Payment {
    fn targets<'a>(&self, g: &'a Game) -> impl Iterator<Item = Uid> + 'a {
        let candidates = g
            .rig
            .iter()
            .filter(|p| p.faceup && p.virus > 0)
            .map(|p| p.uid);
        let local = g.piece(self.source).into_iter().flat_map(|p| {
            std::iter::once(p)
                .chain(shared(g, p))
                .filter(|q| q.virus > 0)
                .map(|q| q.uid)
        });
        (!self.any_installed)
            .then_some(local)
            .into_iter()
            .flatten()
            .chain(
                self.any_installed
                    .then_some(candidates)
                    .into_iter()
                    .flatten(),
            )
    }

    pub(super) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        out.extend(self.targets(g).map(|uid| Action::Runner(Choice::Pick(uid))));
    }

    pub(super) fn resume(self, g: &mut Game, choice: &Choice) -> Result<()> {
        let Choice::Pick(uid) = *choice else {
            return Err(INVALID);
        };
        if self.count == 0 || !self.targets(g).any(|target| target == uid) {
            return Err(INVALID);
        }
        debit(g, uid, 1)?;
        finish(g)?;
        spend(g, self.source, self.count - 1, self.then)?;
        if let Some(batch) = self.batch {
            batch.finish(g)?;
        }
        Ok(())
    }
}
