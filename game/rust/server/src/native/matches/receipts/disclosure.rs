//! A private journal source is never presentation data. Decide which part
//! of this invocation the audience may see before building a message, event,
//! action, receipt or result. Only an authorized copy can own an action.
use super::super::events::Audience;
use super::{
    Anchors, Cause, Events, Game, JournalEntry, Link, Occurrence, Receipt, Side, Source, Value,
    Writer, json, unannounced_rez,
};
use trace7_live::manual::{
    CounterPurpose, Origin, PrintId,
    view::{identity_title, printed_title},
};

mod resource;
mod stats;
mod subject;
pub(super) use stats::StatField;
#[cfg(test)]
mod tests;

/// Only this module can request a wire handle from the event index.
/// The grant names one slot and cannot be substituted for another.
pub(in super::super) struct HandleGrant(u64);

impl HandleGrant {
    pub(in super::super) fn key(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy)]
pub(in super::super) struct Disclosure<'a> {
    source: Visible<'a>,
    // A public self-trash may name a caption without announcing the
    // physical slot or attributing previous events to that print.
    caption_only: Option<PrintId>,
}

#[derive(Clone, Copy)]
enum Visible<'a> {
    Hidden,
    Print(PrintId),
    Copy {
        card: Source,
        uid: &'a str,
        face: u8,
        action: Option<Action>,
    },
}

#[derive(Clone, Copy)]
struct Action {
    invocation: u64,
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    Ability,
    Play(Option<Link>),
    Subroutine(Option<Link>),
}

/// A renderable action requires the invocation and the exact authorized
/// handle from one disclosure. No caller supplies the source separately.
#[derive(Clone, Copy)]
pub(super) struct Activation<'a> {
    print: PrintId,
    uid: &'a str,
    action: Action,
}

impl Activation<'_> {
    // A play can pay for or affect another card. Its action remains
    // visible, but only its own disclosed copy can point to that play.
    pub(super) fn link_play(self, cause: &mut Value, play: Link, game: &Game) {
        if matches!(self.action.kind, Kind::Play(_))
            && cause["kind"] == "card"
            && cause["id"] == self.print.name()
            && cause["uid"] == self.uid
            && cause.get("playEvent").is_none()
            && cause.get("playAt").is_none()
        {
            cause["playEvent"] = play.reference(game);
        }
    }

    pub(super) fn render(self, game: &Game) -> Value {
        let kind = match self.action.kind {
            Kind::Ability => "ability",
            Kind::Play(_) => "play",
            Kind::Subroutine(_) => "subroutine",
        };
        json!({"kind":kind,"key":game.journal_action(self.action.invocation),"id":self.print.name(),"uid":self.uid})
    }
}

impl<'a> Disclosure<'a> {
    fn hidden() -> Self {
        Self {
            source: Visible::Hidden,
            caption_only: None,
        }
    }

    fn printed(print: PrintId) -> Self {
        Self {
            source: Visible::Print(print),
            caption_only: None,
        }
    }

    fn known(card: Source, uid: &'a str) -> Self {
        Self {
            source: Visible::Copy {
                card,
                uid,
                face: 0,
                action: None,
            },
            caption_only: None,
        }
    }

    fn with_face(mut self, value: u8) -> Self {
        if let Visible::Copy { ref mut face, .. } = self.source {
            *face = value;
        }
        self
    }

    fn copy(self) -> Option<Source> {
        match self.source {
            Visible::Copy { card, .. } => Some(card),
            _ => None,
        }
    }

    /// Exact physical match. Never use the weaker caption comparison to
    /// authorize a copy, an action or a handle.
    pub(in super::super) fn identifies(self, card: Source) -> bool {
        self.copy() == Some(card)
    }

    pub(super) fn identity(self, game: &Game) -> bool {
        self.copy()
            .is_some_and(|card| game.player(card.print.card().side).identity.uid == card.uid)
    }

    /// For caption de-duplication only. A title without a physical copy
    /// cannot distinguish between two copies of the same print.
    pub(in super::super) fn same(self, card: Source) -> bool {
        self.copy()
            .map_or_else(|| self.print() == Some(card.print), |s| s.uid == card.uid)
    }

