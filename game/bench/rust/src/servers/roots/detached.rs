//! Resolve one row outside an installed encounter. Zato has already paid its
//! trash cost. Nanisivik is firing a card in Archives. In both cases retain
//! the public face and the original window, never a stale server slot.
use super::*;
use crate::encounter::row::{self, Draw, Prompt as Instruction, Toll, Trash};
use crate::encounter::trace::{Advance, Bid, Committed, Outcome};
use crate::rig::credits::{self, Purpose};

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Install,
    Destination {
        id: CardId,
        hand: Option<usize>,
        archives: Option<usize>,
    },
    Draw(Draw),
    Advance,
    Recycle,
    Trace(Bid),
    Trash(Trash),
    #[cfg(feature = "catalog-probe")]
    Bounce,
    Toll(Toll),
    Funding(Toll),
}

pub(crate) fn supports(name: &str, row: u8) -> bool {
    Instruction::printed(name, row).is_some() || row::Packet::printed(name, row).is_some()
}

pub(crate) fn start(g: &mut Game, id: CardId, row: u8, resume: Phase) -> Result<(), &'static str> {
    g.run
        .as_mut()
        .ok_or("Missing standalone run")?
        .fired_subroutine = true;
    if let Some(packet) = row::Packet::printed(&card(id).id, row) {
        // A tag has its own reaction queue. Damage carries the return
        // window through prevention, heap reactions and lethal packets.
        let tag = matches!(packet, row::Packet::Tags(_));
        if packet.fire(g, crate::encounter::Resume::Detached(resume))? {
            if tag
                && g.run
                    .as_mut()
                    .unwrap()
                    .detached_tag
                    .replace(resume)
                    .is_some()
            {
                return Err("Overlapping detached tag windows");
            }
            return Ok(());
        }
        return finish(g, resume);
    }
    let choice = match Instruction::printed(&card(id).id, row)
        .ok_or("Unsupported standalone ice subroutine")?
    {
        // Both a revealed Archives card and a source sacrificed to Zato
        // have lost the installed position required by an inward install.
        // The row still fired and its enclosing window must finish.
        Instruction::InstallInward => return finish(g, resume),
        Instruction::Install if row::can_install(g) => Choice::Install,
        Instruction::Install => return finish(g, resume),
        Instruction::Advance if row::can_advance(g) => Choice::Advance,
        Instruction::Advance => return finish(g, resume),
        #[cfg(feature = "catalog-probe")]
        Instruction::Bounce => {
            if g.rig.pieces.is_empty() {
                return finish(g, resume);
            }
            Choice::Bounce
        }
        Instruction::Trash(target) if target.targets(g).next().is_some() => Choice::Trash(target),
        Instruction::Trash(Trash::ProgramOrEnd) => return stop(g, resume),
        Instruction::Trash(_) => return finish(g, resume),
        Instruction::Trace(i) => Choice::Trace(Bid::new(g, i)),
        Instruction::Recycle if row::can_recycle(g) => Choice::Recycle,
        Instruction::Recycle => return finish(g, resume),
        Instruction::Draw(draw) => {
            draw.begin(g);
            Choice::Draw(draw)
        }
        Instruction::Toll(t) if credits::money(g, Purpose::Other) >= t.cost() => Choice::Toll(t),
        Instruction::Toll(t) => return resolve_toll(g, id, resume, t),
    };
    choice.open(g, id, resume);
    Ok(())
}

pub(crate) fn finish(g: &mut Game, resume: Phase) -> Result<(), &'static str> {
    g.side = Side::Runner;
    match resume {
        Phase::EncounterIce => crate::encounter::after_removal(g),
        Phase::ApproachServer => {
            crate::encounter::complete_fire(g)?;
            crate::reactions::resume(g)
        }
        _ => Err("Missing standalone continuation"),
    }
}

fn stop(g: &mut Game, resume: Phase) -> Result<(), &'static str> {
    g.side = Side::Runner;
    match resume {
        Phase::ApproachServer => crate::rig::Stop::Toll.attempt(g),
        Phase::EncounterIce => crate::rig::Stop::Displaced.attempt(g),
        _ => Err("Missing standalone stop continuation"),
    }
}

fn resolve_toll(g: &mut Game, id: CardId, resume: Phase, toll: Toll) -> Result<(), &'static str> {
    if matches!(toll, Toll::End(_)) {
        return stop(g, resume);
    }
    if g.rig.has_kind(Kind::Program) {
        Choice::Trash(Trash::Program).open(g, id, resume);
        return Ok(());
    }
    finish(g, resume)
}

