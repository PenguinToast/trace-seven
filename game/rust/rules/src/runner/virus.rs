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
        g.trash_installed(Some(Runner), host)?;
    }
    Ok(())
}

pub(crate) fn programs(g: &Game) -> impl Iterator<Item = &Piece> {
    g.rig.iter().filter(|p| {
        p.faceup && p.id.card().kind == Kind::Program && p.id.card().has_subtype("virus")
    })
}

use trace7_cards::selection::VirusGrant;

pub(super) fn targets(g: &Game, source: Uid, kind: VirusGrant) -> impl Iterator<Item = &Piece> {
    let programs = kind != VirusGrant::Bearing;
    g.installed()
        .chain([&g.runner.identity, &g.corp.identity])
        .filter(move |p| {
            p.uid != source
                && if kind == VirusGrant::Installed {
                    p.id.card().kind != Kind::Identity
                } else if programs {
                    p.faceup
                        && p.id.card().kind == Kind::Program
                        && p.id.card().has_subtype("virus")
                } else {
                    g.viruses(p) > 0
                }
        })
}

pub(super) fn offer(g: &mut Game, source: Uid, kind: VirusGrant) -> Result<()> {
    if (matches!(kind, VirusGrant::Bearing | VirusGrant::Transfer)
        && g.piece(source).is_none_or(|p| p.virus == 0))
        || targets(g, source, kind).next().is_none()
    {
        return Ok(());
    }
    interrupt(g, Pending::PlaceVirus { source, kind })
}

pub(super) fn resolve(g: &mut Game, source: Uid, kind: VirusGrant, choice: &Choice) -> Result<()> {
    match *choice {
        Choice::Pass if matches!(kind, VirusGrant::Program | VirusGrant::Transfer) => (),
        Choice::Pick(target) if targets(g, source, kind).any(|p| p.uid == target) => {
            if matches!(kind, VirusGrant::Bearing | VirusGrant::Transfer) {
                let debit = g.change_virus_for(source, -1, None)?;
                g.during_event(debit, |g| place(g, target, 1))?;
            } else {
                place(g, target, 1)?;
            }
        }
        _ => return Err(INVALID),
    }
    finish(g)
}

pub(super) fn transfer(g: &mut Game, source: Uid, count: i16) -> Result<()> {
    if programs(g).next().is_none() {
        return Ok(());
    }
    interrupt(g, Pending::TransferViruses { source, count })
}

pub(super) fn place(g: &mut Game, target: Uid, count: i16) -> Result<()> {
    g.change_virus(target, count)
}

impl Game {
    pub fn viruses(&self, p: &Piece) -> i16 {
        p.virus + shared(self, p).map_or(0, |s| s.virus)
    }

    /// Attribute a transfer or cost to the physical counter holder even
    /// when several programs can spend from the same pool.
    pub(crate) fn change_virus(&mut self, uid: Uid, delta: i16) -> Result<()> {
        self.change_virus_for(uid, delta, None).map(drop)
    }

    pub(crate) fn change_virus_for(
        &mut self,
        uid: Uid,
        delta: i16,
        purpose: Option<crate::CounterPurpose>,
    ) -> Result<Option<crate::EventRef>> {
        if delta == 0 {
            return Ok(None);
        }
        let p = self.piece_mut(uid).ok_or(INVALID)?;
        let remaining = p.virus.checked_add(delta).ok_or("Counter limit")?;
        if remaining < 0 {
            return Err(INVALID);
        }
        p.virus = remaining;
        p.empty.virus = remaining == 0;
        let note = delta > 0 && p.id.card().kind == Kind::Program;
        let source = crate::Source::from(&*p);
        if note && !self.runner_state.gained_virus.contains(&uid) {
            self.runner_state.gained_virus.push(uid);
        }
        Ok(self.record_counter_for(source, crate::CounterKind::Virus, delta, remaining, purpose))
    }

    pub(crate) fn clear_viruses(&mut self, uid: Uid) -> Result<()> {
        let p = self.piece(uid).ok_or(INVALID)?;
        let own = p.virus;
        if let Some(pool) = shared(self, p) {
            self.change_virus(pool.uid, -pool.virus)?;
        }
        self.change_virus(uid, -own)
    }
}

/// The cost and the rest of its activation are distinct. In particular a
/// break plan cannot consume a signed target before paying its counter.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Then {
    Draw { cost: u8, requested: u8 },
    Done,
    // Older saves of copied breaks only bound their row limit.
    Break(trace7_cards::ice::BreakLimit),
    Ability(run::PaidInteraction),
    TrashAccess(Uid),
    Swap(trace7_cards::selection::IceScope, Uid, Uid),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Pool {
    #[default]
    Shared,
    Installed,
    Board,
}

/// Enumerate physical counter hosts once. A shared counter can fund a
/// program's own cost but is still only a single counter for board prices.
pub(crate) fn board(g: &Game) -> impl Iterator<Item = &Piece> {
    g.rig
        .iter()
        .chain(g.corp_targets())
        .chain([&g.runner.identity, &g.corp.identity])
        .filter(|p| p.virus > 0)
}