    pub(in super::super) fn same_handle(self, card: Source) -> bool {
        self.copy().map_or_else(
            || self.print() == Some(card.print),
            |s| s.handle == card.handle,
        )
    }

    pub(in super::super) fn uid(self) -> Option<&'a str> {
        match self.source {
            Visible::Copy { uid, .. } => Some(uid),
            _ => None,
        }
    }

    pub(in super::super) fn print(self) -> Option<PrintId> {
        match self.source {
            Visible::Print(print) => Some(print),
            Visible::Copy { card, .. } => Some(card.print),
            Visible::Hidden => None,
        }
    }

    pub(in super::super) fn caption(self) -> Option<PrintId> {
        self.print().or(self.caption_only)
    }

    pub(in super::super) fn title(self) -> Option<Value> {
        match self.source {
            Visible::Copy { card, face, .. } if face != 0 => Some(identity_title(card.print, face)),
            _ => self.print().map(printed_title),
        }
    }

    pub(super) fn activation(self) -> Option<Activation<'a>> {
        let Visible::Copy {
            card,
            uid,
            action: Some(action),
            ..
        } = self.source
        else {
            return None;
        };
        Some(Activation {
            print: card.print,
            uid,
            action,
        })
    }

    pub(in super::super) fn action(self, game: &Game) -> Option<Value> {
        self.activation().map(|action| action.render(game))
    }

    pub(in super::super) fn cause(self) -> Value {
        match self.source {
            Visible::Hidden => json!({"kind":"hidden"}),
            Visible::Print(print) => json!({"kind":"card","id":print.name()}),
            Visible::Copy {
                card, uid, face, ..
            } => {
                let mut cause = json!({"kind":"card","id":card.print.name(),"uid":uid});
                if face != 0 {
                    cause["face"] = face.into();
                }
                cause
            }
        }
    }

    fn kind(self) -> Option<Kind> {
        match self.source {
            Visible::Copy { action, .. } => action.map(|a| a.kind),
            _ => None,
        }
    }

    pub(in super::super) fn linked_cause(self, game: &Game) -> Value {
        match self.kind() {
            Some(Kind::Subroutine(Some(parent))) => parent.cause(game),
            Some(Kind::Play(Some(play))) => {
                let mut cause = self.cause();
                cause["playEvent"] = play.reference(game);
                cause
            }
            _ => self.cause(),
        }
    }

    pub(super) fn caption_cause(self) -> Value {
        match self.caption_only {
            Some(print) => Self::printed(print).cause(),
            None => self.cause(),
        }
    }

    pub(super) fn play_anchor(self) -> Option<Link> {
        match self.kind() {
            Some(Kind::Play(link)) => link,
            _ => None,
        }
    }
}

impl Audience {
    pub(super) fn knows(self, viewer: Side, knows: impl Fn(Side) -> bool) -> bool {
        match self {
            Self::Player => knows(viewer),
            Self::Public => knows(Side::Corp) && knows(Side::Runner),
            Self::Omniscient => knows(Side::Corp) || knows(Side::Runner),
        }
    }
}

