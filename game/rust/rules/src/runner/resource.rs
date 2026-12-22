//! Resumable reactions and breach replacements. All pending choices name
//! physical copies in the authoritative server state, never revealed handles.
use super::{Choice as Pick, Pending as Waiting, finish, install, reactions::interrupt};
use crate::{Action, Effect, Event, Game, Piece, Result, Side::*, Uid, definition, run};
use serde::{Deserialize, Serialize};
use trace7_cards::{Modifier, Response, effects};

#[cfg(test)]
mod tests;

const INVALID: &str = "Invalid response";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub source: Uid,
    pub question: Question,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Question {
    Sabotage { amount: usize, picked: Vec<Uid> },
    Offer(Response),
    Recover { top: bool },
    Exchange,
    Reveal(usize),
    Rewards(u8),
    Install,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Card(Uid),
    Choose(u8),
    Accept,
    Decline,
}

fn ask(g: &mut Game, source: Uid, question: Question) -> Result<()> {
    let sabotage = matches!(question, Question::Sabotage { .. });
    interrupt(g, Waiting::Resource(Box::new(Pending { source, question })))?;
    if sabotage {
        g.side = Corp;
    }
    Ok(())
}

pub(crate) fn recover(g: &mut Game, uid: Uid, top: bool) -> Result<()> {
    if g.runner.discard.iter().any(|p| top || recent(g, p.uid)) {
        ask(g, uid, Question::Recover { top })?;
    }
    Ok(())
}

fn recent(g: &Game, uid: Uid) -> bool {
    g.runner_state
        .first_trash
        .as_ref()
        .is_some_and(|(serial, batch)| *serial == g.serial && batch.contains(&uid))
}

fn sabotage(g: &mut Game, uid: Uid, amount: u8) -> Result<()> {
    let count = usize::from(amount).min(g.corp.hand.len() + g.corp.deck.len());
    if count == 0 {
        return Ok(());
    }
    if g.corp.hand.is_empty() {
        return discard(g, vec![], count);
    }
    ask(
        g,
        uid,
        Question::Sabotage {
            amount: count,
            picked: Vec::new(),
        },
    )
}

fn discard(g: &mut Game, mut selected: Vec<Uid>, count: usize) -> Result<()> {
    selected.extend(
        g.corp
            .deck
            .iter()
            .take(count - selected.len())
            .map(|p| p.uid),
    );
    for uid in selected {
        let mut p = g.take(uid)?;
        // The Corp sees what was lost. The Runner sees only facedown copies.
        p.faceup = false;
        p.runner_seen = false;
        g.rotate(&mut p);
        g.corp.discard.push(p);
    }
    Ok(())
}

pub fn resolve_effect(g: &mut Game, uid: Uid, e: Response) -> Result<()> {
    use Response::*;
    match e {
        Core(n) => g.damage(n.into(), trace7_cards::behavior::Damage::Core),
        DigitalOrLink { link, gain } => {
            if g.runner.identity.id.card().has_subtype("digital") || super::link(g) >= link {
                g.runner.credits += gain;
            }
            Ok(())
        }
        RemoveTags(n) => {
            g.runner.tags = g.runner.tags.saturating_sub(n);
            Ok(())
        }
        Sabotage(n) => sabotage(g, uid, n),
        DrawSabotage { .. } => ask(g, uid, Question::Offer(e)),
        PowerSabotage(_) if g.piece(uid).is_some_and(|p| p.power > 0) => {
            ask(g, uid, Question::Offer(e))
        }
        PowerSabotage(_) => Ok(()),
        Exchange if g.runner.hand.is_empty() => Ok(()),
        Exchange => ask(g, uid, Question::Exchange),
        Recycle => recover(g, uid, false),
        Rewards(used) => ask(g, uid, Question::Rewards(used)),
    }
}

/// While choosing a replacement, both players still see a successful run.
/// Only the chooser receives the list of pending targets.
pub(crate) fn replacing(g: &Game) -> bool {
    let Some(Waiting::Resource(p)) = &g.runner_pending else {
        return false;
    };
    matches!(p.question, Question::Sabotage { .. } | Question::Reveal(_))
        && g.run.as_ref().is_some_and(|r| r.source == Some(p.source))
}

/// Return true for a source-specific replacement, even if the central pile
/// is empty. A replacement never counts as a breach or an access.
pub(crate) fn replace(g: &mut Game) -> Result<bool> {
    let Some(r) = g.run.as_ref() else {
        return Ok(false);
    };
    let Some(source) = r.source.and_then(|uid| g.piece(uid)) else {
        return Ok(false);
    };
    let uid = source.uid;
    for m in definition(source.id).into_iter().flat_map(|d| d.modifiers) {
        match *m {
            Modifier::ReplaceSabotage(n) if r.server == "hq" => {
                sabotage(g, uid, n)?;
                if g.runner_pending.is_none() {
                    run::finish(g)?;
                }
                return Ok(true);
            }
            Modifier::ReplaceRevealTrash(n) if r.server == "rd" => {
                let count = usize::from(n).min(g.corp.deck.len());
                if count == 0 {
                    run::finish(g)?;
                } else {
                    g.revealed
                        .extend(g.corp.deck.iter().take(count).map(|p| p.id));
                    ask(g, uid, Question::Reveal(count))?;
                }
                return Ok(true);
            }
            _ => {}
        }
    }
    Ok(false)
}

