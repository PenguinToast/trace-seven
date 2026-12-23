//! Play operations from a privately viewed prefix of R&D. Keep the original
//! handles on the effect stack, so nested plays have independent selections.
use super::*;
use crate::effects::Task;

pub(super) fn begin(g: &mut Game, source: Uid, count: u8) -> Result<()> {
    crate::effects::order::look(g, Corp, count);
    let handles = g
        .corp
        .deck
        .iter()
        .take(count.into())
        .map(|p| p.handle)
        .collect();
    resume(g, source, count, handles)
}

fn legal(g: &Game, p: &Piece) -> bool {
    p.id.card().kind == Kind::Operation
        && g.operation_cost(p.id) <= g.corp.credits
        && definition(p.id).is_some_and(|d| g.play_restriction(d, true).is_none())
}

fn discard(g: &mut Game, handles: &[u64]) -> Result<()> {
    for &handle in handles {
        if let Some(p) = g.corp.deck.iter().find(|p| p.handle == handle) {
            g.trash_installed(Some(Corp), p.uid)?;
        }
    }
    Ok(())
}

pub(crate) fn resume(g: &mut Game, source: Uid, count: u8, mut handles: Vec<u64>) -> Result<()> {
    let top = &g.corp.deck[..g.corp.deck.len().min(count.into())];
    handles.retain(|h| top.iter().any(|p| p.handle == *h));
    if handles.is_empty() {
        return Ok(());
    }
    if !top
        .iter()
        .any(|p| handles.contains(&p.handle) && legal(g, p))
    {
        return discard(g, &handles);
    }
    g.queue.push(Task::ContinueTop {
        source,
        count,
        handles,
    });
    g.ask(Corp, Corp, source, rule(PlayTopOperations(count)))
}

pub fn position(g: &Game, handle: u64) -> Option<usize> {
    let Task::ContinueTop { handles, .. } = g.queue.last()? else {
        return None;
    };
    handles.iter().position(|&h| h == handle)
}

pub(super) fn options(g: &Game, source: Uid, count: u8, out: &mut Vec<Action>) {
    let Some(Task::ContinueTop {
        source: parent,
        handles,
        ..
    }) = g.queue.last()
    else {
        return;
    };
    if *parent != source {
        return;
    }
    let mut offered: Vec<_> = g
        .corp
        .deck
        .iter()
        .take(count.into())
        .filter(|p| handles.contains(&p.handle) && legal(g, p))
        .collect();
    offered.sort_by_key(|p| p.id.name());
    out.extend(offered.into_iter().map(|p| Action::Select(p.uid)));
    out.push(Action::Answer(false));
}

pub(super) fn choose(g: &mut Game, source: Uid, count: u8, action: Action) -> Result<()> {
    let Some(Task::ContinueTop {
        source: parent,
        handles,
        ..
    }) = g.queue.last_mut()
    else {
        return Err("Missing operation choices");
    };
    if *parent != source {
        return Err("Stale operation choices");
    }
    if action == Action::Answer(false) {
        let remaining = std::mem::take(handles);
        return discard(g, &remaining);
    }
    let Action::Select(uid) = action else {
        return Err("Choose an operation");
    };
    let p = g
        .corp
        .deck
        .iter()
        .take(count.into())
        .find(|p| p.uid == uid && handles.contains(&p.handle))
        .ok_or("Missing operation")?;
    let print = p.id;
    if !legal(g, p) {
        return Err("Cannot play this operation");
    }
    g.start_source(uid, crate::Cause::Play);
    g.pay(Corp, g.operation_cost(print))?;
    if definition(print).is_some_and(|d| d.variable_play_cost()) {
        choose_amount(g, uid)
    } else {
        play(g, uid)
    }
}

pub(super) fn pending_price(g: &Game, uid: Uid) -> bool {
    g.corp
        .deck
        .iter()
        .any(|p| p.uid == uid && position(g, p.handle).is_some())
}

pub(super) fn play(g: &mut Game, uid: Uid) -> Result<()> {
    let card = g.take(uid)?;
    g.play_with_costs(card, None, true, crate::Location::Deck)
}

use trace7_cards::selection::Site;

// A trash cost fixes the original slot before the ice leaves play. Bind it
// to the waiting installation, so other trash triggers cannot overwrite it
// and an empty remote survives until that installation is resolved.
pub(super) fn reserve(g: &mut Game, source: Uid, uid: Uid) -> Result<()> {
    let (site, index) = g
        .servers
        .iter()
        .find_map(|site| {
            let i = site.ice.iter().position(|p| p.uid == uid && p.rezzed)?;
            Some((Site::from_id(&site.id)?, u16::try_from(i).ok()?))
        })
        .ok_or("No eligible ice")?;
    let slot = g
        .pending_play(source)?
        .iter_mut()
        .find_map(|effect| match effect {
            Effect::Corp(CorpEffect::Orders(InstallFirstIce(slot))) if slot.is_none() => Some(slot),
            _ => None,
        })
        .ok_or("Missing ice installation")?;
    *slot = Some((site, index));
    g.trash_corp_cost(uid)
}

pub(crate) fn reserves(task: &Task, server: &str) -> bool {
    let reserves = |effect: &Effect| {
        matches!(effect, Effect::Corp(CorpEffect::Orders(InstallFirstIce(Some((site, _)))))
            if Site::from_id(server) == Some(*site))
    };
    match task {
        Task::AnnouncePlay { play, .. } => play.iter().any(reserves),
        Task::Apply { effect, .. } => reserves(effect),
        _ => false,
    }
}

pub(super) fn install_first(g: &mut Game, source: Uid, slot: Option<(Site, u16)>) -> Result<()> {
    let Some((index, uid)) = g
        .corp
        .deck
        .iter()
        .enumerate()
        .find_map(|(i, p)| (p.id.card().kind == Kind::Ice).then_some((i, p.uid)))
    else {
        g.reveal_rd(g.corp.deck.len());
        return Ok(());
    };
    g.reveal_rd(index + 1);
    // A waived additional cost still reveals the cards, but it created
    // no slot in which to install the ice.
    if let Some((site, position)) = slot {
        let server = site.id();
        if g.piece(uid)
            .is_some_and(|p| g.install_destinations(p).any(|(dest, _)| dest == server))
            && let Some(s) = g.server(&server)
        {
            let at = s.ice.len().min(usize::from(position));
            g.effects(Corp, source, &[rule(RezInstalledIce(uid))])?;
            g.install_inward(uid, &server, at)?;
        }
    }
    Ok(())
}
