//! Corp paid abilities, optional triggers and grouped selections. The queue
//! contains the remaining instructions, including any subsequent choices.
use crate::{Action, Effect, Event, Game, Kind, Piece, Result, Side::Corp, Uid, definition};
use trace7_cards::{
    CorpEffect::{self, *},
    Cost,
};

/// The agenda's own text and all matching observers resolve in a single
/// Corp window, before the Runner's score reactions. Match local observers
/// to the server the agenda left, even if a later effect moves a card.
pub(crate) fn score_reactions(g: &mut Game, agenda: Uid, origin: Option<usize>) -> Result<()> {
    let mut sources = Vec::new();
    let mut observers = Vec::new();
    let mut add = |p: &Piece, event| {
        if g.matches_trigger(p, event) {
            sources.push(p.uid);
            if event != Event::Scored {
                observers.push((p.uid, event));
            }
        }
    };
    add(
        g.piece(agenda).ok_or("Missing scored agenda")?,
        Event::Scored,
    );
    add(&g.corp.identity, Event::Scored);
    for (i, site) in g.servers.iter().enumerate() {
        for p in site.root.iter().filter(|p| p.rezzed) {
            add(p, Event::AgendaScored);
            if Some(i) == origin {
                add(p, Event::ScoredFromServer);
            }
        }
    }
    for p in &g.corp.scored {
        add(p, Event::AgendaScored);
    }
    g.order_triggers(Event::Scored, sources, observers)
}

fn paid_sources(g: &Game) -> impl Iterator<Item = &Piece> {
    g.servers
        .iter()
        .flat_map(|site| &site.root)
        .filter(|p| p.rezzed)
        .chain(&g.corp.scored)
}

pub(crate) fn paid_options(g: &Game, out: &mut Vec<Action>) {
    for source in paid_sources(g) {
        crate::eligibility::offer(g, source, out);
    }
}

fn paid_ability(g: &Game, uid: Uid, index: usize) -> Option<&'static trace7_cards::Ability> {
    let source = paid_sources(g).find(|p| p.uid == uid)?;
    crate::eligibility::paid(g, source, index)
}

pub(crate) fn is_paid(g: &Game, uid: Uid, index: usize) -> bool {
    paid_ability(g, uid, index).is_some()
}

pub(crate) fn paid(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let ability = paid_ability(g, uid, index).ok_or("Expected a paid Corp ability")?;
    if ability.once {
        let serial = g.serial;
        g.piece_mut(uid).ok_or("Missing ability source")?.used = Some(serial);
    }
    match ability.cost {
        Cost::Advancement(n) => g
            .piece_mut(uid)
            .ok_or("Missing ability source")?
            .spend_advancement(n)?,
        Cost::Agenda(n) => {
            let card = g.piece_mut(uid).ok_or("Missing ability source")?;
            card.agenda = card
                .agenda
                .checked_sub(i16::from(n))
                .filter(|n| *n >= 0)
                .ok_or("Missing counter")?;
        }
        Cost::RemoveSelf => {
            let mut p = g.take(uid)?;
            p.rezzed = false;
            p.faceup = true;
            g.corp.removed.push(p);
        }
        Cost::RemoveTag => g.runner.tags -= 1,
        _ => return Err("Unavailable paid ability"),
    }
    g.effects(Corp, uid, ability.effects())
}

pub(crate) mod dividends;
pub mod orders;
pub(crate) mod selection;

impl Game {
    pub(crate) fn purge(&mut self) {
        for p in self.rig.iter_mut().chain(
            self.servers
                .iter_mut()
                .flat_map(|s| s.ice.iter_mut().chain(&mut s.root)),
        ) {
            p.virus = 0;
        }
    }
}