/// One copy must have broken every printed and granted subroutine.
pub(crate) fn full_break(g: &mut Game) -> Result<bool> {
    let Some(r) = g
        .run
        .as_ref()
        .filter(|r| r.phase == run::Window::EncounterIce)
    else {
        return Ok(false);
    };
    let Some(uid) = r.subs.first().and_then(|s| s.by) else {
        return Ok(false);
    };
    if r.subs.iter().any(|s| !s.broken || s.by != Some(uid)) {
        return Ok(false);
    }
    let Some(p) = g
        .rig
        .iter_mut()
        .find(|p| p.uid == uid && p.used != Some(g.serial))
    else {
        return Ok(false);
    };
    if effects(p.id, Event::FirstFullBreak).next().is_none() {
        return Ok(false);
    }
    p.used = Some(g.serial);
    g.trigger(uid, Event::FirstFullBreak)?;
    Ok(true)
}

pub(super) fn options(g: &Game, p: &Pending, out: &mut Vec<Action>) {
    use Question::*;
    let push = |choice| Action::Runner(Pick::Resource(choice));
    let card = |p: &Piece| push(Choice::Card(p.uid));
    match &p.question {
        Sabotage { amount, picked } => {
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| !picked.contains(&p.uid))
                    .map(card),
            );
            if amount - picked.len() <= g.corp.deck.len() {
                out.push(push(Choice::Decline));
            }
        }
        Offer(_) => out.extend([Choice::Accept, Choice::Decline].map(push)),
        Recover { top } => {
            out.extend(
                g.runner
                    .discard
                    .iter()
                    .filter(|p| *top || recent(g, p.uid))
                    .map(card),
            );
            if !*top {
                out.push(push(Choice::Decline));
            }
        }
        Exchange => {
            out.extend(g.runner.hand.iter().map(card));
            out.push(push(Choice::Decline));
        }
        Reveal(n) => out.extend(g.corp.deck.iter().take(*n).map(card)),
        Rewards(used) => {
            if let Some(plan) = super::depths::ModePlan::load(g, p.source, 0, *used)
                && plan.count() < plan.limit()
            {
                out.extend(plan.remaining().map(|(i, _)| push(Choice::Choose(i))));
            }
        }
        Install => out.extend(install::from_grip(g).map(card)),
    }
}

pub(super) fn install_discounted(g: &mut Game, source: Uid, discount: i16) -> Result<()> {
    g.runner_state.install_discount = discount;
    if install::from_grip(g).next().is_some() {
        ask(g, source, Question::Install)
    } else {
        g.runner_state.install_discount = 0;
        Ok(())
    }
}

pub(super) fn resume(g: &mut Game, p: Pending, choice: &Pick) -> Result<()> {
    let Pick::Resource(choice) = *choice else {
        return Err(INVALID);
    };
    let mut offered = Vec::new();
    options(g, &p, &mut offered);
    if !offered.contains(&Action::Runner(Pick::Resource(choice))) {
        return Err(INVALID);
    }
    let uid = p.source;
    if matches!(p.question, Question::Install)
        && let Choice::Card(target) = choice
    {
        let mut piece = g.take(target)?;
        piece.faceup = true;
        return install::begin(g, piece);
    }
    finish(g)?;
    use Question::*;
    match (p.question, choice) {
        (Sabotage { amount, mut picked }, choice) => {
            if let Choice::Card(target) = choice {
                picked.push(target);
                if picked.len() < amount && picked.len() < g.corp.hand.len() {
                    return ask(g, uid, Sabotage { amount, picked });
                }
            }
            discard(g, picked, amount)?;
            if g.run.as_ref().is_some_and(|r| r.source == Some(uid)) {
                run::finish(g)?;
            }
            Ok(())
        }
        (Offer(Response::DrawSabotage { draw, sabotage: n }), Choice::Accept) => {
            g.draw(Runner, draw.into())?;
            sabotage(g, uid, n)
        }
        (Offer(Response::PowerSabotage(n)), Choice::Accept) => {
            let p = g.piece_mut(uid).ok_or(INVALID)?;
            p.power -= 1;
            if p.power == 0 {
                g.trash(uid)?;
            }
            sabotage(g, uid, n)
        }
        (Recover { top }, Choice::Card(target)) => {
            let mut p = g.take(target)?;
            p.faceup = false;
            g.rotate(&mut p);
            if top {
                g.runner.deck.insert(0, p)
            } else {
                g.runner.deck.push(p)
            }
            Ok(())
        }
        (Exchange, Choice::Card(target)) => {
            g.effects(Runner, uid, &[Effect::Draw(1)])?;
            g.trash(target)
        }
        (Reveal(_), Choice::Card(target)) => {
            g.trash_by(Runner, target)?;
            run::finish(g)
        }
        (Rewards(used), Choice::Choose(i)) => super::depths::reward(g, uid, used, i),
        (_, Choice::Decline) => Ok(()),
        _ => Err(INVALID),
    }
}
