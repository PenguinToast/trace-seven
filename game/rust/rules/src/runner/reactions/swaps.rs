//! An unrestricted exchange can use installed ice on a host. Effects
//! targeting defending ice still build their lists from the protection row.
use super::{Game, INVALID, Piece, Result, Uid};
use crate::Kind;

fn pool(g: &Game) -> impl Iterator<Item = &Piece> {
    super::ice(g).chain(
        g.servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.host.is_some() && p.id.card().kind == Kind::Ice),
    )
}

fn fits(g: &Game, incoming: &Piece, destination: &Piece) -> bool {
    destination.host.is_none_or(|uid| {
        incoming.rezzed
            && g.piece(uid)
                .is_some_and(|host| g.accepts_install(host, incoming))
    })
}

fn partners(g: &Game, a: &Piece, b: &Piece) -> bool {
    a.uid != b.uid && fits(g, a, b) && fits(g, b, a)
}

/// Never offer a first target if every potential partner is ineligible.
pub(super) fn choices(g: &Game, first: Option<Uid>) -> impl Iterator<Item = Uid> {
    let selected = first.and_then(|uid| pool(g).find(|p| p.uid == uid));
    pool(g)
        .filter(move |p| match first {
            Some(_) => selected.is_some_and(|other| partners(g, p, other)),
            None => pool(g).any(|other| partners(g, p, other)),
        })
        .map(|p| p.uid)
}

fn position(g: &Game, uid: Uid) -> Result<crate::activity::IcePosition> {
    let (card, server) = g
        .servers
        .iter()
        .find_map(|s| {
            s.ice
                .iter()
                .chain(&s.root)
                .find(|p| p.uid == uid)
                .map(|p| (p, s))
        })
        .ok_or(INVALID)?;
    let host = card
        .host
        .map(|id| g.piece(id).map(crate::Source::from).ok_or(INVALID))
        .transpose()?;
    Ok(crate::activity::IcePosition {
        card: card.into(),
        server: server.id.clone(),
        host,
    })
}

/// An exchange is a single action, unlike the internal transpositions used
/// to apply a permutation of one server's protection row.
pub(crate) fn swap_ice(g: &mut Game, side: crate::Side, a: Uid, b: Uid) -> Result<()> {
    let event = if g.activity.is_some() {
        Some(crate::Occurrence::IceSwap {
            side,
            from: Box::new([position(g, a)?, position(g, b)?]),
        })
    } else {
        None
    };
    exchange(g, a, b)?;
    if let Some(fact) = event {
        g.record_occurrence(fact);
    }
    Ok(())
}

pub(crate) fn exchange(g: &mut Game, a: Uid, b: Uid) -> Result<()> {
    if !choices(g, Some(a)).any(|uid| uid == b) {
        return Err(INVALID);
    }
    let mut slots = g
        .servers
        .iter_mut()
        .flat_map(|s| s.ice.iter_mut().chain(&mut s.root))
        .filter(|p| p.uid == a || p.uid == b);
    let left = slots.next().ok_or(INVALID)?;
    let right = slots.next().ok_or(INVALID)?;
    // The host belongs to the slot. Counters and attached programs stay
    // with the physical ice as it changes slots, even across servers.
    std::mem::swap(left, right);
    std::mem::swap(&mut left.host, &mut right.host);
    Ok(())
}
