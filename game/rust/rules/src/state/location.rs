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
    pub(crate) fn store_installation(&mut self, card: Piece) {
        if card.host.is_none() && card.id.card().kind == crate::Kind::Ice {
            self.ice.push(card);
        } else {
            self.root.push(card);
        }
    }

    pub(crate) fn peers_mut(&mut self, host: Option<Uid>) -> impl Iterator<Item = &mut Piece> {
        self.root.iter_mut().filter(move |p| p.host == host)
    }

    fn peers(&self, host: Option<Uid>) -> impl Iterator<Item = (usize, &Piece)> + Clone {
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

    /// Only the top-level cards occupy their own slot. Address and render
    /// each child with its host.
    pub fn root_slots(&self) -> impl Iterator<Item = &Piece> + Clone {
        self.peers(None).map(|(_, p)| p)
    }

    /// A card installed on a root card is in that root (rulings 616,
    /// 1272), including hosted ice. A card on a protector isn't. Follow
    /// only installed Corp cards and stop on a missing or cyclic parent.
    pub fn root_contents(&self) -> impl DoubleEndedIterator<Item = &Piece> + Clone {
        self.root.iter().filter(|p| {
            let mut host = p.host;
            for _ in 0..self.root.len() {
                let Some(uid) = host else { return true };
                let Some(parent) = self.root.iter().find(|q| q.uid == uid) else {
                    return false;
                };
                host = parent.host;
            }
            false
        })
    }

    /// Assets, agendas and upgrades can supply static abilities and
    /// reactions from a host. Ice supplies its own encounter text.
    pub(crate) fn non_ice(&self) -> impl DoubleEndedIterator<Item = &Piece> + Clone {
        self.root
            .iter()
            .filter(|p| p.id.card().kind != crate::Kind::Ice)
    }

    pub fn in_root(&self, uid: Uid) -> bool {
        self.root_contents().any(|p| p.uid == uid)
    }

    pub fn protects(&self, uid: Uid) -> bool {
        self.ice.iter().any(|p| p.uid == uid)
    }

    pub fn has_installation(&self, uid: Uid) -> bool {
        self.installations().any(|p| p.uid == uid)
    }

    pub fn children(&self) -> impl Iterator<Item = &Piece> {
        self.root.iter().filter(|p| p.host.is_some())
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
    /// ice first. Those use ice.iter().chain(server.root_slots()).
    pub fn occupants(&self) -> impl Iterator<Item = &Piece> + Clone {
        self.root_slots().chain(&self.ice)
    }

    pub(crate) fn placement_row(&self, kind: crate::Kind) -> impl Iterator<Item = &Piece> + Clone {
        let ice = kind == crate::Kind::Ice;
        self.occupants()
            .filter(move |p| (p.id.card().kind == crate::Kind::Ice) == ice)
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
        !self.ice.is_empty() || self.root_slots().next().is_some()
    }

    /// All installed Corp cards associated with this server. Use this
    /// for local observers and active sources, not for root selection.
    pub fn installations(&self) -> impl Iterator<Item = &Piece> + Clone {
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
    /// A batch can explicitly move both a parent and its children.
    /// Move children first so host loss cannot claim an addressed copy.
    pub(crate) fn descendants_first(&self, targets: &mut [Uid]) {
        if targets.len() > 1 {
            targets.sort_by_key(|&uid| std::cmp::Reverse(self.lineage(uid).count()));
        }
    }

    pub(crate) fn relocate_root(&mut self, uid: Uid, destination: &str) -> Result<()> {
        let target = self
            .servers
            .iter()
            .position(|s| s.id == destination)
            .ok_or("Missing destination")?;
        let card = self
            .servers
            .iter_mut()
            .find_map(|s| match s.slot(uid)? {
                Slot::Root(i) => Some(s.root.remove(i)),
                Slot::Protecting(_) => None,
            })
            .ok_or("Missing root card")?;
        self.servers[target].store_installation(card);
        self.follow_moved_hosts()
    }

    /// Exchanging two installations leaves both installed. A direct slot
    /// checks server limits. A host keeps its other children and may only
    /// receive a card it can host, with no cycles through the moving subtree.
    pub(crate) fn can_exchange(&self, side: crate::Side, a: &Piece, b: &Piece) -> bool {
        let ice = a.id.card().kind == crate::Kind::Ice;
        if a.uid == b.uid || ice != (b.id.card().kind == crate::Kind::Ice) {
            return false;
        }
        let accepts = |incoming: &Piece, outgoing: &Piece| {
            match self.place(outgoing.uid) {
                Some(Place::Server(site, slot)) => site.accepts(incoming, Some(slot)),
                Some(Place::InstalledOn(host)) => self.piece(host).is_some_and(|parent| {
                    // The chooser must be able to verify the subtype now.
                    // A previous expose does not let the Runner prove it.
                    (side == crate::Side::Corp || !ice || incoming.rezzed)
                        && !self.leaves_with(parent, &[incoming.uid])
                        && self.accepts_on_host(parent, incoming, Some(outgoing.uid))
                }),
                _ => false,
            }
        };
        accepts(a, b) && accepts(b, a)
    }

    /// The host belongs to the slot. Every other field and all descendants
    /// stay with the physical card. Only a pair of protectors moves a route.
    pub(crate) fn exchange_installations(&mut self, a: Uid, b: Uid) -> Result<bool> {
        let mut slots = self
            .servers
            .iter_mut()
            .flat_map(|s| s.ice.iter_mut().chain(&mut s.root))
            .filter(|p| p.uid == a || p.uid == b);
        let left = slots.next().ok_or("Missing swap target")?;
        let right = slots.next().ok_or("Missing swap target")?;
        std::mem::swap(left, right);
        std::mem::swap(&mut left.host, &mut right.host);
        if left.id.card().kind == crate::Kind::Ice {
            return Ok(left.host.is_none() && right.host.is_none());
        }
        self.follow_moved_hosts()?;
        Ok(false)
    }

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
    pub(super) fn lineage(&self, mut uid: Uid) -> impl Iterator<Item = (Uid, Place<'_>)> {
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
