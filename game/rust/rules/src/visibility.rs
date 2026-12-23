//! Which physical copies and printed subroutines a seat can identify.
//! Shared by the board renderer, causal history and opponent observation.
use crate::{Game, Kind, Piece, PrintId, Side, definition, run};

/// Face-up, installed and known rezzed are different visibility grants.
/// In particular, the non-owner cannot identify a card via a strength field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Hand,
    Installed,
    Identity,
    Discard,
    Scored,
    CorpScored,
    Revealed,
}

pub struct Board<'a> {
    pub g: &'a Game,
    pub seat: Side,
}

pub fn replacement(
    g: &Game,
    ice: &Piece,
    i: usize,
) -> Option<&'static trace7_cards::ice::Assignment> {
    g.run
        .as_ref()
        .map(|r| r.displayed())
        .filter(|r| r.ice == Some(ice.uid))
        .and_then(|r| r.subs.get(i))
        .and_then(|sub| {
            sub.replacement
                .or_else(|| g.assigned_sub(ice.uid).map(|p| p.id))
        })
        .and_then(|id| definition(id)?.assignment)
}

impl Board<'_> {
    pub fn installed_children(&self, p: &Piece) -> impl Iterator<Item = &Piece> {
        let uid = p.uid;
        let roots = (p.id.card().side == Side::Corp && p.id.card().kind != Kind::Ice)
            .then_some(&self.g.servers);
        roots
            .into_iter()
            .flatten()
            .flat_map(|s| &s.root)
            .chain(&self.g.rig)
            .filter(move |q| q.host == Some(uid))
    }

    pub fn visible(&self, p: &Piece, zone: Zone) -> bool {
        p.id.card().side == self.seat
            || p.faceup
            || p.rezzed
            || matches!(
                zone,
                Zone::Identity | Zone::Scored | Zone::CorpScored | Zone::Revealed
            )
    }

    /// A remembered print does not disclose live stats. For visible cards the
    /// strength evaluator handles both printed numbers and variable strengths.
    pub fn strength(
        &self,
        p: &Piece,
        zone: Zone,
        observe: impl FnMut(run::StrengthSource<'_>, i16),
        encounter_delta: Option<&mut i64>,
    ) -> Option<i16> {
        if zone != Zone::Installed || !self.visible(p, zone) {
            return None;
        }
        run::observed_strength(self.g, p, observe, encounter_delta).or(p.id.card().strength)
    }

    pub fn hand_visible(&self, owner: Side) -> impl Fn(&Piece) -> bool {
        let g = self.g;
        let open_grip = owner == Side::Runner
            && (g.corp.scored.iter().any(|p| {
                definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::ShowGrip))
            }) || (g.is_tagged()
                && definition(g.corp.identity.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::OpenGripWhileTagged)
                })
                && !g.suppressed(g.corp.identity.uid)));
        // Slot numbers cannot correlate a private copy across a shuffle.
        let seen = g
            .run
            .as_ref()
            .filter(|_| owner == Side::Corp)
            .map_or(&[][..], crate::run::Run::known_hq);
        move |p| open_grip || seen.contains(&p.uid)
    }

    /// A card deferred until the end of a breach is still private after its
    /// handle rotates. Other removed and resolving cards are public.
    pub fn other_zone(&self, p: &Piece) -> Zone {
        if self.g.run.as_ref().is_some_and(|r| r.is_deferred_rd(p.uid)) {
            Zone::Hand
        } else {
            Zone::Revealed
        }
    }

    /// An optional install may follow an explicit reveal from the stack.
    /// The selected copy is public in this window even if the Runner
    /// ultimately adds it to the grip. Unselected candidates stay private.
    pub fn revealed_search(&self, owner: Side) -> Option<&Piece> {
        match self.g.runner_pending.as_ref()? {
            crate::runner::Pending::Searched { found, .. } if owner == Side::Runner => Some(found),
            _ => None,
        }
    }

    /// The Runner reveals a card as installation starts. It has left the
    /// grip but is not yet active.
    pub fn installing(&self, owner: Side) -> Option<&Piece> {
        use crate::runner::Pending;
        if owner != Side::Runner {
            return None;
        }
        match self.g.runner_pending.as_ref()? {
            Pending::Host { incoming }
            | Pending::Memory { incoming, .. }
            | Pending::VariableInstall { incoming, .. }
                if incoming.host.is_none() =>
            {
                Some(incoming)
            }
            _ => None,
        }
    }

    pub fn discard(&self, owner: Side) -> impl Iterator<Item = &Piece> {
        // A replacement is still deciding which of these cards reach the
        // heap. Both seats see the same finalized pile during the prompt.
        let pending = owner == Side::Runner;
        self.g
            .player(owner)
            .discard
            .iter()
            .filter(move |card| !pending || !self.g.runner_state.heap_targets.contains(&card.uid))
    }
}

