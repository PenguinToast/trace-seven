//! Replacing a breach is distinct from changing the breached server.
//! The original site remains successful, but no access or breach is recorded.
//! Commit only after the answer, with the finalizer below any nested work.
use super::{active, breach, current};
use crate::{
    Action, Effect, Game, Kind, Result,
    Side::{Corp, Runner},
    Uid, definition,
    effects::Task,
    pay, runner,
};
use trace7_cards::selection::Instead::{self, *};

#[cfg(test)]
mod tests;

pub(crate) mod installed;
pub(super) use installed::offer;

const INVALID: &str = "Invalid breach replacement";
const TYPES: [Kind; 4] = [Kind::Asset, Kind::Ice, Kind::Operation, Kind::Upgrade];

fn commit(g: &mut Game) -> Result<()> {
    current(g)?.breach_choices.clear();
    current(g)?.replaced = true;
    g.queue.push(Task::FinishBreach);
    Ok(())
}

fn offer_run_card(g: &mut Game) -> Result<bool> {
    let r = active(g)?;
    let Some(source) = r.source else {
        return Ok(false);
    };
    let Some(p) = g.piece(source) else {
        return Ok(false);
    };
    let Some(notes) = definition(p.id).map(|d| d.run_notes) else {
        return Ok(false);
    };
    let Some(rule) = notes.instead else {
        return Ok(false);
    };
    if p.id.card().kind != Kind::Event
        && !notes.retain_source
        && !g.rig.iter().any(|q| q.uid == source && q.faceup)
    {
        return Ok(false);
    }
    if !r.successful
        || !r.success_target()
        || (r.spec.target == trace7_cards::Target::Remote && super::central(&r.server))
    {
        return Ok(false);
    }
    g.start_card(source);
    let mut actor = Runner;
    match rule {
        TrashTopRd(count) => {
            commit(g)?;
            if count == 0 || g.corp.deck.is_empty() {
                g.shuffle(Corp);
                return Ok(true);
            }
        }
        ShuffleUnadvancedRoot if unadvanced_roots(g).next().is_none() => return Ok(false),
        TrashRoot => {
            commit(g)?;
            root(g, false)?;
            return Ok(true);
        }
        RevealAndTrash { .. } => commit(g)?,
        SwapPairs(None) => {
            commit(g)?;
            if g.servers.iter().flat_map(|s| &s.ice).nth(1).is_none() {
                return Ok(true);
            }
        }
        RevealToMill(base) => {
            commit(g)?;
            if copies(g).next().is_none() {
                mill(g, base)?;
                return Ok(true);
            }
        }
        OrderHand => {
            commit(g)?;
            if g.corp.hand.is_empty() {
                return Ok(true);
            }
            actor = Corp;
        }
        RemoveAdvancement { .. } => {
            commit(g)?;
            if advanced(g).next().is_none() {
                return Ok(true);
            }
        }
        RestoreAndTrash(count) => {
            commit(g)?;
            if g.corp.discard.len() < usize::from(count) {
                return Ok(true);
            }
            actor = Corp;
        }
        HeapProgram => {
            g.runner_state.free_install = true;
            if runner::heap_programs(g).next().is_none() {
                g.runner_state.free_install = false;
                return Ok(false);
            }
        }
        _ => {}
    }
    g.ask(actor, Runner, source, Effect::ReplaceBreach(rule))?;
    Ok(true)
}

fn unadvanced_roots(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    g.servers
        .iter()
        .flat_map(|s| &s.root)
        .filter(|p| !p.rezzed && p.advancement == 0)
        .map(|p| p.uid)
}

pub(crate) fn named(index: i16) -> Option<Kind> {
    TYPES.get(index as usize).copied()
}

pub(crate) fn copies(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    let source = g
        .run
        .as_ref()
        .and_then(|r| r.source)
        .and_then(|u| g.piece(u))
        .map(|p| p.id);
    g.runner
        .hand
        .iter()
        .filter(move |p| Some(p.id) == source && !g.selected.contains(&p.uid))
        .map(|p| p.uid)
}

fn mill(g: &mut Game, base: u8) -> Result<()> {
    let revealed = std::mem::take(&mut g.selected);
    let count = usize::from(base) + revealed.len();
    for uid in revealed {
        let id = g.piece(uid).ok_or(INVALID)?.id;
        g.revealed.push(id);
    }
    for _ in 0..count {
        let Some(uid) = g.corp.deck.first().map(|p| p.uid) else {
            break;
        };
        g.trash_installed(None, uid)?;
    }
    Ok(())
}

