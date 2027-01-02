//! Which physical copies and printed subroutines a seat can identify.
//! Shared by the board renderer, causal history and opponent observation.
use crate::{Game, Kind, Piece, PrintId, Side, definition, run};

/// Hand disclosures grant a multiset of prints. Neither the original
/// positions nor the order in which the owner acquired them is public.
pub fn hand_order(id: PrintId) -> &'static str {
    id.name()
}

impl Game {
    /// A Runner's central access links a revealed HQ slot for this decision.
    /// Once the card has moved to a public zone its new handle stands on its
    /// own. A child prompt can change focus without changing the access.
    pub fn runner_pile_access(&self) -> Option<String> {
        let p = run::viewed_access(self, Side::Runner)?;
        self.corp
            .hand
            .iter()
            .chain(&self.corp.deck)
            .any(|q| q.uid == p.uid)
            .then(|| self.handle(p))
    }
}

pub(crate) fn hand_prints(cards: impl Iterator<Item = PrintId>) -> Vec<PrintId> {
    let mut ids: Vec<_> = cards.collect();
    ids.sort_unstable_by_key(|&id| hand_order(id));
    ids
}

/// Sort only the authorized choices. The engine still needs stable
/// physical targets to resolve duplicate prints independently.
pub(crate) fn hand_targets<'a>(
    cards: impl Iterator<Item = &'a Piece>,
) -> impl Iterator<Item = crate::Uid> {
    let mut picks: Vec<_> = cards.map(|p| (hand_order(p.id), p.uid)).collect();
    picks.sort_unstable();
    picks.into_iter().map(|(_, uid)| uid)
}

pub(crate) fn hand_choices<'a>(cards: impl Iterator<Item = &'a Piece>) -> Vec<crate::Action> {
    hand_targets(cards).map(crate::Action::Select).collect()
}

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

/// Public text of a faceup attachment. A stored copy has no condition,
/// even when its owner can see the print or it is held faceup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct HostedCondition {
    pub points_modifier: Option<i16>,
}

/// What has happened to a card outside the active piles. A face-down
/// set-aside grants its owner the face and everyone else only the back.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OffBoard {
    Removed,
    Resolving,
    Aside,
    PrivateAside,
}

impl OffBoard {
    pub fn zone(self) -> Zone {
        match self {
            Self::PrivateAside => Zone::Hand,
            _ => Zone::Revealed,
        }
    }
}

pub struct Board<'a> {
    pub g: &'a Game,
    pub seat: Side,
}

/// A Runner's basic play/install is committed once the funding window
/// opens. The copy remains in the physical grip for atomic settlement,
/// while both seats see it exactly once outside the grip.
#[derive(Clone, Copy)]
pub enum Reserved<'a> {
    Playing(&'a Piece),
    Installing(&'a Piece),
}

impl<'a> Reserved<'a> {
    pub fn piece(self) -> &'a Piece {
        match self {
            Self::Playing(card) | Self::Installing(card) => card,
        }
    }
}

impl Piece {
    /// A reveal identifies a face at that instant. Only independent Corp
    /// installations retain a remembered face at their server afterwards.
    fn can_remember_installation(&self) -> bool {
        !self.rezzed && !self.faceup && self.host.is_none() && self.id.card().side == Side::Corp
    }

    pub(crate) fn remember_installation(&mut self) {
        if self.can_remember_installation() {
            self.runner_seen = true;
        }
    }

    /// The observing seat need not be the player who learned this face.
    /// This fact belongs to the installation and never identifies a hidden
    /// sibling, held card or replacement.
    pub(crate) fn remembered_by_runner(&self) -> bool {
        self.runner_seen && self.can_remember_installation()
    }
}

pub fn replacement(
    g: &Game,
    ice: &Piece,
    i: usize,
) -> Option<&'static trace7_cards::ice::Assignment> {
    g.run
        .as_ref()
        .map(|r| r.displayed_encounter())
        .filter(|r| r.ice == Some(ice.uid))
        .and_then(|r| r.subs.get(i))
        .and_then(|sub| {
            sub.replacement
                .or_else(|| g.assigned_sub(ice.uid).map(|p| p.id))
        })
        .and_then(|id| definition(id)?.assignment)
}