pub(super) fn paid_trace(g: &mut Game, p: Prompt, trace: Committed) -> Result<(), &'static str> {
    match trace.resolve(g)? {
        Outcome::Done => finish(g, p.resume),
        Outcome::End => stop(g, p.resume),
        Outcome::Trash(target) => {
            Choice::Trash(target).open(g, p.id, p.resume);
            Ok(())
        }
    }
}

impl Choice {
    fn open(self, g: &mut Game, id: CardId, resume: Phase) {
        Prompt {
            id,
            site: None,
            first: None,
            resume,
            step: Step::Detached(self),
        }
        .open(g);
        g.side = match self {
            Self::Trash(target) => target.side(),
            Self::Toll(_) | Self::Funding(_) => Side::Runner,
            Self::Trace(bid) => bid.side(),
            _ => Side::Corp,
        };
    }

    pub(super) fn focus(self, g: &Game) -> Option<Value> {
        match self {
            Self::Destination { id, archives, .. } => Some(row::install_focus(g, id, archives)),
            Self::Trace(bid) => bid.focus(g),
            Self::Funding(_) => Some(credits::focus(g, || Value::Null)),
            _ => None,
        }
    }

    pub(super) fn options(self, g: &Game, source: CardId, out: &mut Vec<Action>) {
        let a = Action {
            kind: "choice",
            ..Default::default()
        };
        match self {
            Self::Install => row::install_options(g, &card(source).id, out),
            Self::Destination { id, .. } => row::install_destinations(g, &card(source).id, id, out),
            Self::Trace(bid) => bid.options(g, out),
            #[cfg(feature = "catalog-probe")]
            Self::Bounce => row::bounce_options(g, out),
            Self::Trash(target) => target.options(g, out),
            Self::Draw(draw) => draw.options(out),
            Self::Advance => row::Advance::Optional.options(g, out),
            Self::Recycle => row::recycle_options(g, out),
            Self::Toll(toll) => toll.options(out),
            Self::Funding(_) => out.extend(credits::choices(g).map(|n| Action {
                contribution: Some(n),
                ..a
            })),
        }
    }

    pub(super) fn answer(self, g: &mut Game, p: Prompt, a: Action) -> Result<(), &'static str> {
        p.restore(g);
        match self {
            Self::Install => {
                if let Some(id) = a.id {
                    Self::Destination {
                        id,
                        hand: a.hand,
                        archives: a.archives,
                    }
                    .open(g, p.id, p.resume);
                    return Ok(());
                }
            }
            Self::Destination { id, hand, archives } => {
                // The ice can install itself from Archives. The install owns
                // the return window even after the revealed copy moves.
                return crate::servers::install_from_pile(
                    g,
                    Action {
                        id: Some(id),
                        hand,
                        archives,
                        ..a
                    },
                    crate::servers::Caller::Detached(p.id, p.resume),
                );
            }
            Self::Recycle => row::recycle(g, a)?,
            Self::Advance => row::Advance::Optional.resolve(g, a)?,
            Self::Draw(draw) => {
                if !draw.resolve(g, a) {
                    return Ok(());
                }
            }
            Self::Trace(bid) => match bid.advance(g, a, card(p.id).id == "trebuchet")? {
                Advance::More(next) => {
                    Self::Trace(next).open(g, p.id, p.resume);
                    return Ok(());
                }
                Advance::Funded(trace, receipts) => {
                    return p.settle(g, receipts, AfterPayment::Trace(trace));
                }
            },
            Self::Toll(toll) if a.mode == Some("resolve") => {
                return resolve_toll(g, p.id, p.resume, toll);
            }
            Self::Toll(toll) | Self::Funding(toll) => {
                let Some(receipts) = credits::allocate_toll(g, toll.cost(), a.contribution)? else {
                    Self::Funding(toll).open(g, p.id, p.resume);
                    return Ok(());
                };
                return p.settle(g, receipts, AfterPayment::Toll);
            }
            #[cfg(feature = "catalog-probe")]
            Self::Bounce => return row::standalone_bounce(g, a, |g| finish(g, g.phase)),
            Self::Trash(target) => match target.answer(a)? {
                row::TrashAction::End => return stop(g, p.resume),
                row::TrashAction::Choose(next) => {
                    Self::Trash(next).open(g, p.id, p.resume);
                    return Ok(());
                }
                // The nested trash window restores p.resume before this callback.
                row::TrashAction::Target(slot) => {
                    return target.standalone(g, slot, |g| finish(g, g.phase));
                }
            },
        }
        finish(g, p.resume)
    }
}