fn targets(g: &Game, effect: CorpEffect) -> impl Iterator<Item = &Piece> {
    let choices: &[Piece] = match effect {
        TrashFromHand | DiscardAny | ShuffleFromHand(_) => &g.corp.hand,
        Recycle(_) | OptionalRecover => &g.corp.discard,
        OptionalTrashResource | OptionalTrashTrojan => &g.rig,
        RevealNonAgenda => &g.corp.deck,
        _ => &[],
    };
    choices.iter().filter(move |p| {
        !g.selected.contains(&p.uid)
            && match effect {
                OptionalTrashResource => p.id.card().kind == Kind::Resource,
                OptionalTrashTrojan => {
                    p.id.card().kind == Kind::Program && p.id.card().has_subtype("trojan")
                }
                RevealNonAgenda => p.id.card().kind != Kind::Agenda,
                _ => true,
            }
    })
}

/// The legal move list doubles as authorization. No client-supplied identifier
/// is ever passed to a zone mutation without Game::apply checking this list.
pub(crate) fn options(g: &Game, source: Uid, effect: CorpEffect, out: &mut Vec<Action>) {
    match effect {
        SpendDividend(_) | ResolveDividend(_) | ConfirmFreeInstall | FreeInstall => {
            return dividends::options(g, source, effect, out);
        }
        Orders(rule) => return orders::options(g, source, rule, out),
        SelectCards(rule) => return selection::options(g, source, rule, out),
        OptionalDerez | DerezToLockBioroids => {
            out.extend(derez_targets(g, source).map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
            return;
        }
        AdvanceIce(_) | OptionalAdvance { .. } => {
            out.extend(advance_targets(g, effect).map(|p| Action::Select(p.uid)));
            if matches!(effect, OptionalAdvance { .. }) {
                out.push(Action::Answer(false));
            }
            return;
        }
        _ => {}
    }
    if matches!(
        effect,
        OptionalSearchNonAgenda | OptionalTagForCredits { .. }
    ) {
        out.extend([Action::Answer(true), Action::Answer(false)]);
        return;
    }
    out.extend(targets(g, effect).map(|p| Action::Select(p.uid)));
    if !matches!(effect, TrashFromHand | ShuffleFromHand(_)) {
        out.push(Action::Answer(false));
    }
}

/// All targets stay in the original zone until the whole group is confirmed.
/// This permits restoring a partial selection without exposing the size or order
/// of hidden movements to the other seat. Empty optional recycling still shuffles.
fn group(g: &mut Game, source: Uid, effect: CorpEffect, answer: Option<Action>) -> Result<()> {
    let limit = match effect {
        DiscardAny => g.corp.hand.len(),
        TrashFromHand => 1,
        ShuffleFromHand(n) | Recycle(n) => n as usize,
        _ => return Err("Expected grouped Corp instruction"),
    };
    let done = match answer {
        Some(Action::Select(uid)) => {
            g.selected.push(uid);
            false
        }
        Some(Action::Answer(false)) => true,
        None => false,
        _ => return Err("Invalid group selection"),
    };
    if !done && g.selected.len() < limit && targets(g, effect).next().is_some() {
        return g.ask(Corp, Corp, source, Effect::Corp(effect));
    }
    let shuffle = matches!(effect, ShuffleFromHand(_) | Recycle(_));
    for uid in std::mem::take(&mut g.selected) {
        let mut p = g.take(uid)?;
        p.faceup = false;
        if shuffle {
            // A move to the deck puts the piece on top before shuffling.
            g.corp.deck.insert(0, p);
        } else {
            g.rotate(&mut p);
            g.corp.discard.push(p);
        }
    }
    if shuffle {
        g.shuffle(Corp);
    }
    Ok(())
}

fn derez_targets(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    g.servers
        .iter()
        .flat_map(|s| s.root.iter().chain(&s.ice))
        .filter(move |p| p.uid != source && p.rezzed)
}

fn advance_targets(g: &Game, effect: CorpEffect) -> impl Iterator<Item = &Piece> {
    g.servers
        .iter()
        .flat_map(|s| s.root.iter().chain(&s.ice))
        .filter(move |p| match effect {
            AdvanceIce(_) => p.id.card().kind == Kind::Ice,
            OptionalAdvance { .. } => g.advanceable(p),
            _ => false,
        })
}

pub(crate) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    effect: CorpEffect,
) -> Result<()> {
    match effect {
        SpendDividend(_) | ResolveDividend(_) | ConfirmFreeInstall | FreeInstall => {
            return dividends::apply(g, source, answer, effect);
        }
        Orders(rule) => return orders::apply(g, source, answer, rule),
        SelectCards(rule) => return selection::apply(g, source, answer, rule),
        OptionalDerez | DerezToLockBioroids => {
            if answer.is_none() && derez_targets(g, source).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                let target = g.piece_mut(uid).ok_or("Missing derez target")?;
                target.rezzed = false;
                target.faceup = false;
                target.runner_seen = true;
                if effect == DerezToLockBioroids {
                    g.bioroid_lock = Some(g.serial);
                }
            }
        }
        LoseRunnerCredits(n) => g.runner.credits = (g.runner.credits - n).max(0),
        OptionalTagForCredits {
            minimum,
            credits,
            tags,
        } => {
            if answer.is_none()
                && g.runner.points.max(g.corp.points) >= i16::from(minimum)
                && g.corp.credits >= credits
            {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if matches!(answer, Some(Action::Answer(true))) {
                g.pay(Corp, credits)?;
                g.tag(tags)?;
            }
        }
        EndRun => crate::run::finish(g)?,
        Purge => g.purge(),
        ChangePower(amount) => {
            let p = g.piece_mut(source).ok_or("Missing hosted counter source")?;
            p.power = (p.power + amount).max(0);
        }
        AdvanceIce(_) | OptionalAdvance { .. } => {
            let count = match effect {
                AdvanceIce(n) => n,
                OptionalAdvance { minimum }
                    if g.piece(source).is_some_and(|p| p.advancement < minimum) =>
                {
                    return Ok(());
                }
                _ => 1,
            };
            if answer.is_none() && advance_targets(g, effect).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            if let Some(Action::Select(uid)) = answer {
                g.piece_mut(uid)
                    .ok_or("Missing advancement target")?
                    .advancement += i16::from(count);
            }
        }
        TrashFromHand | DiscardAny | Recycle(_) | ShuffleFromHand(_) => {
            return group(g, source, effect, answer);
        }
        OptionalSearchNonAgenda if answer.is_none() => {
            return g.ask(Corp, Corp, source, Effect::Corp(effect));
        }
        OptionalSearchNonAgenda if matches!(answer, Some(Action::Answer(true))) => {
            return apply(g, source, None, RevealNonAgenda);
        }
        OptionalTrashResource | OptionalTrashTrojan | OptionalRecover | RevealNonAgenda => {
            if answer.is_none() && targets(g, effect).next().is_some() {
                return g.ask(Corp, Corp, source, Effect::Corp(effect));
            }
            let choice = if let Some(Action::Select(uid)) = answer {
                Some(uid)
            } else {
                None
            };
            if matches!(effect, OptionalTrashResource | OptionalTrashTrojan) {
                if let Some(uid) = choice {
                    g.trash_by(Corp, uid)?;
                }
            } else {
                // A search sets its result aside before shuffling, including
                // the unsuccessful case where there is no result to reveal.
                let card = choice.map(|uid| g.take(uid)).transpose()?;
                if effect == RevealNonAgenda {
                    g.shuffle(Corp);
                }
                if let Some(mut p) = card {
                    if effect == RevealNonAgenda {
                        g.revealed.push(p.id);
                    }
                    p.faceup = false;
                    g.rotate(&mut p);
                    g.corp.hand.push(p);
                }
            }
        }
        OptionalSearchNonAgenda => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
