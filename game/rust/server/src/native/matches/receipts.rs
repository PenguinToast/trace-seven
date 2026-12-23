//! The journal is private. Build viewer-local caption and event ordinals
//! together. Only a disclosed print and the exact opaque handle of its
//! occurrence may give a receipt a name, action key or copy reference.
use super::{Side, events::Events};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use trace7_live::manual::{
    Cause, CounterKind, Game, JournalEntry, Occurrence, PaymentReason, Rule, Source,
};
use trace7_live::manual::{EventId, Receipt};

pub(super) mod archives;
mod bank;
mod outcome;
pub(super) mod stats;
mod toll;
fn card_cause(origin: trace7_live::manual::Origin, card: Source, uid: &str) -> Value {
    if origin.cause.print_only() {
        return json!({"kind":"card","id":card.print.name()});
    }
    let mut cause = json!({"kind":"card","id":card.print.name(),"uid":uid});
    if origin.face != 0 && origin.cause.source() == Some(card) {
        cause["face"] = origin.face.into();
    }
    cause
}

// A payment or tag cost resolved before this copy was announced. Its
// name is private to the Corp and is never a public ability activation.
// Completed charges use the Rezzed entry instead of the debit.
fn unannounced_rez(entry: &JournalEntry) -> Option<Source> {
    match entry.fact {
        Occurrence::Credits(t) => match t.purpose {
            Some(PaymentReason::Rez(card)) => Some(card),
            _ => None,
        },
        Occurrence::Tags {
            purpose: Some(trace7_live::manual::TagPurpose::Rez),
            ..
        } => entry.origin.cause.source(),
        _ => None,
    }
}

fn pile(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// Private invocation and fact identifiers never leave the authenticated
/// timeline. The corresponding local ordinals are safe only for this seat.
#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Anchors {
    active: BTreeMap<Receipt, Link>,
    /// A public self-trash can reveal an activation's print while the
    /// physical copy in its former zone stays private to the owner.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    titles: BTreeSet<u64>,
    /// Events since this seat's last caption. A private look can start
    /// a new caption for its owner but continue the opponent's offset.
    offset: u64,
}

impl Anchors {
    pub(super) fn empty(seats: &[Self; 2]) -> bool {
        seats
            .iter()
            .all(|a| a.active.is_empty() && a.titles.is_empty() && a.offset == 0)
    }