impl<'a> Board<'a> {
    /// Only a directly committed action releases this card from the grip.
    /// Private install offers, effect choices and Corp installs don't qualify.
    pub fn reserved(&self, owner: Side) -> Option<Reserved<'a>> {
        use crate::{Action, Phase, pay::FundingKind};
        let g = self.g;
        if owner != Side::Runner || g.side != owner || g.phase != Phase::Action {
            return None;
        }
        let bill = g.funding.as_ref()?;
        let card = bill.target(g)?;
        if !g.runner.hand.iter().any(|p| p.uid == card.uid) {
            return None;
        }
        match (bill.committed_action()?, bill.kind()) {
            (
                Action::Install {
                    uid, server: None, ..
                },
                FundingKind::Install,
            ) if *uid == card.uid => Some(Reserved::Installing(card)),
            (Action::Play { uid, .. }, FundingKind::Play) if *uid == card.uid => {
                Some(Reserved::Playing(card))
            }
            _ => None,
        }
    }

    pub fn clicks(&self, owner: Side) -> u8 {
        let clicks = self.g.player(owner).clicks;
        let spent = self.reserved_clicks(owner).unwrap_or(0);
        clicks.saturating_sub(spent)
    }

    /// A confirmed answer commits its click before the player chooses
    /// accounts. The engine settles both costs together. When losing a
    /// click would drain the pool, the whole payment must remain pending.
    fn reserved_clicks(&self, owner: Side) -> Option<u8> {
        if let Some(card) = self.reserved(owner) {
            return Some(self.g.play_clicks(card.piece().id));
        }
        let g = self.g;
        let bill = g.funding.as_ref()?;
        if owner != Side::Runner || g.side != owner || g.run_click_drains_pool() {
            return None;
        }
        let branch = g.answer_branch(bill.committed_action()?)?;
        (branch.price.credits == bill.cost).then_some(branch.price.clicks)
    }

    /// Hidden positions expose neither their print nor a handle.
    pub fn hand(&self, owner: Side) -> impl Iterator<Item = Option<&'a Piece>> {
        let reserved = self.reserved(owner).map(|r| r.piece().uid);
        let visible = (self.seat != owner).then(|| self.hand_visible(owner));
        let mut hand = self
            .g
            .player(owner)
            .hand
            .iter()
            .filter(move |p| Some(p.uid) != reserved);
        // Only a grip fully disclosed to the Corp needs sorting here. Break
        // print ties by opaque handle so duplicate copies stay addressable
        // without preserving their original positions. HQ has its own
        // access aliases and the owner always keeps the physical order.
        let mut grip = Vec::new();
        if owner == Side::Runner
            && let Some(shown) = &visible
            && hand.clone().all(shown)
        {
            grip.extend(hand.by_ref());
            grip.sort_unstable_by(|a, b| {
                hand_order(a.id)
                    .cmp(hand_order(b.id))
                    .then_with(|| self.g.handle(a).cmp(&self.g.handle(b)))
            });
        }
        grip.into_iter()
            .map(Some)
            .chain(hand.map(move |p| visible.as_ref().is_none_or(|shown| shown(p)).then_some(p)))
    }

    /// Answering early is a choice inside paid priority. Only its owner
    /// may address that choice, and an intervening prompt takes precedence.
    pub fn approach_preview(&self) -> Option<&'a Piece> {
        let g = self.g;
        if self.seat != g.side || g.answer_overlay() {
            return None;
        }
        let source = g.piece(run::early(g)?)?;
        self.visible(source, Zone::Installed).then_some(source)
    }

    pub fn remembered_print(&self, p: &Piece, zone: Zone) -> Option<PrintId> {
        (self.seat == Side::Runner && zone == Zone::Installed && p.remembered_by_runner())
            .then_some(p.id)
    }

    /// A private question can identify the top of R&D without making it
    /// visible in the pile or granting a continuous handle to this copy.
    pub fn rd_focus(&self) -> Option<&'a Piece> {
        use trace7_cards::behavior::Decision;
        let g = self.g;
        if self.seat == Side::Corp
            && g.side == self.seat
            && g.phase == crate::Phase::Choice
            && g.funding.is_none()
            && let Some(question) = g.prompt
            && let crate::Effect::Resolve(event) = question.effect
            && let Ok(Decision::Choose(choice)) = g.decision_for(question.source, event)
            && choice.inspects_top_rd()
        {
            g.corp.deck.first()
        } else {
            None
        }
    }

    /// A replacement question precedes the physical move to the heap or
    /// removal pile. Reverse the detachments in their original slots, even
    /// for multiple children of the same host. These cards cannot start
    /// new activations while the destination is being decided.
    pub fn rig(&self) -> impl Iterator<Item = &'a Piece> {
        let staged = self.staged_rig();
        let live = if staged.is_some() {
            &[]
        } else {
            self.g.rig.as_slice()
        };
        live.iter().chain(staged.into_iter().flatten())
    }

    pub(crate) fn staged_rig(&self) -> Option<Vec<&'a Piece>> {
        let mut leaving = self
            .g
            .runner_state
            .staged_heap
            .iter()
            .rev()
            .filter_map(|t| t.installation.as_deref())
            .peekable();
        leaving.peek()?;
        let mut staged: Vec<_> = self.g.rig.iter().collect();
        for old in leaving {
            if let Some(current) = staged.iter_mut().find(|p| p.uid == old.piece.uid) {
                // Trashing can also turn the card facedown in place.
                *current = &old.piece;
            } else {
                staged.insert(old.slot.min(staged.len()), &old.piece);
            }
        }
        Some(staged)
    }

    pub fn installed_children(&self, p: &Piece) -> impl Iterator<Item = &'a Piece> {
        let uid = p.uid;
        let roots = (p.id.card().side == Side::Corp && p.id.card().kind != Kind::Ice)
            .then_some(&self.g.servers);
        roots
            .into_iter()
            .flatten()
            .flat_map(crate::Server::children)
            .chain(self.rig())
            .filter(move |q| q.host == Some(uid))
    }

    /// A held copy has no installed abilities. Its owner can inspect it
    /// even when only its back is visible to the opposing seat.
    pub fn held_children(&self, p: &Piece) -> impl Iterator<Item = &'a Piece> {
        let uid = p.uid;
        // Legacy boards traverse Runner holdings before Corp holdings.
        // Keep the order within each physical pile, including duplicate prints.
        let children = self.g.hosted.iter().filter(move |q| q.host == Some(uid));
        children
            .clone()
            .filter(|q| q.id.card().side == Side::Runner)
            .chain(children.filter(|q| q.id.card().side == Side::Corp))
    }

    /// Score areas are public. Use the value for the current controller,
    /// which can differ from the card owner or from the printed points.
    pub fn score_points(&self, p: &Piece, zone: Zone) -> Option<i16> {
        match zone {
            Zone::CorpScored => p.score_points(Side::Corp),
            Zone::Scored => self.g.runner_card_points(p),
            _ => None,
        }
    }

    pub fn held_condition(&self, p: &Piece, host_zone: Zone) -> Option<HostedCondition> {
        if !self.visible(p, Zone::Hand) || !p.is_condition() {
            return None;
        }
        let points_modifier = match host_zone {
            Zone::CorpScored | Zone::Scored => p.host_point_modifier(),
            _ => None,
        };
        Some(HostedCondition { points_modifier })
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

    /// Credits are public on a bank in play. A visible held card, set-aside
    /// copy or play still waiting for funding is not itself a bank.
    pub fn credit_source(&self, p: &Piece, zone: Zone) -> Option<crate::pay::CreditSource> {
        match zone {
            Zone::Identity => {}
            Zone::Installed if p.faceup || p.rezzed => {}
            Zone::Revealed
                if p.faceup
                    && self
                        .g
                        .player(p.id.card().side)
                        .resolving
                        .iter()
                        .any(|q| q.uid == p.uid)
                    && !self.g.is_set_aside(p.uid) => {}
            _ => return None,
        }
        crate::pay::CreditSource::declared(self.g, p)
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
            && (g
                .agenda_modifiers()
                .any(|(_, m)| m == trace7_cards::Modifier::ShowGrip)
                || (g.is_tagged()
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

    /// A decision can refer to a card already present on the board. Use
    /// its real visibility grant, including the distinction between a live
    /// resolving event and a private card set aside. Access reveals have
    /// separate grants and remain the responsibility of the access path.
    pub fn focus_zone(&self, p: &Piece) -> (Zone, Option<OffBoard>) {
        let owner = p.id.card().side;
        if self.g.player(owner).identity.uid == p.uid {
            return (Zone::Identity, None);
        }
        if self
            .g
            .installed()
            .chain(self.g.run.as_ref().and_then(|r| r.temporary_ice()))
            .any(|q| q.uid == p.uid)
        {
            return (Zone::Installed, None);
        }
        if let Some(side) = self.g.score_owner(p.uid) {
            return (
                if side == Side::Corp {
                    Zone::CorpScored
                } else {
                    Zone::Scored
                },
                None,
            );
        }
        let other = self
            .off_board(owner)
            .find_map(|(q, disposition)| (q.uid == p.uid).then_some(disposition));
        (other.map_or(Zone::Hand, OffBoard::zone), other)
    }

    /// Deferred accesses and facedown set-aside groups remain private,
    /// even though their physical buffer also contains public cards.
    pub fn other_zone(&self, p: &Piece) -> Zone {
        if self.g.run.as_ref().is_some_and(|r| r.is_deferred_rd(p.uid))
            || (!p.faceup && self.g.reserve_origin(p.uid).is_some())
        {
            Zone::Hand
        } else {
            Zone::Revealed
        }
    }

    /// Single inventory for seat views, policy inputs and event handles.
    /// A paid host releases its cards before the cost checkpoint. Until
    /// selection they can be in the continuation or detached from the host.
    pub fn off_board(&self, owner: Side) -> impl Iterator<Item = (&Piece, OffBoard)> {
        use OffBoard::*;
        let p = self.g.player(owner);
        let classify = |q: &Piece, kind| {
            if self.other_zone(q) == Zone::Hand {
                PrivateAside
            } else if self.g.is_set_aside(q.uid) {
                Aside
            } else {
                kind
            }
        };
        let released = (owner == Side::Runner)
            .then_some(self.g)
            .into_iter()
            .flat_map(|g| {
                g.hosted.iter().filter(|card| card.host.is_none()).chain(
                    g.queue
                        .iter()
                        .filter_map(|task| match task {
                            crate::effects::Task::ChooseHeldInstall { cards, .. } => Some(cards),
                            _ => None,
                        })
                        .flatten(),
                )
            });
        p.removed
            .iter()
            .map(move |q| (q, classify(q, Removed)))
            .chain(p.resolving.iter().map(move |q| (q, classify(q, Resolving))))
            .chain(
                self.g
                    .funding
                    .as_ref()
                    .and_then(|p| p.detached_event())
                    .filter(|card| card.id.card().side == owner)
                    .map(|card| (card, Resolving)),
            )
            .chain(self.revealed_search(owner).map(|q| (q, Aside)))
            .chain(released.map(|q| (q, PrivateAside)))
            .chain(match self.reserved(owner) {
                Some(Reserved::Playing(p)) => Some((p, Resolving)),
                _ => None,
            })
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

    /// Only a pick still in the stack needs to be projected as set aside
    /// during allocation. A completed search already owns a detached copy.
    /// Never project the other search candidates.
    pub(crate) fn stack_install(&self, owner: Side) -> Option<&'a Piece> {
        let payment = self.g.funding.as_ref()?;
        if owner != Side::Runner
            || self.g.side != owner
            || payment.kind() != crate::pay::FundingKind::Install
            || payment.committed_action().is_none()
        {
            return None;
        }
        let target = payment.target(self.g)?;
        self.g.runner.deck.iter().find(|p| p.uid == target.uid)
    }

    pub fn deck_count(&self, owner: Side) -> usize {
        self.g.player(owner).deck.len() - usize::from(self.stack_install(owner).is_some())
    }

    /// An install becomes public once the copy leaves its original pile.
    /// A selected host can be in the funded answer until payment settles.
    fn placement(&self) -> Option<(&'a Piece, Option<crate::Uid>)> {
        use crate::runner::Pending;
        if let Some(Reserved::Installing(p)) = self.reserved(Side::Runner) {
            return Some((p, None));
        }
        if let Some(p) = self.g.funded_placement() {
            // A card still reserved in a hidden pile must stay there.
            // A committed stack selection has been publicly set aside.
            if p.detached || self.stack_install(Side::Runner).is_some() {
                return Some((p.incoming, p.host));
            }
        }
        if let Some(selected) = self.stack_install(Side::Runner) {
            return Some((selected, selected.host));
        }
        match self.g.runner_pending.as_ref()? {
            Pending::Host { incoming }
            | Pending::Memory { incoming, .. }
            | Pending::VariableInstall { incoming, .. } => Some((incoming, incoming.host)),
            _ => None,
        }
    }

    /// A spending reaction may start another install. Every paid copy
    /// remains visible until its own continuation puts it in the rig.
    pub fn placements(&self) -> impl Iterator<Item = (&'a Piece, Option<crate::Uid>)> {
        self.g
            .waiting_installs()
            .map(|card| (card, card.host))
            .chain(self.placement())
    }

    pub fn installing(&self, owner: Side) -> impl Iterator<Item = &'a Piece> {
        self.placements()
            .filter_map(move |(p, host)| (owner == Side::Runner && host.is_none()).then_some(p))
    }

    /// Show the pending attachment on its destination without granting
    /// installed abilities, strength, or counters to the live rig.
    pub fn installing_on(&self, host: &Piece) -> impl Iterator<Item = &'a Piece> {
        let uid = host.uid;
        self.placements()
            .filter_map(move |(p, target)| (target == Some(uid)).then_some(p))
    }

    pub fn discard(&self, owner: Side) -> impl Iterator<Item = &Piece> {
        self.g.settled_discard(owner)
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
            for child in b.installing_on(p) {
                card(b, child, Zone::Revealed, "other", visit);
            }
        }
        if matches!(
            zone,
            Zone::Installed | Zone::Identity | Zone::Scored | Zone::CorpScored
        ) {
            for child in b.held_children(p) {
                card(b, child, Zone::Hand, "installed", visit);
            }
        }
    }
    for server in &g.servers {
        for p in server.occupants() {
            card(&b, p, Zone::Installed, "installed", &mut visit);
        }
    }
    for p in b.rig().filter(|p| p.host.is_none()) {
        card(&b, p, Zone::Installed, "installed", &mut visit);
    }
    for owner in [Side::Corp, Side::Runner] {
        let player = g.player(owner);
        card(&b, &player.identity, Zone::Identity, "identity", &mut visit);
        let zone = if seat == owner {
            Zone::Hand
        } else {
            Zone::Revealed
        };
        for p in b.hand(owner).flatten() {
            card(&b, p, zone, "hand", &mut visit);
        }
        for p in b.discard(owner) {
            card(&b, p, Zone::Discard, "discard", &mut visit);
        }
        for p in &player.scored {
            card(&b, p, Zone::Scored, "scored", &mut visit);
        }
        for (p, disposition) in b.off_board(owner) {
            card(&b, p, disposition.zone(), "other", &mut visit);
        }
        for p in b.installing(owner) {
            card(&b, p, Zone::Revealed, "other", &mut visit);
        }
    }
}