impl Anchors {
    /// A hit and the result it causes have the same disclosure boundary.
    /// An attempted draw can end the game without creating a draw event.
    pub(super) fn disclose<'a>(
        &self,
        game: &Game,
        events: &'a Events<'_>,
        viewer: Side,
        origin: Origin,
        entry: Option<&JournalEntry>,
    ) -> Disclosure<'a> {
        let Some(card) = origin.cause.source() else {
            return Disclosure::hidden();
        };
        if let Some(e) = entry {
            if e.origin != origin
                || matches!(e.fact, Occurrence::Trace(t) if t.anonymous)
                || matches!(e.fact, Occurrence::Psi(p) if p.anonymous)
            {
                return Disclosure::hidden();
            }
            // Neither a later announcement nor a public trash discloses
            // the private copy used for a payment or a closing balance.
            let private_bank = matches!(e.fact, Occurrence::Counter {
                card: bank, purpose: Some(CounterPurpose::PrivateBalance), ..
            } if bank == card);
            if private_bank
                || matches!(origin.cause, Cause::Card(_)) && unannounced_rez(e).is_some()
            {
                return if events.audience.discloses(viewer, card.print.card().side) {
                    Disclosure::printed(card.print)
                } else {
                    Disclosure::hidden()
                };
            }
            // A post-play click change cites a former instruction. A
            // later appearance of the same card cannot announce it anew.
            if matches!(origin.cause, Cause::PrintOnly(_))
                && matches!(e.fact, Occurrence::Clicks { .. })
                && !events.audience.discloses(viewer, card.print.card().side)
            {
                return Disclosure::hidden();
            }
        }
        let link = self
            .active
            .get(&Receipt::Invocation(origin.invocation))
            .copied();
        // An earlier public activation or a temporary encounter must
        // match this invocation / exact receipt, never just a print.
        let announced = link.is_some()
            && matches!(
                origin.cause,
                Cause::Play(_) | Cause::Subroutine(_) | Cause::Card(_)
            );
        let fired = matches!(origin.cause, Cause::Subroutine(_))
            && entry.is_some_and(|e| {
                game.cascades()
                    .any(|c| c.ice == card && c.rows.iter().any(|r| r.receipt == Some(e.id)))
            });
        if !announced
            && !fired
            && !events.audience.knows(viewer, |side| match entry {
                Some(e) => events.knows_entry(side, e),
                None => events.knows_origin(side, origin),
            })
        {
            let mut hidden = Disclosure::hidden();
            if matches!(origin.cause, Cause::Card(_)) && self.titles.contains(&origin.invocation) {
                hidden.caption_only = Some(card.print);
            }
            return hidden;
        }
        // Defend the boundary even when an emitter omitted PrintOnly.
        // An actual play or firing can announce the copy. Otherwise an
        // HQ or grip reference is at most a name, even for its owner.
        let playing = entry.is_some_and(|e| {
            matches!((origin.cause, &e.fact),
                (Cause::Play(source), Occurrence::Played { card: played, .. }) if source == *played)
        });
        if !announced && !fired && !playing && !origin.public_slot && events.hand_slot(card) {
            return Disclosure::printed(card.print);
        }
        Disclosure::authorized(
            card,
            events.handle(HandleGrant(card.handle)),
            origin,
            link,
            entry,
        )
    }
}

impl<'a> Disclosure<'a> {
    fn authorized(
        card: Source,
        uid: &'a str,
        origin: Origin,
        link: Option<Link>,
        entry: Option<&JournalEntry>,
    ) -> Self {
        // No anchor, subsequent reveal, or privileged viewer may turn a
        // print-only effect into a copy. Only these installed access facts
        // identify a physical source.
        let kind = match origin.cause {
            Cause::Rule(_) => return Disclosure::hidden(),
            Cause::PrintOnly(_) | Cause::Expend(_) => return Disclosure::printed(card.print),
            Cause::Access { .. }
                if !entry.is_some_and(|e| {
                    matches!(e.fact, Occurrence::Psi(p) if !p.anonymous && p.source == card)
                        || matches!(
                            e.fact,
                            Occurrence::Damage {
                                installed_source: true,
                                ..
                            }
                        )
                }) =>
            {
                return Disclosure::printed(card.print);
            }
            Cause::Access { .. } | Cause::CardOnly(_) => None,
            Cause::Card(_)
                if entry.is_some_and(|e| {
                    matches!(e.fact,
                Occurrence::Rezzed { card: target, .. } if target.uid == card.uid)
                }) =>
            {
                None
            }
            Cause::Card(_) => Some(Kind::Ability),
            Cause::Play(_) => Some(Kind::Play(link)),
            Cause::Subroutine(_) => Some(Kind::Subroutine(link)),
        };
        Disclosure {
            source: Visible::Copy {
                card,
                uid,
                face: origin.face,
                action: kind.map(|kind| Action {
                    kind,
                    invocation: origin.invocation,
                }),
            },
            caption_only: None,
        }
    }
}