fn advanced(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    g.run
        .as_ref()
        .and_then(|r| g.server(&r.server))
        .into_iter()
        .flat_map(|site| site.ice.iter().chain(&site.root))
        .filter(|p| p.advancement > 0)
        .map(|p| p.uid)
}

pub(crate) fn maximum(g: &Game, rule: Instead) -> i16 {
    match rule {
        Transfer { limit, .. } => g.corp.credits.min(i16::from(limit)),
        RemoveAdvancement {
            limit,
            target: Some(uid),
        } => g
            .piece(uid)
            .map_or(0, |p| p.advancement.min(i16::from(limit))),
        PayToDrain => g.prompt.map_or(0, |p| pay::ability(g, p.source)),
        TrashPerClick => i16::from(g.runner.clicks),
        RevealAndTrash { .. } => TYPES.len() as i16 - 1,
        _ => 0,
    }
}

pub(crate) fn options(g: &Game, rule: Instead, out: &mut Vec<Action>) {
    let amount = |n| Action::Runner(runner::Choice::Amount(n));
    let max = maximum(g, rule);
    match rule {
        Transfer { tags: 0, .. } => {
            out.extend((0..=max).map(amount));
            out.push(Action::Answer(false));
        }
        Transfer { .. } => {
            out.push(Action::Answer(false));
            out.extend((0..=max).rev().map(amount));
        }
        TrashPerClick | PayToDrain => {
            out.push(Action::Answer(false));
            out.extend((0..=max).map(amount));
        }
        HeapProgram => {
            out.extend(runner::heap_programs(g).map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
        }
        TrashTopRd(count) => {
            // Private choices retain all copies while concealing the order.
            let mut top: Vec<_> = g.corp.deck.iter().take(usize::from(count)).collect();
            top.sort_by_key(|p| p.id.name());
            out.extend(top.into_iter().map(|p| Action::Select(p.uid)));
        }
        ShuffleUnadvancedRoot => {
            out.extend(unadvanced_roots(g).map(Action::Select));
            out.push(Action::Answer(false));
        }
        RevealHq | ShuffleRoot | OrderRd(_) => {
            out.extend([Action::Answer(true), Action::Answer(false)])
        }
        RevealAndTrash { .. } => out.extend((0..=max).map(amount)),
        RestoreAndTrash(_) => out.extend(
            g.corp
                .discard
                .iter()
                .filter(|p| !g.selected.contains(&p.uid))
                .map(|p| Action::Select(p.uid)),
        ),
        SwapPairs(first) => {
            out.extend(
                g.servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| Some(p.uid) != first)
                    .map(|p| Action::Select(p.uid)),
            );
            out.push(Action::Answer(false));
        }
        RevealToMill(_) => {
            out.extend(copies(g).map(Action::Select));
            out.push(Action::Answer(false));
        }
        OrderHand => out.extend(
            g.corp
                .hand
                .iter()
                .filter(|p| !g.selected.contains(&p.uid))
                .map(|p| Action::Select(p.uid)),
        ),
        RemoveAdvancement { target: None, .. } => {
            out.extend(advanced(g).map(Action::Select));
            out.push(Action::Answer(false));
        }
        RemoveAdvancement {
            target: Some(_), ..
        } => out.extend((0..=max).map(amount)),
        TrashRoot => {}
    }
}

