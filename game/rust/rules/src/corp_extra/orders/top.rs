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
    let (_, Task::ContinueTop { handles, .. }) = g.current_instructions().next()? else {
        return None;
    };
    handles.iter().position(|&h| h == handle)
}

pub(crate) fn handles(g: &Game, source: Uid) -> Result<&[u64]> {
    let Some((
        _,
        Task::ContinueTop {
            source: parent,
            handles,
            ..
        },
    )) = g.current_instructions().next()
    else {
        return Err("Missing operation choices");
    };
    if *parent != source {
        return Err("Stale operation choices");
    }
    Ok(handles)
}

pub(super) fn options(g: &Game, source: Uid, count: u8, out: &mut Vec<Action>) {
    let Ok(handles) = handles(g, source) else {
        return;
    };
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
    if action == Action::Answer(false) {
        let remaining = g.decline_operations(source)?;
        return discard(g, &remaining);
    }
    let handles = handles(g, source)?;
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
    let played = crate::Source::from(p);
    g.start_granted_play(uid);
    let cost = g.operation_cost(print);
    crate::pay::play(g, played, cost)?;
    if definition(print).is_some_and(|d| d.variable_play_cost()) {
        choose_amount(g, uid)
    } else {
        play(g, uid, None)
    }
}

pub(super) fn pending_price(g: &Game, uid: Uid) -> bool {
    g.corp
        .deck
        .iter()
        .any(|p| p.uid == uid && position(g, p.handle).is_some())
}

pub(super) fn play(
    g: &mut Game,
    uid: Uid,
    quoted: Option<&trace7_cards::orders::Quote>,
) -> Result<()> {
    let card = g.take(uid)?;
    g.play_with_terms(card, None, true, crate::Location::Deck, None, quoted)
}

use trace7_cards::{payment::Payment, selection::Site};

// A trash cost fixes the original slot before the ice leaves play. Bind it
// to the waiting installation, so other trash triggers cannot overwrite it
// and an empty remote survives until that installation is resolved.
pub(super) fn reserve(g: &mut Game, source: Uid, uid: Uid) -> Result<()> {
    g.capture_play_payment(source, uid)?;
    g.trash_corp_cost(uid)
}

pub(crate) fn reserves(task: &Task, server: &str) -> bool {
    let Some(site) = Site::from_id(server) else {
        return false;
    };
    match task {
        Task::AnnouncePlay {
            payment: Some(Payment::Vacated { site: held, .. }),
            ..
        } => site == *held,
        Task::Apply {
            effect: Effect::Corp(CorpEffect::Orders(InstallFirstIce(Some((held, _))))),
            ..
        } => site == *held,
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
    // Neither waiving the cost nor trashing hosted ice vacates a
    // protective position. The reveal and shuffle still happen.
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
