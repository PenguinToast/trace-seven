//! Physical storage is flat. Eligibility follows a card's immediate
//! location. Association with a server follows its host chain instead.
//! Offsets are borrowed only while moving a card, never kept in a choice.
use super::{Game, Piece, Result, Server, Uid};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Slot {
    Root(usize),
    Protecting(usize),
}

impl Slot {
    pub(crate) fn protecting(self) -> bool {
        matches!(self, Self::Protecting(_))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Place<'a> {
    Server(&'a Server, Slot),
    Rig,
    InstalledOn(Uid),
    HeldOn(Uid),
    ConditionOn(Uid),
}

impl Server {
    fn peers(&self, host: Option<Uid>) -> impl Iterator<Item = (usize, &Piece)> {
        self.root
            .iter()
            .enumerate()
            .filter(move |(_, p)| p.host == host)
    }

    pub(crate) fn child_number(&self, host: Uid, card: Uid) -> Option<usize> {
        self.peers(Some(host))
            .position(|(_, p)| p.uid == card)
            .map(|index| index + 1)
    }

    /// Hosted installations share the server's storage and can have active
    /// abilities, but only the top-level cards occupy its root.
    pub(crate) fn root_cards(&self) -> impl Iterator<Item = &Piece> {
        self.peers(None).map(|(_, p)| p)
    }

    /// Ice first for published targeting order. Both walks include children.
    pub(crate) fn target_order(&self) -> impl Iterator<Item = &Piece> {
        self.ice.iter().chain(&self.root)
    }

    pub(crate) fn installed_ice(&self) -> impl Iterator<Item = &Piece> {
        self.target_order()
            .filter(|p| p.id.card().kind == crate::Kind::Ice)
    }

    /// Direct occupants in root-first order. Some instructions specify
    /// ice first. Those use ice.iter().chain(server.root_cards()).
    pub(crate) fn occupants(&self) -> impl Iterator<Item = &Piece> {
        self.root_cards().chain(&self.ice)
    }

    pub(crate) fn slot(&self, uid: Uid) -> Option<Slot> {
        match self.locate(uid)? {
            Place::Server(_, slot) => Some(slot),
            _ => None,
        }
    }

    fn locate(&self, uid: Uid) -> Option<Place<'_>> {
        if let Some((i, p)) = self.root.iter().enumerate().find(|(_, p)| p.uid == uid) {
            return Some(
                p.host
                    .map_or(Place::Server(self, Slot::Root(i)), Place::InstalledOn),
            );
        }
        let i = self.ice.iter().position(|p| p.uid == uid)?;
        Some(Place::Server(self, Slot::Protecting(i)))
    }

    pub(crate) fn at(&self, slot: Slot) -> &Piece {
        match slot {
            Slot::Root(i) => &self.root[i],
            Slot::Protecting(i) => &self.ice[i],
        }
    }

    /// One-based position among peers. Children stored alongside the
    /// root cannot change a visible card's ordinal or a swap's return.
    pub(crate) fn ordinal(&self, slot: Slot) -> usize {
        match slot {
            Slot::Protecting(index) => index + 1,
            Slot::Root(index) => self.peers(None).take_while(|(i, _)| *i < index).count() + 1,
        }
    }

    pub fn installation_number(&self, card: Uid) -> Option<usize> {
        self.slot(card).map(|slot| self.ordinal(slot))
    }

    /// Root occupants and each host's children have independent orders.
    /// A swap preserves the outgoing card's ordinal among its peers even
    /// if its own descendants leave during the exchange.
    pub(crate) fn insert_peer(&mut self, ordinal: usize, card: Piece) {
        let index = self
            .peers(card.host)
            .nth(ordinal - 1)
            .map_or(self.root.len(), |(i, _)| i);
        self.root.insert(index, card);
    }

    pub(crate) fn occupied(&self) -> bool {
        !self.ice.is_empty() || self.root_cards().next().is_some()
    }

    /// All installed Corp cards associated with this server. Use this
    /// for local observers and active sources, not for root selection.
    pub(crate) fn installations(&self) -> impl Iterator<Item = &Piece> + Clone {
        self.root.iter().chain(&self.ice)
    }
}

/// Viewer-safe coordinates at the time of a choice, never its identity.
/// The path starts at a direct occupant and numbers each hosted card
/// among its siblings, in the same order as the visible board.
pub enum InstallationAddress<'a> {
    Ice {
        server: &'a str,
        position: usize,
        host: Option<usize>,
    },
    Root {
        server: &'a str,
        position: usize,
        children: Vec<usize>,
    },
}