pub(crate) fn resume(g: &mut Game, source: Uid, rule: Instead, a: Action) -> Result<()> {
    if active(g)?.source != Some(source) {
        return Err(INVALID);
    }
    if !active(g)?.replaced {
        if a == Action::Answer(false) {
            if rule == HeapProgram {
                g.runner_state.free_install = false;
            }
            return installed::next(g);
        }
        commit(g)?;
    }
    use runner::Choice::Amount;
    match (rule, a) {
        (
            Transfer {
                multiplier, tags, ..
            },
            Action::Runner(Amount(n)),
        ) => {
            g.card_gain(source, Corp, -n)?;
            g.card_gain(source, Runner, i16::from(multiplier) * n)?;
            g.tag(tags)
        }
        (PayToDrain, Action::Runner(Amount(n))) => {
            if n > 0 {
                pay::ability_pay(g, source, n)?;
                g.effects(Runner, source, &[Effect::GainFor(Corp, -n), Effect::Tag(1)])?;
            }
            Ok(())
        }
        (TrashPerClick, Action::Runner(Amount(n))) => {
            let count = n.try_into().map_err(|_| INVALID)?;
            g.spend(Runner, count)?;
            g.trash_random_hq(Corp, count.into())
        }
        (SwapPairs(None), Action::Answer(false)) => Ok(()),
        (SwapPairs(None), Action::Select(uid)) => g.ask(
            Runner,
            Runner,
            source,
            Effect::ReplaceBreach(SwapPairs(Some(uid))),
        ),
        (SwapPairs(Some(first)), second @ (Action::Select(_) | Action::Answer(false))) => {
            if let Action::Select(second) = second {
                runner::exchange(g, first, second)?;
            }
            g.ask(
                Runner,
                Runner,
                source,
                Effect::ReplaceBreach(SwapPairs(None)),
            )
        }
        (RevealToMill(base), Action::Answer(false)) => mill(g, base),
        (RevealToMill(base), Action::Select(uid)) => {
            g.selected.push(uid);
            if copies(g).next().is_some() {
                g.ask(Runner, Runner, source, Effect::ReplaceBreach(rule))
            } else {
                mill(g, base)
            }
        }
        (OrderHand, Action::Select(uid)) => {
            g.selected.push(uid);
            if g.selected.len() < g.corp.hand.len() {
                return g.ask(Corp, Runner, source, Effect::ReplaceBreach(rule));
            }
            for uid in std::mem::take(&mut g.selected).into_iter().rev() {
                let mut p = g.take(uid)?;
                g.rotate(&mut p);
                g.corp.deck.insert(0, p);
            }
            Ok(())
        }
        (RemoveAdvancement { target: None, .. }, Action::Answer(false)) => Ok(()),
        (
            RemoveAdvancement {
                limit,
                target: None,
            },
            Action::Select(uid),
        ) => g.ask(
            Runner,
            Runner,
            source,
            Effect::ReplaceBreach(RemoveAdvancement {
                limit,
                target: Some(uid),
            }),
        ),
        (
            RemoveAdvancement {
                target: Some(uid), ..
            },
            Action::Runner(Amount(n)),
        ) => g.place_advancement(uid, -n),
        (HeapProgram, Action::Select(uid)) => runner::install_heap_program(g, uid),
        (OrderRd(count), Action::Answer(true)) => g.effects(
            Runner,
            source,
            &[Effect::OrderRd {
                side: Runner,
                count,
            }],
        ),
        (RevealHq, Action::Answer(true)) => g.effects(Runner, source, &[Effect::RevealHq]),
        (TrashTopRd(count), Action::Select(uid))
            if g.corp
                .deck
                .iter()
                .take(usize::from(count))
                .any(|p| p.uid == uid) =>
        {
            // Trash reactions finish before shuffling, even if they pause.
            g.effects(Runner, source, &[Effect::ShuffleDeck(Corp)])?;
            g.trash_by(Runner, uid)
        }
        (ShuffleUnadvancedRoot, Action::Select(uid))
            if unadvanced_roots(g).any(|target| target == uid) =>
        {
            g.effects(Runner, source, &[Effect::ShuffleDeck(Corp)])?;
            let mut p = g.detach(uid)?;
            p.faceup = false;
            p.rezzed = false;
            g.corp.deck.insert(0, p);
            Ok(())
        }
        (ShuffleRoot, Action::Answer(true)) => root(g, true),
        (RevealAndTrash { count, reward }, Action::Runner(Amount(n))) => {
            let kind = TYPES.get(n as usize).ok_or(INVALID)?;
            let mut hits = Vec::new();
            for uid in g.sample_hq(count.into()) {
                let print = g.piece(uid).ok_or(INVALID)?.id;
                g.revealed.push(print);
                if print.card().kind == *kind {
                    hits.push(uid);
                }
            }
            g.effects(Runner, source, &[Effect::Gain(reward * hits.len() as i16)])?;
            for uid in hits {
                g.trash_by(Runner, uid)?;
            }
            Ok(())
        }
        (RestoreAndTrash(count), Action::Select(uid)) => {
            g.selected.push(uid);
            if g.selected.len() < usize::from(count) {
                return g.ask(Corp, Runner, source, Effect::ReplaceBreach(rule));
            }
            for uid in std::mem::take(&mut g.selected) {
                g.return_to_hand(uid)?;
            }
            g.trash_random_hq(Corp, count.into())
        }
        _ => Err(INVALID),
    }
}

fn root(g: &mut Game, shuffle: bool) -> Result<()> {
    let site = g.server(&active(g)?.server).ok_or(INVALID)?;
    let targets: Vec<_> = site
        .root
        .iter()
        .filter(|p| shuffle || !g.runner_trash_blocked(p))
        .map(|p| p.uid)
        .collect();
    for uid in targets {
        if shuffle {
            let mut p = g.detach(uid)?;
            p.faceup = false;
            p.rezzed = false;
            g.corp.deck.insert(0, p);
        } else {
            g.trash_installed(Some(Runner), uid)?;
        }
    }
    if shuffle {
        g.shuffle(Corp);
    }
    Ok(())
}