    fn remaining(&self, game: &Game) -> Self {
        Self {
            active: game
                .pending_receipts()
                .filter_map(|id| self.active.get(&id).map(|link| (id, *link)))
                .collect(),
            titles: self
                .titles
                .iter()
                .copied()
                .filter(|&id| {
                    game.pending_receipts()
                        .any(|key| key == Receipt::Invocation(id))
                })
                .collect(),
            offset: self.offset,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Link {
    id: EventId,
    at: u64,
    ordinal: u64,
}

impl Link {
    fn reference(self, game: &Game) -> Value {
        Value::String(game.journal_event(self.id))
    }
    fn cause(self, game: &Game) -> Value {
        json!({"kind":"event","event":self.reference(game)})
    }
}

/// Counts index rows in one audience's current rendering. Event identity and
/// cause links are independent of these counts.
#[derive(Default, Clone, Copy)]
pub(super) struct Cursor {
    pub(super) logs: u64,
    pub(super) events: u64,
}

/// Delivery metadata is kept outside of seat payloads and saved facts.
pub(super) struct Projection {
    pub(super) cursor: Cursor,
    pub(super) anchors: Anchors,
    pub(super) masked: Vec<usize>,
    pub(super) resources: bool,
    pub(super) sparse: bool,
}

#[derive(Default)]
pub(super) struct Report {
    sparse: bool,
    masked: Vec<usize>,
    links: Anchors,
    start: u64,
    count: u64,
    rows: Vec<Value>,
    events: Vec<Value>,
    board: Vec<Value>,
    resources: Vec<Value>,
    clicks: Vec<Value>,
    stats: Option<Value>,
    advances: Vec<Value>,
    incomplete: bool,
    archives: bool,
}

impl Report {
    pub(super) fn mask_caption(&mut self) {
        self.masked.push(self.rows.len());
    }

    pub(super) fn caption(&mut self, row: Value) {
        self.links.offset = 0;
        self.rows.push(row);
    }

    pub(super) fn into_captions(self) -> Vec<Value> {
        self.rows
    }

    pub(super) fn write(self, game: &Game, view: &mut Value) -> Projection {
        let anchors = self.links.remaining(game);
        // A paused firing keeps its original seat-local receipt. Never
        // send the journal's internal ordinal as a viewer's log index.
        if let Some(rows) = view.get_mut("cascades").and_then(Value::as_array_mut) {
            for row in rows {
                if let Some(firing) = game
                    .cascades()
                    .find(|cascade| row["seq"] == cascade.seq)
                    .and_then(|cascade| cascade.firing)
                    && let Some(link) = self.links.active.get(&Receipt::Event(firing.id))
                {
                    row["owner"] = link.at.into();
                    row["event"] = link.reference(game);
                }
            }
        }
        // Without the full stat interval, click changes only explain an
        // identified multi-click source. A private cost alone has no such
        // explanation, even when the acting seat can still see the card.
        if !self.clicks.is_empty()
            && (self.stats.is_some() || self.clicks.iter().any(|row| row.get("source").is_some()))
        {
            view["clickChanges"] = Value::Array(self.clicks);
        }
        if let Some(stats) = self.stats {
            view["statChanges"] = stats;
        }
        let resources = !self.resources.is_empty();
        let cursor = Cursor {
            logs: self.start + self.rows.len() as u64,
            events: self.count + self.events.len() as u64,
        };
        view["logCount"] = cursor.logs.into();
        view["eventCount"] = cursor.events.into();
        view["log"] = Value::Array(self.rows.iter().map(|r| r["raw"].clone()).collect());
        view["logMessages"] = Value::Array(self.rows);
        view["events"] = Value::Array(self.events);
        for (field, rows) in [
            ("boardReceipts", self.board),
            ("resources", self.resources),
            ("advancements", self.advances),
        ] {
            if !rows.is_empty() {
                view[field] = Value::Array(rows);
            }
        }
        if !self.incomplete {
            view["receipts"] = true.into();
        }
        if self.archives {
            archives::append(view);
        }
        Projection {
            cursor,
            anchors,
            masked: self.masked,
            sparse: self.sparse,
            resources,
        }
    }
}

pub(super) fn title(card: Source) -> Value {
    trace7_live::manual::view::printed_title(card.print)
}

pub(super) fn rule(name: &str) -> Value {
    json!({"kind":"rule","rule":name})
}

pub(super) struct Writer<'a> {
    events: &'a Events<'a>,
    g: &'a Game,
    seat: Side,
    pub(super) report: Report,
    command: &'a str,
    current: Option<Link>,
    claimed_click: bool,
    action: Option<Value>,
}

impl<'a> Writer<'a> {
    pub(super) fn new(g: &'a Game, kind: &'a str, events: &'a Events<'a>, side: Side) -> Self {
        let i = side as usize;
        Self {
            events,
            g,
            seat: side,
            command: kind,
            current: None,
            claimed_click: false,
            action: None,
            report: Report {
                links: events.anchors[i].clone(),
                start: events.log[i],
                count: events.counts[i],
                ..Report::default()
            },
        }
    }

    /// Private arguments of a shared row do not change either seat's cursor.
    pub(super) fn has_view(&self, owner: Side) -> bool {
        self.events.audience.discloses(self.seat, owner)
    }

    /// A completely private row is absent from the other seat's stream.
    /// Register the split even if the two seats happen to end with the
    /// same number of rows after multiple private instructions.
    pub(super) fn discloses(&mut self, owner: Side) -> bool {
        self.report.sparse = true;
        self.has_view(owner)
    }

    /// Removal can replace the trash destination even if a subsequent
    /// effect immediately moves the card again. Match the actual parent
    /// event and physical copy, independent of printed title or adjacency.
    pub(super) fn removed_on_trash(&self, trash: EventId, card: Source) -> bool {
        self.events.journal.iter().any(|e| {
            e.parent == Some(trash)
                && matches!(e.fact, Occurrence::Removed { card: removed, public: true, .. }
                    if removed.uid == card.uid)
        })
    }

    /// An interrupted replacement can resolve in a later frame. A card
    /// becoming public now never discloses an earlier private event.
    pub(super) fn parent_cause(&self, entry: &JournalEntry) -> Option<Value> {
        self.report
            .links
            .active
            .get(&Receipt::Event(entry.parent?))
            .map(|parent| parent.cause(self.g))
    }

    pub(super) fn public_swap(&self, previous: Source) -> bool {
        self.events.journal.iter().any(
            |e| matches!(e.fact,Occurrence::Installed{swap:Some((old,true)),..} if previous==old),
        )
    }
    pub(super) fn uid(&self, card: Source) -> &'a str {
        self.events.handle(card)
    }
    pub(super) fn named(&self, card: Source) -> Option<&'a str> {
        let uid = self.uid(card);
        self.events.known(self.seat, card).then_some(uid)
    }
    pub(super) fn public_uid(&self, card: Source) -> Option<&'a str> {
        let uid = self.uid(card);
        super::SIDES
            .into_iter()
            .all(|side| self.events.known(side, card))
            .then_some(uid)
    }
    pub(super) fn visible_slot(&self, card: Source) -> bool {
        self.events.installed(self.seat, card)
    }
    pub(super) fn stayed_rezzed(&self, card: Source) -> bool {
        self.events.stayed_rezzed(self.seat, card)
    }
    /// Access costs use the card's audience at authorization. A later zone
    /// change cannot grant access to a concealed payment or hide a public one.
    pub(super) fn access_cost(&mut self, entry: &JournalEntry) -> Option<Source> {
        let Occurrence::Credits(t) = entry.fact else {
            return None;
        };
        let Some(PaymentReason::Steal { card, public } | PaymentReason::Trash { card, public }) =
            t.purpose
        else {
            return None;
        };
        (public || self.discloses(Side::Runner)).then_some(card)
    }

    /// A nested play receives its own action key. The granting action and
    /// cause remain visible only with a seat-local anchor or known copy.
    pub(super) fn play_grant(
        &self,
        origin: trace7_live::manual::Origin,
    ) -> Option<(Source, Value, Value)> {
        let card = origin.cause.source()?;
        let previous = self
            .report
            .links
            .active
            .get(&Receipt::Invocation(origin.invocation));
        if previous.is_none() && !self.events.knows_origin(self.seat, origin) {
            return None;
        }
        let uid = self.uid(card);
        let action = outcome::action(self.g, origin, uid)?;
        let mut cause = card_cause(origin, card, uid);
        match origin.cause {
            Cause::Play(_) => cause["playEvent"] = previous?.reference(self.g),
            Cause::Subroutine(_) => cause = previous?.cause(self.g),
            Cause::Card(_) => {}
            _ => return None,
        }
        Some((card, cause, action))
    }

    pub(super) fn origin(&self, entry: &JournalEntry) -> Option<Source> {
        if matches!(entry.fact, Occurrence::Trace(t) if t.anonymous)
            || matches!(entry.fact, Occurrence::Psi(p) if p.anonymous)
        {
            return None;
        }
        let card = entry.origin.cause.source()?;
        // The private play key was only anchored if this viewer saw the
        // exact physical copy. It survives that copy leaving play.
        let announced = matches!(
            entry.origin.cause,
            Cause::Play(_) | Cause::Subroutine(_) | Cause::Card(_)
        ) && self
            .report
            .links
            .active
            .contains_key(&Receipt::Invocation(entry.origin.invocation));
        // A temporary encounter can start and end between two frames.
        // Only the exact public firing, never its original deck copy, may
        // authorize this otherwise absent source.
        let fired = matches!(entry.origin.cause, Cause::Subroutine(_))
            && self
                .g
                .cascades()
                .any(|c| c.ice == card && c.rows.iter().any(|r| r.receipt == Some(entry.id)));
        (announced || fired || self.events.knows_origin(self.seat, entry.origin)).then_some(card)
    }
    /// Caption and discount labels may name a printed source even when
    /// neither a historical handle nor a copy-specific link can be shown.
    pub(super) fn caption_origin(&self, entry: &JournalEntry) -> Option<Source> {
        self.origin(entry).or_else(|| {
            self.report
                .links
                .titles
                .contains(&entry.origin.invocation)
                .then(|| entry.origin.cause.source())
                .flatten()
        })
    }

    pub(super) fn clicks(&mut self) {
        for c in self.events.clicks {
            let mut row = json!({"side":c.side, "before":c.before,"amount":c.amount});
            if let Some(card) = c.source
                && let Some(uid) = self.public_uid(card)
            {
                row["source"] = json!({"id":card.print.name(),"uid":uid});
            }
            self.report.clicks.push(row);
        }
    }

    pub(super) fn partial(&mut self) {
        self.report.incomplete = true;
    }
    pub(super) fn flipped(&mut self) {
        self.report.archives = true;
    }

    pub(super) fn record(&mut self, entry: &JournalEntry, row: Value, event: Value) {
        self.append(entry.id, Some(entry), Some(row), event);
    }

    /// A board movement advances the event cursor without consuming a caption.
    pub(super) fn silent(&mut self, entry: &JournalEntry, event: Value) {
        self.append(entry.id, Some(entry), None, event);
    }

    /// A peek discloses only the count, without the private action or log.
    pub(super) fn peek(&mut self, entry: &JournalEntry, side: Side, deck: Side, count: usize) {
        self.append(
            entry.id,
            None,
            None,
            json!({"kind":"peek","side":side,"deck":deck,"count":count,"cause":rule("look")}),
        );
    }

    /// A single event can own several visible log entries. These use the
    /// same authorized action and never consume another event ordinal.
    pub(super) fn annotation(&mut self, mut row: Value) {
        let parent = self.current.expect("annotation requires a recorded event");
        row["cause"] = parent.cause(self.g);
        if let Some(action) = &self.action {
            row["action"] = action.clone();
        }
        self.report.caption(row);
    }

    /// These reminders belong to the issuing instruction but do not own
    /// an event. In particular, a private reminder must never re-anchor
    /// another instruction to an ordinal the opponent did not observe.
    pub(super) fn reminder(&mut self, entry: &JournalEntry, mut row: Value) {
        if let Some(card) = self.origin(entry) {
            // A print-only reveal can authorize the name for a reminder
            // without disclosing the installed copy or its action handle.
            if matches!(
                entry.origin.cause,
                Cause::PrintOnly(_) | Cause::Expend(_) | Cause::Access(_)
            ) || matches!(entry.origin.cause, Cause::Card(_))
                && !entry.origin.public_slot
                && self.public_uid(card).is_none()
            {
                row["cause"] = json!({"kind":"card","id":card.print.name()});
                self.report.caption(row);
                return;
            }
            let uid = self.uid(card);
            row["cause"] = card_cause(entry.origin, card, uid);
            if let Some(action) = outcome::action(self.g, entry.origin, uid) {
                row["action"] = action;
            }
            if matches!(entry.fact, Occurrence::RunSuccessSuppressed(_))
                && let Some(parent) = entry
                    .parent
                    .and_then(|id| self.report.links.active.get(&Receipt::Event(id)))
            {
                row["cause"] = parent.cause(self.g);
            }
            if matches!(entry.origin.cause, Cause::Subroutine(_))
                && let Some(parent) = self
                    .report
                    .links
                    .active
                    .get(&Receipt::Invocation(entry.origin.invocation))
            {
                row["cause"] = parent.cause(self.g);
            }
            if matches!(entry.origin.cause, Cause::Play(_))
                && let Some(play) = self
                    .report
                    .links
                    .active
                    .get(&Receipt::Invocation(entry.origin.invocation))
            {
                row["cause"]["playEvent"] = play.reference(self.g);
                if matches!(entry.fact, Occurrence::PlayRepeats(_)) {
                    row["playAt"] = play.at.into();
                }
            }
        } else if entry.origin.cause.source().is_some() {
            // A caption for a private play must not expose its anchor or copy.
            row["cause"] = json!({"kind":"hidden"});
        } else if let Some(parent) = entry.parent
            && let Some(link) = self.report.links.active.get(&Receipt::Event(parent))
        {
            row["cause"] = link.cause(self.g);
        }
        self.report.caption(row);
    }

    /// A bank deposit or starting balance belongs to the activation, install, play, rez or score on
    /// this exact copy. Never coalesce a later refill or another copy of
    /// the same print, and retain the loading ability's own action key.
    pub(super) fn initial_balance(&mut self, entry: &JournalEntry) -> bool {
        let Occurrence::Counter { card, kind, .. } = entry.fact else {
            return false;
        };
        let Some(id) = entry.parent else { return false };
        let Ok(index) = self.events.journal.binary_search_by_key(&id, |e| e.id) else {
            return false;
        };
        if !entry.initializes_balance_on(&self.events.journal[index]) {
            return false;
        }
        let Some(&link) = self.report.links.active.get(&Receipt::Event(id)) else {
            return false;
        };
        self.current = Some(link);
        self.report
            .links
            .active
            .insert(Receipt::Event(entry.id), link);
        // The bank identifies the installed card. Its initial balance
        // belongs to the action which installed it, when one was public.
        self.action = self
            .report
            .events
            .get((link.ordinal - self.report.count - 1) as usize)
            .and_then(|e| e.get("action"))
            .cloned()
            .or_else(|| {
                if kind == CounterKind::Credits && self.origin(entry) == Some(card) {
                    outcome::action(self.g, entry.origin, self.uid(card))
                } else {
                    None
                }
            });
        true
    }

    fn append(
        &mut self,
        id: EventId,
        entry: Option<&JournalEntry>,
        row: Option<Value>,
        mut event: Value,
    ) {
        let caption = row.is_some();
        let mut row = row.unwrap_or_default();
        let link = Link {
            id,
            at: self.report.start + self.report.rows.len() as u64 + u64::from(caption),
            ordinal: self.report.count + self.report.events.len() as u64 + 1,
        };
        self.action = None;
        if let Some(entry) = entry {
            if matches!(
                entry.fact,
                Occurrence::ToHand {
                    revealed: true,
                    from: trace7_live::manual::Location::Deck
                        | trace7_live::manual::Location::Resolving,
                    ..
                }
            ) && let Some(previous) = entry
                .parent
                .and_then(|id| self.report.links.active.get(&Receipt::Event(id)))
            {
                event["revealAt"] = previous.at.into();
                event["revealEvent"] = previous.reference(self.g);
            }
            if let Cause::Rule(Rule::TrashResource { target, .. }) = entry.origin.cause
                && let Occurrence::Trash {
                    card, ref from, by, ..
                } = entry.fact
                && let Some(parent) = entry
                    .parent
                    .and_then(|id| self.report.links.active.get(&Receipt::Event(id)))
            {
                // An attachment lost with its host follows that host's
                // trash, without being an additional result of the payment.
                row["cause"] = parent.cause(self.g);
                let role = if card.uid == target.uid {
                    Some("result")
                } else if by == Some(Side::Corp)
                    && card.print.card().side == Side::Corp
                    && matches!(from, trace7_live::manual::Location::Hand)
                {
                    Some("cost")
                } else {
                    None
                };
                if let Some(role) = role {
                    event["owner"] = parent.at.into();
                    event["role"] = role.into();
                }
            }
            let invocation = entry.origin.invocation;
            if let Cause::Card(source) = entry.origin.cause
                && matches!(entry.fact,Occurrence::Trash{card,faceup:true,..} if card==source)
            {
                self.report.links.titles.insert(invocation);
            }
            let cause = match entry.origin.cause {
                Cause::Card(card) if unannounced_rez(entry).is_some() => {
                    if self.discloses(Side::Corp) {
                        json!({"kind":"card","id":card.print.name()})
                    } else {
                        json!({"kind":"hidden"})
                    }
                }
                Cause::PrintOnly(_) | Cause::Expend(_) => self.origin(entry).map_or_else(
                    || json!({"kind":"hidden"}),
                    |card| json!({"kind":"card","id":card.print.name()}),
                ),
                // An installed Psi contest publicly identifies that exact
                // copy. An anonymous hand or deck access grants no handle.
                Cause::Access(card)
                    if !matches!(entry.fact, Occurrence::Psi(p) if !p.anonymous && p.source == card)
                        && !matches!(
                            entry.fact,
                            Occurrence::Damage {
                                installed_source: true,
                                ..
                            }
                        ) =>
                {
                    self.origin(entry).map_or_else(
                        || json!({"kind":"hidden"}),
                        |p| json!({"kind":"card","id":p.print.name()}),
                    )
                }
                Cause::Card(_)
                | Cause::CardOnly(_)
                | Cause::Access(_)
                | Cause::Play(_)
                | Cause::Subroutine(_) => {
                    if let Some(card) = self.origin(entry) {
                        let uid = self.uid(card);
                        // Flipping a card announces the purchase. Its on-rez
                        // abilities get separate actions when they resolve.
                        if !matches!(entry.fact,Occurrence::Rezzed{card:target,..} if card.uid==target.uid)
                        {
                            self.action = outcome::action(self.g, entry.origin, uid);
                        }
                        card_cause(entry.origin, card, uid)
                    } else if let Some(card) = self.caption_origin(entry) {
                        json!({"kind":"card","id":card.print.name()})
                    } else {
                        json!({"kind":"hidden"})
                    }
                }
                Cause::Rule(r) => rule(match r {
                    Rule::Action => match entry.fact {
                        Occurrence::Installed { .. } => "install",
                        Occurrence::Draw { .. } => "draw",
                        _ => self.command,
                    },
                    Rule::Install => "install",
                    Rule::Turn | Rule::MandatoryDraw => "turn",
                    Rule::Mulligan | Rule::Setup => "setup",
                    Rule::Access => "access",
                    Rule::AccessTrash => "access-trash",
                    Rule::TrashResource { .. } => "trash-resource",
                    Rule::Run => "run",
                    Rule::JackOut => "jack-out",
                    Rule::RemoveTag { .. } => "remove-tag",
                    Rule::Discard => "discard",
                }),
            };
            // A condition is attached by its own play, but the visible
            // movement belongs to its host. A host's own activation (e.g.
            // storing a card for later) keeps its action and invocation.
            if let Occurrence::HostedFaceup { host, .. } = entry.fact
                && entry.origin.cause.source() != Some(host)
            {
                row["cause"] = json!({"kind":"card","id":host.print.name(),"uid":self.uid(host)});
                self.action = None;
            }
            let explicit = !row["cause"].is_null() || !event["cause"].is_null();
            if row["cause"].is_null() {
                row["cause"] = cause;
            }
            if event["cause"].is_null() {
                event["cause"] = row["cause"].clone();
            }
            if let Some(action) = &self.action {
                row["action"] = action.clone();
                event["action"] = action.clone();
                if let Cause::Subroutine(_) = entry.origin.cause {
                    if matches!(entry.fact, Occurrence::Fired { .. }) {
                        self.report
                            .links
                            .active
                            .insert(Receipt::Invocation(invocation), link);
                    } else if let Some(parent) = self
                        .report
                        .links
                        .active
                        .get(&Receipt::Invocation(invocation))
                    {
                        // The intervening question or earlier effect does
                        // not take ownership of the rest of the instruction.
                        row["cause"] = parent.cause(self.g);
                        event["cause"] = parent.cause(self.g);
                    }
                } else if let Cause::Play(source) = entry.origin.cause {
                    if let Some(previous) = self
                        .report
                        .links
                        .active
                        .get(&Receipt::Invocation(invocation))
                    {
                        // A flip is still the front's instruction, but the
                        // reverse was never played. Only the action carries
                        // that original invocation across the change of face.
                        if !matches!(entry.fact, Occurrence::Flipped(card) if card != source) {
                            row["cause"]["playEvent"] = previous.reference(self.g);
                            event["cause"]["playEvent"] = previous.reference(self.g);
                        }
                        if !caption && let Occurrence::Resolved { by, .. } = entry.fact {
                            let immediate = previous.ordinal > self.report.count;
                            let owner = if immediate {
                                previous
                            } else {
                                by.and_then(|id| self.report.links.active.get(&Receipt::Event(id)))
                                    .unwrap_or(previous)
                            };
                            event["ownerEvent"] = owner.reference(self.g);
                            if !immediate {
                                event["owner"] = owner.at.into();
                            }
                        }
                    } else if matches!(entry.fact, Occurrence::Played { card, .. } if card == source)
                    {
                        self.report
                            .links
                            .active
                            .insert(Receipt::Invocation(invocation), link);
                    }
                }
            } else if !explicit
                && row["cause"]["kind"] == "rule"
                && matches!(
                    entry.origin.cause,
                    Cause::Rule(Rule::Action | Rule::Install)
                )
                && !matches!(
                    entry.fact,
                    Occurrence::Installed { .. } | Occurrence::Draw { .. }
                )
                && let Some(parent) = entry
                    .parent
                    .and_then(|id| self.report.links.active.get(&Receipt::Event(id)))
            {
                row["cause"] = parent.cause(self.g);
                event["cause"] = parent.cause(self.g);
            }
            // A multi-mode ability may return its own public source and
            // ask another question. Keep the originally announced board
            // handle, never the rotated secret hand handle, until it ends.
            if let Cause::Card(source) = entry.origin.cause
                && matches!(entry.fact,Occurrence::Returned{card,public:true,reported:true,..} if card==source)
                && self.named(source).is_some()
            {
                self.report
                    .links
                    .active
                    .insert(Receipt::Invocation(invocation), link);
            }
            // Outcomes identify this particular start even for a card run.
            // An access keeps the public card action when one was present.
            let outcome = entry.fact.outcome_of_run();
            let basic_access = matches!(entry.origin.cause, Cause::Rule(Rule::Run))
                && matches!(
                    entry.fact,
                    Occurrence::Accessed { .. }
                        | Occurrence::RemainingArchives { .. }
                        | Occurrence::Scored {
                            side: Side::Runner,
                            ..
                        }
                );
            if (outcome
                || basic_access
                || Self::reward_draw(entry)
                || matches!(entry.fact, Occurrence::Boost { .. }))
                && let Some(parent) = entry
                    .parent
                    .and_then(|id| self.report.links.active.get(&Receipt::Event(id)))
            {
                row["cause"] = parent.cause(self.g);
                event["cause"] = parent.cause(self.g);
            }
            // The damage event itself is public even if its source is
            // concealed. Its ordinal can explain a lost hand-size point
            // without identifying the originating card or invocation.
            if row["cause"]["kind"] != "hidden"
                || matches!(entry.fact, Occurrence::Damage { .. })
                || self
                    .g
                    .outcome
                    .as_deref()
                    .is_some_and(|result| result.receipt == Some(entry.id))
            {
                self.report
                    .links
                    .active
                    .insert(Receipt::Event(entry.id), link);
            }
        } else if !row["cause"].is_null() {
            event["cause"] = row["cause"].clone();
        }
        event["eventId"] = link.reference(self.g);
        event["at"] = link.at.into();
        self.current = Some(link);
        if caption {
            self.report.caption(row);
        } else {
            self.report.links.offset += 1;
            event["offset"] = self.report.links.offset.into();
        }
        self.report.events.push(event);
    }

    pub(super) fn detail(&mut self, mut detail: Value) {
        let link = self.current.expect("board change has an event");
        detail["at"] = link.at.into();
        detail["event"] = link.reference(self.g);
        if let Some(action) = &self.action {
            detail["action"] = action.clone();
        }
        self.report.board.push(detail);
    }

    pub(super) fn price(&mut self, entry: &JournalEntry) {
        use ModifierChange::Price;
        use trace7_live::manual::{AdditionalRez, ModifierChange, view::printed_title};
        if self.events.modifiers.is_empty()
            || !self
                .report
                .links
                .active
                .contains_key(&Receipt::Event(entry.id))
        {
            return;
        }
        let mut parts = Vec::new();
        let mut totals = None;
        let mut hidden = 0;
        let mut extra = None;
        let mut revealed = Vec::new();
        for &change in self.events.modifiers {
            if let ModifierChange::AdditionalRez {
                receipt,
                base,
                paid,
                cost,
            } = change
                && receipt == entry.id
            {
                totals = Some((base, paid));
                use AdditionalRez::*;
                extra = Some(match cost {
                    Derez(card) => {
                        json!({"key":"Derezzed {card}","args":{"card":printed_title(card)}})
                    }
                    Forfeit(card) => json!({"key":"Forfeit {0}","args":{"0":printed_title(card)}}),
                    ForfeitDiscount { agenda, amount } => {
                        let label = json!({"key":"Forfeit {0}","args":{"0":printed_title(agenda)}});
                        parts.push(json!({"amount":amount,"label":label}));
                        continue;
                    }
                    Trash(card) => json!({"key":"Trash {0}","args":{"0":printed_title(card)}}),
                    RevealTrash(card) => {
                        revealed.push(card);
                        continue;
                    }
                    BadPublicity => json!({"key":"Take 1 bad publicity"}),
                    RemoveTag => json!({"key":"Remove 1 tag"}),
                });
                continue;
            }
            let Price {
                receipt,
                source,
                base,
                paid,
                amount,
            } = change
            else {
                continue;
            };
            if receipt != entry.id {
                continue;
            }
            totals = Some((base, paid));
            // Even the amount and order of undisclosed contributions
            // are private. Only their net effect is part of the price.
            if let Some(source) = source
                && (self.public_uid(source).is_some()
                    // An announced expend identifies the print for the
                    // whole invocation, never the original HQ handle.
                    || matches!(entry.origin.cause, Cause::Play(card) | Cause::Expend(card) if card == source)
                        && self.origin(entry).is_some()
                    || self.report.links.titles.contains(&entry.origin.invocation)
                        && entry.origin.cause.source()==Some(source))
            {
                parts.push(json!({"label":title(source),"amount":amount}));
            } else {
                hidden += amount;
            }
        }
        if let Some((base, paid)) = totals {
            if hidden != 0 {
                parts.push(json!({"label":{"key":"Card ability"},"amount":hidden}));
            }
            let mut detail = json!({"kind":"price","base":base,"paid":paid,"parts":parts});
            if !revealed.is_empty() {
                detail["extra"] = json!({"key":"Reveal and trash {0}","args":{"0":super::transcript::card_list(&revealed)}});
            } else if let Some(extra) = extra {
                detail["extra"] = extra;
            }
            self.detail(detail);
        }
    }

    /// A basic action shares its event with the result. Consume only an
    /// observed debit, once, even if a draw or gain starts more triggers.
    pub(super) fn basic_click(&mut self, entry: &JournalEntry) {
        if !self
            .report
            .links
            .active
            .contains_key(&Receipt::Event(entry.id))
        {
            return;
        }
        if let Occurrence::BottomDrawPending { side } = entry.fact
            && self.command == "draw"
            && !self.claimed_click
            && let Some(change) = self
                .events
                .clicks
                .iter()
                .find(|c| c.side == side && c.amount < 0)
        {
            self.claimed_click = true;
            self.detail(json!({"kind":"clicks","side":side,"amount":change.amount}));
            return;
        }
        let (side, cost) = if let Occurrence::Installed {
            card, click_cost, ..
        } = entry.fact
        {
            if click_cost == 0 {
                return;
            }
            (card.print.card().side, -i16::from(click_cost))
        } else {
            if self.claimed_click {
                return;
            }
            let side = match (self.command, entry.origin.cause, &entry.fact) {
                ("credit", Cause::Rule(Rule::Action), Occurrence::Credits(t)) if t.delta > 0 => {
                    t.side
                }
                ("draw", Cause::Rule(Rule::Action), Occurrence::Draw { side, .. }) => *side,
                ("run", Cause::Rule(Rule::Run | Rule::Action), Occurrence::RunStarted { .. }) => {
                    Side::Runner
                }
                (
                    "advance",
                    Cause::Rule(Rule::Action),
                    Occurrence::Counter {
                        kind: CounterKind::Advancement,
                        delta: 1,
                        ..
                    },
                ) => Side::Corp,
                _ => return,
            };
            let Some(change) = self
                .events
                .clicks
                .iter()
                .find(|c| c.side == side && c.amount < 0)
            else {
                return;
            };
            self.claimed_click = true;
            (side, change.amount)
        };
        self.detail(json!({"kind":"clickCost","side":side,"amount":cost}));
    }

    pub(super) fn placement(&mut self, entry: &JournalEntry, uid: &str, n: i16) {
        let mut row = json!({"uid":uid,"amount":n});
        let donor = match entry.fact {
            Occurrence::AdvancementMoved { from, .. } => Some(from),
            Occurrence::Counter {
                purpose: Some(trace7_live::manual::CounterPurpose::Advance),
                ..
            } => {
                let debit = self.parent_of(entry).and_then(|e| match e.fact {
                    Occurrence::Credits(payment) if payment.is_payment() => Some(payment.pool),
                    _ => None,
                });
                match debit {
                    Some(trace7_live::manual::Pool::Credits) => row["source"] = "pool".into(),
                    Some(trace7_live::manual::Pool::Hosted { card, .. })
                        if self.named(card).is_some() =>
                    {
                        row["source"] = json!({"uid":self.uid(card),"id":card.print.name()});
                    }
                    _ => {}
                }
                self.report.advances.push(row);
                return;
            }
            _ => None,
        };
        if donor.is_none()
            && let Some(action) = &self.action
        {
            row["source"] = json!({"uid":action["uid"],"id":action["id"]});
        } else if let Some(card) = donor.or_else(|| entry.origin.cause.source())
            && self.visible_slot(card)
        {
            // A hidden root's installed handle may be public even when
            // the print is not. Do not identify the card from its effect.
            row["source"] = json!({"uid":self.uid(card)});
            if self.named(card).is_some() {
                row["source"]["id"] = card.print.name().into();
            }
        }
        self.report.advances.push(row);
    }

    fn pending_payment(&self, row: &mut Value, entry: &JournalEntry, source: Option<Source>) {
        let Some(card) = source else {
            row["cause"] = json!({"kind":"hidden"});
            return;
        };
        let uid = self.uid(card);
        let mut cause = card_cause(entry.origin, card, uid);
        if let Some(link) = self
            .report
            .links
            .active
            .get(&Receipt::Invocation(entry.origin.invocation))
        {
            match entry.origin.cause {
                Cause::Play(_) => cause["playEvent"] = link.reference(self.g),
                Cause::Subroutine(_) => cause = link.cause(self.g),
                _ => (),
            }
        }
        row["cause"] = cause;
        if let Some(action) = outcome::action(self.g, entry.origin, uid) {
            row["action"] = action;
        }
    }

    /// A debit can precede another cost of the same play. Bind it to
    /// the announcement without moving it past those later transactions.
    pub(super) fn resource_count(&self) -> usize {
        self.report.resources.len()
    }
    pub(super) fn funding_receipt(&self) -> Option<Link> {
        self.current
    }

    pub(super) fn link_funding(&mut self, funding: Link) {
        if let Some(row) = self.report.resources.last_mut() {
            row["fundingAt"] = funding.at.into();
            row["fundingEvent"] = funding.reference(self.g);
        }
    }

    pub(super) fn funding_without_target(&mut self, funding: Link) {
        self.link_funding(funding);
        let row = self
            .report
            .resources
            .last_mut()
            .expect("funded break payment");
        row["owner"] = funding.at.into();
        row["cause"] = funding.cause(self.g);
    }

    pub(super) fn place_payment(&mut self, index: usize) {
        self.report.resources[index..].rotate_right(1);
    }
    pub(super) fn pending_play_charge(&self, entry: &JournalEntry) -> bool {
        matches!(entry.fact,Occurrence::Credits(t) if t.is_payment() && t.purpose.is_none())
            && matches!(entry.origin.cause, Cause::Play(_))
            && !self
                .report
                .links
                .active
                .contains_key(&Receipt::Invocation(entry.origin.invocation))
    }
    pub(super) fn unnamed_gain(entry: &JournalEntry) -> bool {
        matches!(entry.fact,Occurrence::Credits(t) if t.delta>0)
            && matches!(entry.origin.cause, Cause::PrintOnly(_))
    }

    /// A direct grant can include a subsequent draw. Its explicit link
    /// identifies the reward, even if another effect interrupted the draw.
    pub(super) fn reward_draw(entry: &JournalEntry) -> bool {
        matches!(entry.fact, Occurrence::Draw { .. })
            && matches!(entry.origin.cause, Cause::CardOnly(_))
            && entry.parent.is_some()
    }

    pub(super) fn system_reward(&self, entry: &JournalEntry) -> Option<Source> {
        if !matches!(entry.fact, Occurrence::Credits(t) if t.delta > 0)
            || !matches!(entry.origin.cause, Cause::CardOnly(_))
        {
            return None;
        }
        let card = self.origin(entry)?;
        trace7_live::manual::cards::definition(card.print)?.system?;
        Some(card)
    }

    pub(super) fn resource(
        &mut self,
        entry: &JournalEntry,
        side: Side,
        kind: &str,
        amount: i32,
        bank: Option<Source>,
        payment: bool,
    ) {
        let mut row = json!({"side":side,"kind":kind,"amount":amount});
        let toll = self.run_toll(entry);
        let rez = unannounced_rez(entry);
        let source = match entry.fact {
            Occurrence::RunStarted { .. } | Occurrence::RunCreditsExpired(_) => None,
            _ if rez.is_some() => rez.filter(|_| self.discloses(Side::Corp)),
            // The rez announces its own print, even when a nested effect
            // derezzes it before the next frame. Keep the grantor as action.
            Occurrence::Rezzed { card, .. } if payment => Some(card),
            Occurrence::Installed { card, .. } if payment => {
                (card.print.card().side == Side::Runner || self.discloses(Side::Corp))
                    .then(|| self.named(card).map(|_| card))
                    .flatten()
            }
            Occurrence::Credits(t)
                if matches!(
                    t.purpose,
                    Some(PaymentReason::Steal { .. } | PaymentReason::Trash { .. })
                ) =>
            {
                self.access_cost(entry)
            }
            _ => self.origin(entry),
        };
        if payment {
            row["reason"] = "paid".into();
        }
        if payment && rez.is_some() {
            row["owner"] = "payment".into();
            row["cause"] = source.map_or_else(
                || json!({"kind":"hidden"}),
                |card| json!({"kind":"card","id":card.print.name()}),
            );
        } else if self.pending_play_charge(entry) {
            // The extra cost ended the game or interrupted the play.
            // The payer knows the print that left their hand, but neither
            // seat has an announced action or a public handle yet.
            row["owner"] = "payment".into();
            row["cause"] = match source {
                Some(card) if card.print.card().side == self.seat => {
                    json!({"kind":"card","id":card.print.name()})
                }
                _ => json!({"kind":"hidden"}),
            };
        } else if matches!(
            entry.fact,
            Occurrence::Counter {
                kind: CounterKind::Credits,
                ..
            }
        ) && self.current.is_none()
        {
            // A play may add to its reserve without a new log entry.
            row["owner"] = "bank".into();
            self.pending_payment(&mut row, entry, source);
        } else if Self::unnamed_gain(entry) {
            row["owner"] = "unannounced".into();
            row["cause"] = source.map_or_else(
                || json!({"kind":"hidden"}),
                |card| json!({"kind":"card","id":card.print.name()}),
            );
        } else if matches!(entry.fact, Occurrence::Credits(t) if t.purpose.is_some_and(PaymentReason::included))
        {
            // A bid or break can pause before its result. No log slot
            // or event has been consumed for this payment yet.
            row["owner"] = "payment".into();
            self.pending_payment(&mut row, entry, source);
        } else {
            let link = self.current.expect("resource movement has an event");
            row["cause"] = link.cause(self.g);
            row["owner"] = link.at.into();
            if let Some(action) = &self.action {
                row["action"] = action.clone();
            }
        }
        if let Some(toll) = toll {
            toll.label(self.g, &mut row);
        } else if let Some(card) = self.system_reward(entry) {
            let name = card.print.card().title.as_str();
            row["activation"] = "system".into();
            row["sourceMessage"] = json!({"key":name});
            row["source"] = name.into();
        } else if let Some(card) = source {
            if matches!(entry.fact, Occurrence::Credits(t) if t.purpose == Some(PaymentReason::Refund))
            {
                row["activation"] = "refund".into();
            }
            row["sourceMessage"] = title(card);
            row["source"] = card.print.card().title.as_str().into();
            row["sourceId"] = card.print.name().into();
            if self.g.player(card.print.card().side).identity.uid == card.uid {
                row["identity"] = card.print.name().into();
            }
            // Tag and bad-publicity changes refer to the public slot at
            // activation, even if the card trashed itself to pay the cost.
            // A linked payout identifies its public account even in a score area.
            let show_slot = match entry.fact {
                Occurrence::Tags { .. } | Occurrence::BadPublicity(_) => entry.origin.public_slot,
                Occurrence::Credits(trace7_live::manual::Transaction {
                    pool: trace7_live::manual::Pool::Payout { card: account, .. },
                    ..
                }) if account == card => kind == "credits" && amount > 0,
                _ => {
                    kind == "credits"
                        && amount > 0
                        && !matches!(
                            entry.origin.cause,
                            Cause::Play(_) | Cause::PrintOnly(_) | Cause::Expend(_)
                        )
                        && (entry.origin.public_slot
                            || self.visible_slot(card)
                            || (matches!(entry.origin.cause, Cause::Card(_))
                                && self
                                    .report
                                    .links
                                    .active
                                    .contains_key(&Receipt::Invocation(entry.origin.invocation))))
                }
            };
            if show_slot {
                row["sourceUid"] = self.uid(card).into();
            }
        } else {
            let label = if matches!(entry.fact, Occurrence::RunStarted { .. }) {
                "Bad publicity"
            } else if matches!(entry.fact, Occurrence::RunCreditsExpired(_)) {
                row["reason"] = "expired".into();
                "Run ends"
            } else if rez.is_some() {
                "Rez"
            } else if matches!(entry.origin.cause, Cause::Rule(Rule::RemoveTag { .. })) {
                "Remove tag"
            } else if payment
                && matches!(entry.fact, Occurrence::Credits(t)
                if matches!(t.purpose, Some(PaymentReason::Steal { .. } | PaymentReason::Trash { .. })))
            {
                "Access"
            } else if payment && matches!(entry.fact, Occurrence::Installed { .. }) {
                "Install"
            } else if payment
                && matches!(
                    entry.fact,
                    Occurrence::Counter {
                        kind: CounterKind::Advancement,
                        ..
                    }
                )
            {
                "Advance"
            } else if payment {
                "Payment"
            } else if self.command == "credit"
                && matches!(entry.origin.cause, Cause::Rule(Rule::Action))
            {
                row["activation"] = "credit".into();
                "Gain credit"
            } else {
                "Card ability"
            };
            row["sourceMessage"] = json!({"key":label});
            row["source"] = label.into();
        }
        if let Some(bank) = bank
            && let Some(uid) = self.named(bank)
        {
            row["bankMessage"] = title(bank);
            row["bank"] = bank.print.card().title.as_str().into();
            if !matches!(
                entry.fact,
                Occurrence::Counter {
                    purpose: Some(trace7_live::manual::CounterPurpose::PrivateBalance),
                    ..
                }
            ) {
                row["bankUid"] = uid.into();
            }
        }
        self.report.resources.push(row);
    }
}