/// The selecting seat can inspect the print. Only a copy already public
/// before its departure may also identify a board slot.
pub struct InspectedTarget {
    pub id: PrintId,
    pub card: Option<String>,
}

impl Game {
    /// Staging a trash can turn a rig card facedown or a private loss
    /// faceup. Neither changes the link that existed when it was trashed.
    pub fn heap_replacement_target(&self, uid: crate::Uid) -> Option<InspectedTarget> {
        use crate::Location;
        let target = self.heap_target(uid)?;
        let p = self.piece(uid)?;
        let public = match target.from {
            Location::Installed(_) => target.installation.as_ref().is_some_and(|old| {
                let before = &old.piece;
                before.uid == uid
                    && before.handle == p.handle
                    && (Board {
                        g: self,
                        seat: Side::Corp,
                    })
                    .visible(before, Zone::Installed)
            }),
            Location::Hosted => target.held_faceup,
            Location::Resolving | Location::Scored => true,
            _ => false,
        };
        Some(InspectedTarget {
            id: p.id,
            card: public.then(|| self.handle(p)),
        })
    }

    /// Contest terms reveal a print. A hand or deck slot must stay unlinked.
    pub fn anonymous_contest(&self, card: &Piece) -> bool {
        let owner = self.player(card.id.card().side);
        owner
            .hand
            .iter()
            .chain(&owner.deck)
            .any(|p| p.uid == card.uid)
    }

    /// Bids identify the public contest through both responses and the result.
    /// Even a temporary grant to the Runner's HQ view cannot identify its source.
    pub fn contest_handle(&self, card: &Piece) -> String {
        if self.anonymous_contest(card) {
            "access".into()
        } else {
            self.handle(card)
        }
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
        &self.this_turn.archives_revealed
    }
    pub fn corp_revealed_this_turn(&self) -> bool {
        self.this_turn.corp_revealed == Some(self.serial)
    }
    pub fn start_answer(&self) -> Option<&crate::start::Answer> {
        self.start_answer.as_deref()
    }
}
