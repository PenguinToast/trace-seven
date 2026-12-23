//! Resumable reactions and breach replacements. All pending choices name
//! physical copies in the authoritative server state, never revealed handles.
use super::{Choice as Pick, Pending as Waiting, finish, install, reactions::interrupt};
use crate::{Action, Effect, Event, Game, Piece, Result, Side::*, Uid, definition, run};
use serde::{Deserialize, Serialize};
use trace7_cards::{Modifier, Response};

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
    Forfeit,
    Sabotage { amount: usize, picked: Vec<Uid> },
    Offer(Response),
    Recover { top: bool },
    Exchange,
    Reveal(usize),
    Install,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Card(Uid),
    Accept,
    Decline,
}

/// HQ picks are provisional until the batch settles. Finishing commits
/// the entire remainder from R&D, never a single unknown card at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Losses {
    pub hq: usize,
    pub remaining: usize,
}

impl Losses {
    pub fn new(amount: usize, picked: &[Uid]) -> Self {
        Self {
            hq: picked.len(),
            remaining: amount.saturating_sub(picked.len()),
        }
    }

    pub fn minimum_hq(self, deck: usize) -> usize {
        self.remaining.saturating_sub(deck)
    }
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
    if !g.heap_locked() && g.runner.discard.iter().any(|p| top || recent(g, p.uid)) {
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
    if count == 0 || g.corp.hand.is_empty() {
        return discard(g, uid, vec![], count);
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

fn discard(g: &mut Game, uid: Uid, mut selected: Vec<Uid>, count: usize) -> Result<()> {
    let Losses { hq, remaining } = Losses::new(count, &selected);
    let source = g
        .piece(uid)
        .filter(|p| p.faceup || p.uid == g.runner.identity.uid)
        .map(|p| p.id);
    let mut cards = Vec::with_capacity(count);
    selected.extend(g.corp.deck.iter().take(remaining).map(|p| p.uid));
    // Commit the cost and the Corp's chosen losses together. The source
    // stays installed while the Corp chooses how many cards to lose from HQ.
    if source
        .and_then(definition)
        .is_some_and(|d| d.modifiers.contains(&Modifier::TrashOnSabotage))
        && g.rig.iter().any(|p| p.uid == uid)
    {
        g.trash_by(Runner, uid)?;
    }
    let first_rd = selected.get(hq).copied();
    for uid in selected {
        let mut p = g.take(uid)?;
        // The observation journal consumes the batch even in headless play.
        cards.push(p.id);
        // The Corp sees what was lost. The Runner sees only facedown copies.
        p.faceup = false;
        p.runner_seen = false;
        g.rotate(&mut p);
        g.discard_card(p);
    }
    let receipt = if cards.is_empty() {
        None
    } else {
        g.record_occurrence(crate::Occurrence::Sabotage { source, hq, cards })
    };
    // The Corp trashes both groups. As with a normal simultaneous trash,
    // HQ listeners see one batch, after all chosen cards have moved.
    g.during_event(receipt, |g| {
        if hq != 0 {
            g.trigger(g.corp.identity.uid, Event::CorpTrashedFromHq)?;
        }
        if let Some(uid) = first_rd {
            g.corp_trashed_from_rd(uid)?;
        }
        Ok(())
    })
}

pub fn resolve_effect(g: &mut Game, uid: Uid, e: Response) -> Result<()> {
    use Response::*;
    match e {
        DigitalOrLink { link, gain } => {
            if super::identity_has_subtype(g, "digital") || super::link(g) >= link {
                g.gain(crate::Side::Runner, gain)?;
            }
            Ok(())
        }
        RemoveTags(n) => g.remove_tags_by(Runner, n.into()),
        Forfeit => ask(g, uid, Question::Forfeit),
        Sabotage(n) => sabotage(g, uid, n),
        DrawSabotage { .. } => ask(g, uid, Question::Offer(e)),
        PowerSabotage(_) if g.piece(uid).is_some_and(|p| p.power > 0) => {
            ask(g, uid, Question::Offer(e))
        }
        PowerSabotage(_) => Ok(()),
        Exchange if g.runner.hand.is_empty() => Ok(()),
        Exchange => ask(g, uid, Question::Exchange),
        Recycle => recover(g, uid, false),
    }
}

/// While choosing a replacement, both players still see a successful run.
/// Only the chooser receives the list of pending targets.
pub fn replacing(g: &Game) -> bool {
    let Some(Waiting::Resource(p)) = &g.runner_pending else {
        return false;
    };
    matches!(p.question, Question::Sabotage { .. } | Question::Reveal(_))
        && g.run.as_ref().is_some_and(|r| r.source == Some(p.source))
}

pub(crate) fn can_replace(d: &trace7_cards::Definition, server: &str) -> bool {
    d.modifiers.iter().any(|m| {
        matches!(
            (m, server),
            (Modifier::ReplaceSabotage(_), "hq") | (Modifier::ReplaceRevealTrash(_), "rd")
        )
    })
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
                g.record_breach_replacement(uid, None);
                sabotage(g, uid, n)?;
                if g.runner_pending.is_none() {
                    run::finish(g)?;
                }
                return Ok(true);
            }
            Modifier::ReplaceRevealTrash(n) if r.server == "rd" => {
                g.record_breach_replacement(uid, None);
                let count = usize::from(n).min(g.corp.deck.len());
                if count == 0 {
                    run::finish(g)?;
                } else {
                    g.reveal_top(Runner, Corp, count);
                    ask(g, uid, Question::Reveal(count))?;
                }
                return Ok(true);
            }
            _ => {}
        }
    }
    Ok(false)
}