impl Game {
    pub fn installation_address(&self, uid: Uid) -> Option<InstallationAddress<'_>> {
        let mut children = Vec::new();
        for (card, at) in self.lineage(uid) {
            match at {
                Place::Server(site, slot) => {
                    let server = &site.id;
                    let position = site.ordinal(slot);
                    if slot.protecting() {
                        return children.is_empty().then_some(InstallationAddress::Ice {
                            server,
                            position,
                            host: None,
                        });
                    }
                    // The only installed ice outside a protection row
                    // is hosted directly on an upgrade in the root.
                    if self.piece(uid)?.id.card().kind == crate::Kind::Ice {
                        let [child] = children.as_slice() else {
                            return None;
                        };
                        return Some(InstallationAddress::Ice {
                            server,
                            position: *child,
                            host: Some(position),
                        });
                    }
                    children.reverse();
                    return Some(InstallationAddress::Root {
                        server,
                        position,
                        children,
                    });
                }
                Place::InstalledOn(host) => {
                    let child = self
                        .servers
                        .iter()
                        .find_map(|site| site.child_number(host, card))?;
                    children.push(child);
                }
                _ => return None,
            }
        }
        None
    }

    pub(crate) fn place(&self, uid: Uid) -> Option<Place<'_>> {
        if let Some(place) = self.servers.iter().find_map(|site| site.locate(uid)) {
            return Some(place);
        }
        if let Some(p) = self.rig.iter().find(|p| p.uid == uid) {
            return Some(p.host.map_or(Place::Rig, Place::InstalledOn));
        }
        let p = self.hosted.iter().find(|p| p.uid == uid)?;
        let host = p.host?;
        Some(if p.is_condition() {
            Place::ConditionOn(host)
        } else {
            Place::HeldOn(host)
        })
    }

    /// Walk from a bound card to its ultimate host. Damaged saved cycles
    /// must never hang a lookup, even before recovery has validated the game.
    fn lineage(&self, mut uid: Uid) -> impl Iterator<Item = (Uid, Place<'_>)> {
        let bound = self.rig.len()
            + self.hosted.len()
            + self.servers.iter().map(|s| s.root.len()).sum::<usize>();
        let mut done = false;
        std::iter::from_fn(move || {
            if done {
                return None;
            }
            let at = self.place(uid)?;
            let step = (uid, at);
            match at {
                Place::Server(..) | Place::Rig => done = true,
                Place::InstalledOn(parent) | Place::HeldOn(parent) | Place::ConditionOn(parent) => {
                    uid = parent
                }
            }
            Some(step)
        })
        .take(bound + 1)
    }

    pub(crate) fn installed_site(&self, uid: Uid) -> Option<&Server> {
        self.hosted_site(uid).ok().flatten()
    }

    /// A child in a host-loss interrupt still belongs to that pending
    /// movement. It has no new server to follow when the host left play.
    pub(super) fn hosted_site(&self, uid: Uid) -> Result<Option<&Server>> {
        match self.lineage(uid).last() {
            Some((_, Place::Server(site, _))) => Ok(Some(site)),
            Some((_, Place::InstalledOn(host))) if self.resolving_host_loss(host) => Ok(None),
            _ => Err("Missing installation host"),
        }
    }

    /// Removing a host makes all accounts in its subtree unavailable.
    pub(crate) fn leaves_with(&self, p: &Piece, removed: &[Uid]) -> bool {
        !removed.is_empty()
            && (removed.contains(&p.uid)
                || p.host
                    .is_some_and(|host| self.lineage(host).any(|(uid, _)| removed.contains(&uid))))
    }

    /// An in-play relocation preserves every descendant, including its
    /// handle, installation, counters and sibling order. Previous writers
    /// could leave those copies at the old site. Repair at live import too.
    pub(crate) fn follow_moved_hosts(&mut self) -> Result<()> {
        let mut moves = Vec::new();
        for (from, site) in self.servers.iter().enumerate() {
            for piece in site.root.iter().filter(|p| p.host.is_some()) {
                let Some(home) = self.hosted_site(piece.uid)? else {
                    continue;
                };
                if home.id != site.id {
                    let to = self.servers.iter().position(|s| s.id == home.id).unwrap();
                    moves.push((piece.uid, from, to));
                }
            }
        }
        for (id, from, to) in moves {
            let old = &mut self.servers[from].root;
            let i = old
                .iter()
                .position(|p| p.uid == id)
                .ok_or("Missing hosted installation")?;
            let child = old.remove(i);
            self.servers[to].root.push(child);
        }
        Ok(())
    }
}