pub(crate) fn spend_board(g: &mut Game, source: Uid, count: u8, then: Then) -> Result<()> {
    if count == 0 {
        return spend(g, source, 0, then);
    }
    interrupt(
        g,
        Pending::SpendVirus(Box::new(Payment {
            source,
            count,
            pool: Pool::Board,
            then,
            batch: None,
        })),
    )
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Payment {
    pub source: Uid,
    count: u8,
    #[serde(default)]
    pool: Pool,
    then: Then,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) batch: Option<run::Batch>,
}

pub(crate) fn spend(g: &mut Game, source: Uid, count: u8, then: Then) -> Result<()> {
    let checkpoint = g.before_cost();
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
                    pool: Pool::Shared,
                    then,
                    batch: None,
                })),
            );
        }
        if n > own {
            g.change_virus(other.uid, own - n)?;
        }
    } else if n > own {
        return Err(INVALID);
    }
    g.change_virus(source, -own.min(n))?;
    match then {
        Then::Draw { .. } => g.trigger(source, crate::Event::PaidInstalledViruses),
        Then::Done => Ok(()),
        Then::Swap(_, a, b) => super::reactions::swap_ice(g, crate::Side::Runner, a, b),
        Then::TrashAccess(target) => run::trash_after_payment(g, target),
        Then::Break(rows) => run::select(g, source, rows),
        Then::Ability(paid) => paid.finish(g, checkpoint, source),
    }
}

/// A cost payable from any installed card is a physical counter choice.
/// Do not count a shared virus twice, or charge a particular pool first.
pub(crate) fn spend_any(g: &mut Game, source: Uid, then: Then) -> Result<()> {
    let payment = Payment {
        source,
        count: 1,
        pool: Pool::Installed,
        then,
        batch: None,
    };
    payment.targets(g).next().ok_or(INVALID)?;
    interrupt(g, Pending::SpendVirus(Box::new(payment)))
}

pub(crate) fn installed_count(g: &Game) -> i16 {
    g.rig
        .iter()
        .filter(|p| p.faceup)
        .fold(0i16, |n, p| n.saturating_add(p.virus))
}

pub(super) fn pay_installed(g: &mut Game, source: Uid, count: u8, requested: u8) -> Result<()> {
    if installed_count(g) < i16::from(count) {
        return Err(INVALID);
    }
    interrupt(
        g,
        Pending::SpendVirus(Box::new(Payment {
            source,
            count,
            pool: Pool::Installed,
            then: Then::Draw {
                cost: count,
                requested,
            },
            batch: None,
        })),
    )
}

impl Payment {
    pub(crate) fn bind_run_owner(&mut self, id: run::RunOwner) {
        if let Then::Ability(paid) = &mut self.then {
            paid.bind_run_owner(id);
        }
    }

    pub(crate) fn has_bound_break(&self) -> bool {
        matches!(self.then, Then::Ability(paid) if paid.has_follow_up())
    }

    pub(crate) fn shared_pool(&self) -> bool {
        self.pool == Pool::Shared
    }

    pub fn installment(&self) -> Option<u8> {
        if let Then::Draw { cost: total, .. } = self.then {
            Some(total - self.count + 1)
        } else {
            None
        }
    }

    fn targets<'a>(&self, g: &'a Game) -> impl Iterator<Item = Uid> + 'a {
        let allowed = match self.then {
            Then::Swap(scope, a, b) => g.can_finish_exchange(scope, a, b),
            _ => true,
        };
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
        (self.pool == Pool::Shared)
            .then_some(local)
            .into_iter()
            .flatten()
            .chain(
                (self.pool == Pool::Installed)
                    .then_some(candidates)
                    .into_iter()
                    .flatten(),
            )
            .chain(
                (self.pool == Pool::Board)
                    .then(|| board(g).map(|p| p.uid))
                    .into_iter()
                    .flatten(),
            )
            .take_while(move |_| allowed)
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
        if self.batch.as_ref().is_some_and(|batch| !batch.available(g)) {
            // A queued activation underneath the fee reactions must not
            // run without paying this counter or with an unsigned target.
            if matches!(self.then, Then::Done) {
                return Err(INVALID);
            }
            return finish(g);
        }
        let purpose = match self.then {
            Then::Draw { cost, requested } => Some(crate::CounterPurpose::Draw {
                requested,
                cost,
                remaining: self.count - 1,
            }),
            _ => None,
        };
        g.change_virus_for(uid, -1, purpose)?;
        finish(g)?;
        if self.pool == Pool::Installed && self.count > 1 {
            return interrupt(
                g,
                Pending::SpendVirus(Box::new(Self {
                    count: self.count - 1,
                    ..self
                })),
            );
        }
        if self.pool == Pool::Board {
            return spend_board(g, self.source, self.count - 1, self.then);
        }
        spend(g, self.source, self.count - 1, self.then)?;
        if let Some(batch) = self.batch {
            batch.finish(g)?;
        }
        Ok(())
    }
}
