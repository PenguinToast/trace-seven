//! Shared counters remain on their physical program. Only effects which
//! explicitly count or spend shared viruses use this view of the rig.
use super::*;

/// Give both live rules and forecasts the same sharing rule. Callers
/// supply other active copies with a positive physical balance. Retain
/// the donor itself so a payment can still name the real holder.
pub fn virus_donor<T>(
    recipient: crate::PrintId,
    mut others: impl Iterator<Item = (crate::PrintId, T)>,
) -> Option<T> {
    let card = recipient.card();
    if card.kind != Kind::Program || !card.has_subtype("virus") {
        return None;
    }
    others.find_map(|(id, donor)| {
        definition(id)?
            .modifiers
            .contains(&Modifier::SharesViruses)
            .then_some(donor)
    })
}

fn shared<'a>(g: &'a Game, p: &Piece) -> Option<&'a Piece> {
    if !p.faceup {
        return None;
    }
    virus_donor(
        p.id,
        rig_holders(g)
            .filter(|q| q.uid != p.uid && !g.suppressed(q.uid))
            .map(|q| (q.id, q)),
    )
}

/// Only a rezzed host can be weak because of its strength. A counter
/// threshold on the installed program can also remove hidden ice.
pub(super) fn vulnerable_host(g: &Game, source: &Piece) -> Option<Uid> {
    let uid = source.host?;
    if !source.faceup {
        return None;
    }
    let eligible = g.live_text(source)?.modifiers.iter().any(|m| match *m {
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
        p.virus
            .saturating_add(shared(self, p).map_or(0, |s| s.virus))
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
        if note && !self.runner_state.this_turn.gained_virus.contains(&uid) {
            self.runner_state.this_turn.gained_virus.push(uid);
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
fn holders(g: &Game, first: Side) -> impl Iterator<Item = &Piece> {
    let sides = [first, first.other()];
    sides
        .into_iter()
        .flat_map(move |side| {
            let rig = (side == Runner).then_some(g.rig.iter());
            let servers = (side == Side::Corp).then(|| g.corp_targets());
            rig.into_iter()
                .flatten()
                .chain(servers.into_iter().flatten())
        })
        .chain(sides.map(|side| &g.player(side).identity))
        .filter(|p| p.virus > 0)
}

pub(crate) fn board(g: &Game) -> impl Iterator<Item = &Piece> {
    holders(g, Runner)
}

/// Protection applies once per hosted copy, to counters physically there.
/// Forecasts use a wider counter type than the rules engine.
pub fn retained_viruses<N: Ord + From<i16>>(
    physical: N,
    host: Option<trace7_cards::selection::ProgramHost>,
) -> N {
    physical.min(N::from(host.map_or(0, |rule| rule.protected_virus)))
}

/// Take the whole snapshot before removing anything. Purge reports Corp
/// slots first, while payment offers have always presented the rig first.
pub(crate) fn purge_removals(g: &Game) -> Vec<(crate::Source, i16)> {
    holders(g, Side::Corp)
        .filter_map(|p| {
            let removed = p.virus - retained_viruses(p.virus, program_hosts::rules(g, p));
            (removed > 0).then_some((crate::Source::from(p), removed))
        })
        .collect()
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
            pump: None,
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
    // Only needed to link a chosen counter's receipt to its parked pump.
    // The activation itself uses the existing queue and survives rollback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pump: Option<crate::resolution::Boundary>,
}

/// An unambiguous debit may have no receipt when recording is disabled.
/// It is still distinct from waiting for the player to pick a holder.
pub(crate) enum Debit {
    Paid(Option<crate::EventRef>),
    Choose(Box<Payment>),
}

pub(crate) fn debit(g: &mut Game, source: Uid, count: u8, then: Then) -> Result<Debit> {
    let n = i16::from(count);
    let p = g.piece(source).ok_or(INVALID)?;
    let own = p.virus;
    let mut receipt = None;
    if let Some(other) = shared(g, p) {
        let total = own.saturating_add(other.virus);
        if n > total {
            return Err(INVALID);
        }
        if own > 0 && total > n && n > 0 {
            return Ok(Debit::Choose(Box::new(Payment {
                source,
                count,
                pool: Pool::Shared,
                then,
                batch: None,
                pump: None,
            })));
        }
        if n > own {
            receipt = g.change_virus_for(other.uid, own - n, None)?;
        }
    } else if n > own {
        return Err(INVALID);
    }
    let local = g.change_virus_for(source, -own.min(n), None)?;
    Ok(Debit::Paid(local.or(receipt)))
}

pub(crate) fn spend(g: &mut Game, source: Uid, count: u8, then: Then) -> Result<()> {
    let checkpoint = g.before_cost();
    if let Debit::Choose(payment) = debit(g, source, count, then)? {
        return interrupt(g, Pending::SpendVirus(payment));
    }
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
        pump: None,
    };
    payment.targets(g).next().ok_or(INVALID)?;
    interrupt(g, Pending::SpendVirus(Box::new(payment)))
}

/// Installed cards on either side, excluding identities. Preserve the
/// existing install prompt order (rig, then root before ice).
pub(super) fn installed(g: &Game) -> impl Iterator<Item = &Piece> {
    g.installed().filter(|p| p.virus > 0)
}

/// A rig payment names a faceup Runner installation, including a
/// program hosted on ice. Its stock is always its own physical balance.
pub(crate) fn rig_holders(g: &Game) -> impl Iterator<Item = &Piece> {
    g.rig.iter().filter(|p| p.faceup && p.virus > 0)
}

pub(crate) fn installed_count(g: &Game) -> i16 {
    rig_holders(g).fold(0i16, |n, p| n.saturating_add(p.virus))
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
            pump: None,
        })),
    )
}

impl Payment {
    pub(crate) fn choose_for_pump(
        mut self: Box<Self>,
        g: &mut Game,
        checkpoint: crate::resolution::Boundary,
    ) -> Result<()> {
        self.pump = Some(checkpoint);
        interrupt(g, Pending::SpendVirus(self))
    }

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
        let candidates = rig_holders(g).map(|p| p.uid);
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
        if let Some(checkpoint) = &self.pump {
            if self.count != 1 || !matches!(self.then, Then::Done) {
                return Err(INVALID);
            }
            g.pay_virus_pump(self.source, uid, checkpoint)?;
        } else {
            g.change_virus_for(uid, -1, purpose)?;
        }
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