/// Visit exactly the physical copies present on a seat's board, without
/// materializing faces, prompts or menus. The numeric handles remain inside
/// the trusted server. A seen-but-unrevealed id does not name a receipt.
pub fn visit_slots(
    g: &Game,
    seat: Side,
    mut visit: impl FnMut(u64, &'static str, Option<PrintId>, bool),
) {
    let b = Board { g, seat };
    fn card(
        b: &Board<'_>,
        p: &Piece,
        zone: Zone,
        name: &'static str,
        visit: &mut impl FnMut(u64, &'static str, Option<PrintId>, bool),
    ) {
        visit(p.handle, name, b.visible(p, zone).then_some(p.id), p.rezzed);
        if zone == Zone::Installed {
            for child in b.installed_children(p) {
                card(b, child, Zone::Installed, "installed", visit);
            }
        }
        if matches!(
            zone,
            Zone::Installed | Zone::Identity | Zone::Scored | Zone::CorpScored
        ) {
            for child in b.g.hosted.iter().filter(|q| q.host == Some(p.uid)) {
                card(b, child, Zone::Hand, "installed", visit);
            }
        }
    }
    for server in &g.servers {
        for p in server
            .root
            .iter()
            .filter(|p| p.host.is_none())
            .chain(&server.ice)
        {
            card(&b, p, Zone::Installed, "installed", &mut visit);
        }
    }
    for p in g.rig.iter().filter(|p| p.host.is_none()) {
        card(&b, p, Zone::Installed, "installed", &mut visit);
    }
    for owner in [Side::Corp, Side::Runner] {
        let player = g.player(owner);
        card(&b, &player.identity, Zone::Identity, "identity", &mut visit);
        if seat == owner {
            for p in &player.hand {
                card(&b, p, Zone::Hand, "hand", &mut visit);
            }
        } else {
            let visible = b.hand_visible(owner);
            for p in player.hand.iter().filter(|p| visible(p)) {
                card(&b, p, Zone::Revealed, "hand", &mut visit);
            }
        }
        for p in b.discard(owner) {
            card(&b, p, Zone::Discard, "discard", &mut visit);
        }
        for p in &player.scored {
            card(&b, p, Zone::Scored, "scored", &mut visit);
        }
        for p in player.removed.iter().chain(&player.resolving) {
            card(&b, p, b.other_zone(p), "other", &mut visit);
        }
        if let Some(p) = b.installing(owner) {
            card(&b, p, Zone::Revealed, "other", &mut visit);
        }
    }
}

impl Game {
    /// Contest terms reveal a print. A hand or deck slot must stay unlinked.
    pub fn anonymous_contest(&self, card: &Piece) -> bool {
        let owner = self.player(card.id.card().side);
        owner
            .hand
            .iter()
            .chain(&owner.deck)
            .any(|p| p.uid == card.uid)
    }

    /// Public action links cannot identify a hand or deck slot, even if a
    /// temporary reveal or a seat's memory discloses the print there.
    pub fn public_piece(&self, uid: crate::Uid) -> Option<&Piece> {
        let p = self.piece(uid)?;
        let owner = p.id.card().side;
        let player = self.player(owner);
        let board = Board {
            g: self,
            seat: owner.other(),
        };
        if self.installed().chain(&self.hosted).any(|q| q.uid == uid) {
            return board.visible(p, Zone::Installed).then_some(p);
        }
        if self.corp.identity.uid == uid
            || self.runner.identity.uid == uid
            || self
                .corp
                .scored
                .iter()
                .chain(&self.runner.scored)
                .any(|q| q.uid == uid)
        {
            return Some(p);
        }
        if board.discard(owner).any(|q| q.uid == uid) {
            return board.visible(p, Zone::Discard).then_some(p);
        }
        (player
            .removed
            .iter()
            .chain(&player.resolving)
            .any(|q| q.uid == uid)
            && board.other_zone(p) == Zone::Revealed
            && (p.faceup || p.rezzed))
            .then_some(p)
    }

    pub fn archives_revealed(&self) -> &[(PrintId, u64)] {
        &self.archives_revealed
    }
    pub fn corp_revealed_this_turn(&self) -> bool {
        self.corp_revealed == Some(self.serial)
    }
    pub fn start_answer(&self) -> Option<&crate::start::Answer> {
        self.start_answer.as_deref()
    }
}