impl<'a> Writer<'a> {
    fn uid(&self, card: Source) -> &'a str {
        self.events.handle(HandleGrant(card.handle))
    }

    pub(in super::super) fn public_uid(&self, card: Source) -> Option<&'a str> {
        if self.events.hand_slot(card) {
            return None;
        }
        super::super::SIDES
            .into_iter()
            .all(|side| self.events.known(side, card))
            .then(|| self.uid(card))
    }

    pub(super) fn host_cause(&self, entry: &JournalEntry) -> Option<Value> {
        let (Occurrence::HostedFaceup { host, .. } | Occurrence::HostedFacedown { host, .. }) =
            entry.fact
        else {
            return None;
        };
        if entry.origin.cause.source() == Some(host) {
            return None;
        }
        Some(Disclosure::known(host, self.subject_uid(entry, host)?).cause())
    }

    pub(in super::super) fn disclosure(&self, entry: &JournalEntry) -> Disclosure<'a> {
        self.report
            .links
            .disclose(self.g, self.events, self.seat, entry.origin, Some(entry))
    }

    fn known_to_viewer(&self, card: Source) -> Disclosure<'a> {
        if self
            .events
            .audience
            .knows(self.seat, |side| self.events.known(side, card))
        {
            if self.events.hand_slot(card) {
                Disclosure::printed(card.print)
            } else {
                Disclosure::known(card, self.uid(card))
            }
        } else {
            Disclosure::hidden()
        }
    }

    /// A physical placement identifies the slot that supplied the
    /// counters. It grants no authority to attribute an invocation or link
    /// another event, even if that slot's printed name is now public.
    pub(super) fn placement_slot(&self, entry: &JournalEntry) -> Option<Value> {
        let (card, public) = match entry.fact {
            Occurrence::AdvancementMoved {
                from, from_public, ..
            } => (
                from,
                from_public.unwrap_or_else(|| self.public_uid(from).is_some()),
            ),
            Occurrence::Counter {
                kind: super::CounterKind::Advancement,
                purpose: Some(CounterPurpose::Placement { public }),
                ..
            } => (entry.origin.cause.source()?, public),
            _ => return None,
        };
        let mut slot = json!({"uid":self.uid(card)});
        if public || self.has_view(card.print.card().side) {
            slot["id"] = card.print.name().into();
        }
        Some(slot)
    }

    /// A prevention explicitly announces the interrupting copy, even
    /// when the inherited cause is only a title (e.g. a buyout during an
    /// access). That receipt is not an announcement of its parent action.
    pub(in super::super) fn prevention_subject(&self, entry: &JournalEntry) -> Disclosure<'a> {
        let card = match entry.fact {
            Occurrence::DamagePrevented(receipt) => receipt.card,
            Occurrence::EncounterAbilityPrevented { card, .. }
            | Occurrence::RunEndPrevented { card, .. } => card,
            _ => return Disclosure::hidden(),
        };
        if entry.origin.cause.source() == Some(card) && entry.origin.cause.print_only() {
            return self.disclosure(entry);
        }
        if self.events.hand_slot(card) && self.disclosure(entry).copy() != Some(card) {
            return self.known_to_viewer(card);
        }
        Disclosure::known(card, self.uid(card))
    }

    /// An ability placing counters can name its own public source but
    /// cannot expose another installed copy with the same print.
    pub(in super::super) fn counter_source(
        &self,
        entry: &JournalEntry,
        target: Source,
    ) -> Option<PrintId> {
        let source = self.disclosure(entry).copy()?;
        (source.uid != target.uid
            && (entry.origin.public_slot || self.public_uid(source).is_some()))
        .then_some(source.print)
    }

    /// A reminder may repeat an instruction, but cannot introduce a
    /// previously undisclosed installation or action.
    pub(super) fn reminder_disclosure(&self, entry: &JournalEntry) -> Disclosure<'a> {
        let d = self.disclosure(entry);
        if let Some(card) = d.copy()
            && matches!(entry.origin.cause, Cause::Card(_))
            && !entry.origin.public_slot
            && self.public_uid(card).is_none()
        {
            return Disclosure::printed(card.print);
        }
        d
    }

    /// Nested effects may cite a play or firing only when its announcement
    /// was already visible to this audience.
    pub(in super::super) fn play_grant(&self, origin: Origin) -> Option<(PrintId, Value, Value)> {
        let d = self
            .report
            .links
            .disclose(self.g, self.events, self.seat, origin, None);
        if matches!(d.kind(), Some(Kind::Play(None) | Kind::Subroutine(None))) {
            return None;
        }
        Some((d.print()?, d.linked_cause(self.g), d.action(self.g)?))
    }
}
