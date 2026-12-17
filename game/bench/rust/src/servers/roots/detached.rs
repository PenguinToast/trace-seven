//! Resolve one row outside an installed encounter. Zato has already paid its
//! trash cost. Nanisivik is firing a card in Archives. In both cases retain
//! the public face and the original window, never a stale server slot.
use super::*;
use crate::encounter::trace::{Bid, Outcome};
use crate::rig::credits::{self, Purpose};

const TOLL: i16 = 3;

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Draw,
    Trace(Bid),
    Trash(Kind),
    Horizon(u8),
    Funding,
}

pub(crate) fn supports(name: &str, row: u8) -> bool {
    matches!(
        (name, row),
        ("winchester" | "event_horizon", 0 | 1) | ("sleipnir" | "piranhas", 0)
    )
}

pub(crate) fn start(g: &mut Game, id: CardId, row: u8, resume: Phase) -> Result<(), &'static str> {
    g.run
        .as_mut()
        .ok_or("Missing standalone run")?
        .fired_subroutine = true;
    let choice = match card(id).id.as_str() {
        "winchester" => Choice::Trace(Bid::new(g, row)),
        "sleipnir" | "piranhas" => Choice::Draw,
        "event_horizon" if credits::money(g, Purpose::Other) >= TOLL => Choice::Horizon(row),
        "event_horizon" => return resolve_horizon(g, id, resume, row),
        _ => return Err("Unsupported standalone ice subroutine"),
    };
    choice.open(g, id, resume);
    Ok(())
}

fn finish(g: &mut Game, resume: Phase) -> Result<(), &'static str> {
    g.side = Side::Runner;
    match resume {
        Phase::EncounterIce => {
            g.phase = Phase::Movement;
            Ok(())
        }
        Phase::ApproachServer => crate::run::breach(g),
        _ => Err("Missing standalone continuation"),
    }
}

fn resolve_horizon(g: &mut Game, id: CardId, resume: Phase, row: u8) -> Result<(), &'static str> {
    if row == 1 {
        g.side = Side::Runner;
        return if resume == Phase::ApproachServer {
            crate::rig::Stop::Toll.attempt(g)
        } else {
            crate::rig::Stop::Window(Phase::Movement, Side::Runner).attempt(g)
        };
    }
    if g.rig.has_kind(Kind::Program) {
        Choice::Trash(Kind::Program).open(g, id, resume);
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
            Self::Trash(kind) => {
                for (i, p) in g.rig.pieces.iter().enumerate() {
                    if card(p.id).kind == kind {
                        out.push(Action {
                            kind: "select",
                            rig: Some(i),
                            id: Some(p.id),
                            purpose: Some("trash"),
                            ..a
                        });
                    }
                }
            }
            Self::Draw => out.extend([true, false].map(|answer| Action {
                purpose: Some("draw"),
                answer: Some(answer),
                ..a
            })),
            Self::Horizon(_) => out.extend(["pay", "resolve"].map(|mode| Action {
                purpose: Some("mode"),
                mode: Some(mode),
                credit_cost: (mode == "pay").then_some(TOLL),
                ..a
            })),
            Self::Funding => out.extend(credits::choices(g).map(|n| Action {
                contribution: Some(n),
                ..a
            })),
        }
    }

    pub(super) fn answer(self, g: &mut Game, p: Prompt, a: Action) -> Result<(), &'static str> {
        p.restore(g);
        match self {
            Self::Draw => {
                if a.answer == Some(true) && !crate::effects::draw_corp(g, 1) {
                    return Ok(());
                }
            }
            Self::Trace(bid) => match bid.advance(g, a, false)? {
                Outcome::More(next) => {
                    Self::Trace(next).open(g, p.id, p.resume);
                    return Ok(());
                }
                Outcome::Won(row) => {
                    let kind = match row {
                        0 => Kind::Program,
                        1 => Kind::Hardware,
                        _ => return Err("Unsupported standalone trace"),
                    };
                    if g.rig.has_kind(kind) {
                        Self::Trash(kind).open(g, p.id, p.resume);
                        return Ok(());
                    }
                }
                Outcome::Lost => {}
            },
            Self::Horizon(row) if a.mode == Some("resolve") => {
                return resolve_horizon(g, p.id, p.resume, row);
            }
            Self::Horizon(_) | Self::Funding => {
                if !credits::pay_toll(g, TOLL, a.contribution)? {
                    Self::Funding.open(g, p.id, p.resume);
                    return Ok(());
                }
            }
            Self::Trash(_) => corp_trash(g, a.rig.unwrap())?,
        }
        finish(g, p.resume)
    }
}
