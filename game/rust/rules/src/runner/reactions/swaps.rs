//! An unrestricted exchange can use installed ice on a host. Effects
//! targeting defending ice still build their lists from the protection row.
use super::{Game, INVALID, Piece, Result, Uid};
use crate::Kind;
use trace7_cards::selection::{ExchangeTerms, IceExchange, IceScope};

impl Game {
    pub fn ice_exchange(&self, source: Uid) -> Option<&'static IceExchange> {
        crate::definition(self.piece(source)?.id)?.ice_exchange
    }

    pub(crate) fn available_exchange(&self, source: Uid) -> Option<ExchangeTerms> {
        let terms = self.ice_exchange(source)?.terms;
        targets(self, source, terms, None).next().map(|_| terms)
    }

    fn exchange_origin(&self, scope: IceScope, uid: Uid) -> bool {
        match scope {
            IceScope::Installed => true,
            IceScope::ProtectingAttackedServer => self
                .run
                .as_ref()
                .and_then(|r| self.server(&r.server))
                .is_some_and(|s| s.ice.iter().any(|p| p.uid == uid)),
        }
    }

    /// An interrupted counter payment has already claimed the turn limit.
    /// Recheck the two actual slots without selecting a substitute target.
    pub(in crate::runner) fn can_finish_exchange(&self, scope: IceScope, a: Uid, b: Uid) -> bool {
        self.exchange_origin(scope, a) && choices(self, Some(a)).any(|uid| uid == b)
    }
}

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

pub(super) fn targets(
    g: &Game,
    source: Uid,
    terms: ExchangeTerms,
    first: Option<Uid>,
) -> impl Iterator<Item = Uid> {
    let eligible = g
        .ice_exchange(source)
        .is_some_and(|rule| rule.terms == terms)
        && g.piece(source).is_some_and(|p| {
            (!terms.once_per_turn || p.used != Some(g.serial))
                && (terms.viruses == 0 || g.viruses(p) >= i16::from(terms.viruses))
        });
    choices(g, first)
        .filter(move |uid| eligible && g.exchange_origin(terms.first, first.unwrap_or(*uid)))
}

pub(super) fn choose(
    g: &mut Game,
    source: Uid,
    terms: ExchangeTerms,
    first: Option<Uid>,
    pick: Uid,
) -> Result<()> {
    if !targets(g, source, terms, first).any(|uid| uid == pick) {
        return Err(INVALID);
    }
    let Some(a) = first else {
        return super::ask(
            g,
            super::Pending::Swap {
                source,
                terms,
                first: Some(pick),
            },
        );
    };
    if terms.once_per_turn {
        g.piece_mut(source).ok_or(INVALID)?.used = Some(g.serial);
    }
    if terms.viruses > 0 {
        // The counter source can be a second decision. Carry both physical
        // targets through that interrupt and revalidate the slots at payment.
        use super::super::virus;
        super::finish(g)?;
        return virus::spend(
            g,
            source,
            terms.viruses,
            virus::Then::Swap(terms.first, a, pick),
        );
    }
    swap_ice(g, crate::Side::Runner, a, pick)?;
    super::finish(g)
}

/// Never offer a first target if every potential partner is ineligible.
fn choices(g: &Game, first: Option<Uid>) -> impl Iterator<Item = Uid> {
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
    // An ordinary encounter follows the physical ice. Hosted or forced
    // encounters have no such path, and a pass has already fixed its position.
    if left.host.is_none()
        && right.host.is_none()
        && let Some(run) = &mut g.run
        && !run.forced_encounter()
        && matches!(
            run.phase,
            crate::run::Window::EncounterIce
                | crate::run::Window::Fire
                | crate::run::Window::Enter
                | crate::run::Window::Break
        )
        && let Some(ice) = run.ice
        && (ice == a || ice == b)
    {
        let (destination, position) = g
            .servers
            .iter()
            .find_map(|server| {
                server
                    .ice
                    .iter()
                    .position(|p| p.uid == ice)
                    .map(|i| (server, i + 1))
            })
            .ok_or(INVALID)?;
        run.server.clone_from(&destination.id);
        run.position = position;
    }
    Ok(())
}
