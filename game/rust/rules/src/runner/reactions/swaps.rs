//! An unrestricted exchange can use installed ice on a host. Effects
//! targeting defending ice still build their lists from the protection row.
use super::{Game, INVALID, Piece, Result, Uid};
use crate::Kind;
use trace7_cards::selection::{ExchangeTerms, IceExchange, IceScope};

impl Game {
    pub fn ice_exchange(&self, source: Uid) -> Option<&'static IceExchange> {
        self.ability_text(self.piece(source)?)?.ice_exchange
    }

    pub(crate) fn available_exchange(&self, source: Uid) -> Option<ExchangeTerms> {
        let terms = self.ice_exchange(source)?.terms;
        targets(self, source, terms, None).next().map(|_| terms)
    }

    /// Reshape restricts both halves of the exchange. Do not start a
    /// pair that cannot finish, even when both cards are installed ice.
    pub(crate) fn unrezzed_swap_target(&self, card: &Piece, first: Option<Uid>) -> bool {
        card.id.card().kind == Kind::Ice
            && !card.rezzed
            && self.installed_ice_cards().any(|other| {
                !other.rezzed
                    && first.is_none_or(|uid| other.uid == uid)
                    && self.can_exchange(crate::Side::Runner, card, other)
            })
    }

    fn exchange_origin(&self, scope: IceScope, uid: Uid) -> bool {
        match scope {
            IceScope::Installed => true,
            IceScope::ProtectingAttackedServer => self
                .run
                .as_ref()
                .and_then(|r| self.server(&r.server))
                .is_some_and(|s| s.protects(uid)),
        }
    }

    /// An interrupted counter payment has already claimed the turn limit.
    /// Recheck the two actual slots without selecting a substitute target.
    pub(in crate::runner) fn can_finish_exchange(&self, scope: IceScope, a: Uid, b: Uid) -> bool {
        self.exchange_origin(scope, a)
            && self
                .ice_swap_choices(crate::Side::Runner, Some(a))
                .any(|uid| uid == b)
    }

    /// The first pick must have at least one legal partner. Once a copy
    /// is fixed, check both slots against that exact installation.
    pub(crate) fn ice_swap_choices(
        &self,
        side: crate::Side,
        first: Option<Uid>,
    ) -> impl Iterator<Item = Uid> {
        let selected = first.and_then(|uid| self.installed_ice_cards().find(|p| p.uid == uid));
        self.installed_ice_cards()
            .filter(move |p| match first {
                Some(_) => selected.is_some_and(|other| self.can_exchange(side, p, other)),
                None => self
                    .installed_ice_cards()
                    .any(|other| self.can_exchange(side, p, other)),
            })
            .map(|p| p.uid)
    }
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
    g.ice_swap_choices(crate::Side::Runner, first)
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

fn position(g: &Game, uid: Uid) -> Result<crate::activity::IcePosition> {
    let (card, server) = g
        .servers
        .iter()
        .find_map(|s| s.target_order().find(|p| p.uid == uid).map(|p| (p, s)))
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
    exchange(g, side, a, b)?;
    if let Some(fact) = event {
        g.record_occurrence(fact);
    }
    Ok(())
}

pub(crate) fn exchange(g: &mut Game, side: crate::Side, a: Uid, b: Uid) -> Result<()> {
    if !g.ice_swap_choices(side, Some(a)).any(|uid| uid == b) {
        return Err(INVALID);
    }
    // Only an ordinary encounter follows the physical ice. A forced
    // encounter borrows that route and a pass has already fixed its slot.
    if g.exchange_installations(a, b)?
        && let Some(run) = &mut g.run
    {
        use crate::run::Window::{Break, EncounterIce, Enter, Fire};
        run.including_suspended(|r| {
            if let (EncounterIce | Fire | Enter | Break, Some(ice)) = r.traversal()
                && (ice == a || ice == b)
                && let Some((site, index)) = g
                    .servers
                    .iter()
                    .find_map(|s| s.ice.iter().position(|p| p.uid == ice).map(|i| (s, i)))
            {
                r.server.clone_from(&site.id);
                r.position = index + 1;
            }
        });
    }
    Ok(())
}