/// All rows broken is an event for the ice even with mixed sources.
/// A program responds only when that exact copy broke every row.
pub(crate) fn full_break(g: &mut Game, first_host: Option<Uid>) -> Result<bool> {
    let Some(r) = g
        .run
        .as_ref()
        .filter(|r| r.phase == run::Window::EncounterIce && !r.full_break_triggered)
    else {
        return Ok(false);
    };
    if r.subs.iter().any(|row| !row.broken) {
        return Ok(false);
    }
    let Some(ice) = r.ice else { return Ok(false) };
    let source = r
        .subs
        .first()
        .and_then(|row| row.by)
        .filter(|&uid| r.subs.iter().all(|row| row.by == Some(uid)));
    if !g.piece(ice).is_some_and(|p| p.rezzed) {
        return Ok(false);
    }
    g.run.as_mut().ok_or(INVALID)?.full_break_triggered = true;
    // The queue unwinds in reverse order, active player's abilities first.
    // Register both players' effects before resolving either group.
    if g.active == Corp {
        super::reactions::full_break(g, source, first_host)?;
    }
    g.trigger_conditions(ice, Event::FullBreak)?;
    g.trigger_ice_roots(ice, Event::FullBreakHere)?;
    g.trigger_on(ice, Event::FullBreak, source)?;
    if g.active == Runner {
        super::reactions::full_break(g, source, first_host)?;
    }
    Ok(true)
}

pub(super) fn options(g: &Game, p: &Pending, out: &mut Vec<Action>) {
    use Question::*;
    let push = |choice| Action::Runner(Pick::Resource(choice));
    let card = |p: &Piece| push(Choice::Card(p.uid));
    match &p.question {
        Sabotage { amount, picked } => {
            // A resumed batch cannot retarget an earlier pick after it
            // has left HQ, silently repeat it or reduce the quoted loss.
            if picked.len() >= *amount
                || *amount > g.corp.hand.len() + g.corp.deck.len()
                || picked.iter().enumerate().any(|(i, uid)| {
                    picked[..i].contains(uid) || !g.corp.hand.iter().any(|p| p.uid == *uid)
                })
            {
                return;
            }
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| !picked.contains(&p.uid))
                    .map(card),
            );
            if Losses::new(*amount, picked).minimum_hq(g.corp.deck.len()) == 0 {
                out.push(push(Choice::Decline));
            }
        }
        Offer(_) => out.extend([Choice::Accept, Choice::Decline].map(push)),
        Forfeit => out.extend(g.runner.forfeitable_agendas().map(card)),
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
        return install::from_pile(g, target, crate::Location::Hand);
    }
    finish(g)?;
    use Question::*;
    match (p.question, choice) {
        (Forfeit, Choice::Card(target)) if g.score_owner(target) == Some(Runner) => {
            g.forfeit(target)
        }
        (Sabotage { amount, mut picked }, choice) => {
            if let Choice::Card(target) = choice {
                picked.push(target);
                let losses = Losses::new(amount, &picked);
                if losses.remaining != 0 && losses.hq < g.corp.hand.len() {
                    return ask(g, uid, Sabotage { amount, picked });
                }
            }
            discard(g, uid, picked, amount)?;
            if g.run.as_ref().is_some_and(|r| r.source == Some(uid)) {
                run::finish(g)?;
            }
            Ok(())
        }
        (Offer(Response::DrawSabotage { draw, sabotage: n }), Choice::Accept) => {
            // A replacement can interrupt the draw. Keep the second
            // instruction under this activation until the draw finishes.
            g.queue.push(crate::effects::Task::Apply {
                owner: Runner,
                source: uid,
                event: None,
                subject: None,
                sibling: None,
                effect: Effect::Runner(trace7_cards::RunnerEffect::Response(Response::Sabotage(n))),
            });
            g.draw(Runner, draw.into())
        }
        (Offer(Response::PowerSabotage(n)), Choice::Accept) => {
            g.spend_power(uid, 1)?;
            if g.piece(uid).ok_or(INVALID)?.power == 0 {
                g.trash_by(Runner, uid)?;
            }
            sabotage(g, uid, n)
        }
        (Recover { top }, Choice::Card(target)) => g.place_discard_on_deck(Runner, target, !top),
        (Exchange, Choice::Card(target)) => {
            g.effects(Runner, uid, &[Effect::Draw(1)])?;
            g.trash(target)
        }
        (Reveal(_), Choice::Card(target)) => {
            g.trash_by(Runner, target)?;
            run::finish(g)
        }
        (_, Choice::Decline) => Ok(()),
        _ => Err(INVALID),
    }
}
