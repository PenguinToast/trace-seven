//! Resolve one row outside an installed encounter. Zato has already paid its
//! trash cost. Nanisivik is firing a card in Archives. In both cases retain
//! the public face and the original window, never a stale server slot.
use super::*;
use crate::encounter::row::{self, Draw, HORIZON_COST, Prompt as Instruction, Trash};
use crate::encounter::trace::{Bid, Outcome};
use crate::rig::credits::{self, Purpose};

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Draw(Draw),
    Advance,
    Recycle,
    Trace(Bid),
    Trash(Trash),
    Horizon(u8),
    Funding,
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
        Instruction::Advance if row::can_advance(g) => Choice::Advance,
        Instruction::Advance => return finish(g, resume),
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
        Instruction::Horizon(i) if credits::money(g, Purpose::Other) >= HORIZON_COST => {
            Choice::Horizon(i)
        }
        Instruction::Horizon(i) => return resolve_horizon(g, id, resume, i),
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

fn resolve_horizon(g: &mut Game, id: CardId, resume: Phase, row: u8) -> Result<(), &'static str> {
    if row == 1 {
        return stop(g, resume);
    }
    if g.rig.has_kind(Kind::Program) {
        Choice::Trash(Trash::Program).open(g, id, resume);
        return Ok(());
    }
    finish(g, resume)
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
            Self::Horizon(_) | Self::Funding => Side::Runner,
            Self::Trace(bid) => bid.side(),
            _ => Side::Corp,
        };
    }

    pub(super) fn focus(self, g: &Game) -> Option<Value> {
        match self {
            Self::Trace(bid) => bid.focus(g),
            Self::Funding => Some(credits::focus(g, || Value::Null)),
            _ => None,
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let a = Action {
            kind: "choice",
            ..Default::default()
        };
        match self {
            Self::Trace(bid) => bid.options(g, out),
            Self::Trash(target) => target.options(g, out),
            Self::Draw(draw) => draw.options(out),
            Self::Advance => row::Advance::Optional.options(g, out),
            Self::Recycle => row::recycle_options(g, out),
            Self::Horizon(_) => row::horizon_options(out),
            Self::Funding => out.extend(credits::choices(g).map(|n| Action {
                contribution: Some(n),
                ..a
            })),
        }
    }

    pub(super) fn answer(self, g: &mut Game, p: Prompt, a: Action) -> Result<(), &'static str> {
        p.restore(g);
        match self {
            Self::Recycle => row::recycle(g, a)?,
            Self::Advance => row::Advance::Optional.resolve(g, a)?,
            Self::Draw(draw) => {
                if !draw.resolve(g, a) {
                    return Ok(());
                }
            }
            Self::Trace(bid) => match bid.advance(g, a, card(p.id).id == "trebuchet")? {
                Outcome::More(next) => {
                    Self::Trace(next).open(g, p.id, p.resume);
                    return Ok(());
                }
                Outcome::Won(_) if card(p.id).id == "trebuchet" => {
                    g.run.as_mut().ok_or("Missing standalone run")?.access_lock = true;
                }
                Outcome::Won(2) => return stop(g, p.resume),
                Outcome::Won(row) => {
                    let target = match row {
                        0 => Trash::Program,
                        1 => Trash::Hardware,
                        _ => return Err("Unsupported standalone trace"),
                    };
                    if target.targets(g).next().is_some() {
                        Self::Trash(target).open(g, p.id, p.resume);
                        return Ok(());
                    }
                }
                Outcome::Lost => {}
            },
            Self::Horizon(row) if a.mode == Some("resolve") => {
                return resolve_horizon(g, p.id, p.resume, row);
            }
            Self::Horizon(_) | Self::Funding => {
                if !credits::pay_toll(g, HORIZON_COST, a.contribution)? {
                    Self::Funding.open(g, p.id, p.resume);
                    return Ok(());
                }
            }
            Self::Trash(target) => match target.answer(a)? {
                row::TrashAction::End => return stop(g, p.resume),
                row::TrashAction::Choose(next) => {
                    Self::Trash(next).open(g, p.id, p.resume);
                    return Ok(());
                }
                row::TrashAction::Target(slot) => target.standalone(g, slot)?,
            },
        }
        finish(g, p.resume)
    }
}
