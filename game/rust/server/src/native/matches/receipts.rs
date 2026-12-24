//! The journal is private. Build viewer-local caption and event ordinals
//! together. Only a disclosed print and the exact opaque handle of its
//! occurrence may give a receipt a name, action key or copy reference.
use super::{Side, events::Events};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use trace7_live::manual::{
    Cause, CounterKind, CounterPurpose, Game, JournalEntry, Occurrence, PaymentReason, Rule, Source,
};
use trace7_live::manual::{EventId, Receipt};

pub(super) mod archives;
mod bank;
mod disclosure;
pub(super) use disclosure::{Disclosure, HandleGrant};
mod outcome;
mod resource;
pub(super) mod stats;
#[cfg(test)]
mod tests;
mod toll;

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
    /// On the first observer-only history split the parent has seat
    /// cursors only. A private receipt must not authorize a public source.
    pub(super) fn common(&self, other: &Self) -> Self {
        Self {
            active: self
                .active
                .iter()
                .filter(|(key, value)| other.active.get(key) == Some(*value))
                .map(|(&key, &value)| (key, value))
                .collect(),
            titles: self.titles.intersection(&other.titles).copied().collect(),
            offset: if self.offset == other.offset {
                self.offset
            } else {
                0
            },
        }
    }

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

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
    result_caption: Option<usize>,
    events: Vec<Value>,
    board: Vec<Value>,
    resources: Vec<Value>,
    clicks: Vec<Value>,
    stats: Option<Value>,
    advances: Vec<Value>,
    incomplete: bool,
    archives: Vec<String>,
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
        archives::append_flips(view, self.archives);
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

/// A payment share, bank load or retirement can refer to the same
/// viewer-local receipt as another entry. Only the issuing entry owns
/// this activation, even while its receipt is shared.
#[derive(Clone, Copy)]
struct Emission<'a> {
    entry: EventId,
    link: Link,
    activation: Option<disclosure::Activation<'a>>,
}

pub(super) struct Writer<'a> {
    events: &'a Events<'a>,
    g: &'a Game,
    seat: Side,
    pub(super) report: Report,
    command: &'a str,
    current: Option<Emission<'a>>,
    /// A visible payment can have an undisclosed cause. Its own debits
    /// may cite that payment, but it cannot authorize a later invocation.
    concealed: Vec<Link>,
    claimed_click: bool,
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
            concealed: Vec::new(),
            claimed_click: false,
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
    fn visible_slot(&self, card: Source) -> bool {
        self.events
            .audience
            .knows(self.seat, |seat| self.events.installed(seat, card))
    }
    pub(super) fn stayed_rezzed(&self, card: Source) -> bool {
        self.events
            .audience
            .knows(self.seat, |seat| self.events.stayed_rezzed(seat, card))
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
    pub(super) fn flipped(&mut self, batch: &[(trace7_live::manual::PrintId, u64)]) {
        self.report.archives.extend(
            batch
                .iter()
                .map(|&(_, handle)| self.g.public_handle(handle)),
        );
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
        row["cause"] = parent.link.cause(self.g);
        if let Some(action) = parent.activation {
            row["action"] = action.render(self.g);
        }
        self.report.caption(row);
    }

    /// These reminders belong to the issuing instruction but do not own
    /// an event. In particular, a private reminder must never re-anchor
    /// another instruction to an ordinal the opponent did not observe.
    pub(super) fn reminder(&mut self, entry: &JournalEntry, mut row: Value) {
        if entry.origin.cause.source().is_some() {
            let source = self.reminder_disclosure(entry);
            row["cause"] = source.linked_cause(self.g);
            if let Some(action) = source.action(self.g) {
                row["action"] = action;
            }
            if source.uid().is_some()
                && matches!(entry.fact, Occurrence::RunSuccessSuppressed(_))
                && let Some(parent) = self.parent_cause(entry)
            {
                row["cause"] = parent;
            }
            if let Some(play) = source.play_anchor()
                && matches!(entry.fact, Occurrence::PlayRepeats(_))
            {
                row["playAt"] = play.at.into();
            }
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
        let action = self.resource_activation(&self.events.journal[index], link);
        self.report
            .links
            .active
            .insert(Receipt::Event(entry.id), link);
        // The bank identifies the installed card. Its initial balance
        // belongs to the action which installed it, when one was public.
        let activation = action.or_else(|| {
            let source = self.disclosure(entry);
            if kind == CounterKind::Credits && source.identifies(card) {
                source.activation()
            } else {
                None
            }
        });
        self.current = Some(Emission {
            entry: entry.id,
            link,
            activation,
        });
        true
    }

    fn rule_cause(&self, entry: &JournalEntry, r: Rule) -> Value {
        rule(match r {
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
        })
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
        let mut activation = None;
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
            let source = self.disclosure(entry);
            let cause = match entry.origin.cause {
                Cause::Rule(r) => self.rule_cause(entry, r),
                _ => {
                    activation = source.activation();
                    source.caption_cause()
                }
            };
            // A condition is attached by its own play, but the visible
            // movement belongs to its host. A host's own activation (e.g.
            // storing a card for later) keeps its action and invocation.
            if let Some(host) = self.host_cause(entry) {
                row["cause"] = host;
                activation = None;
            }
            let explicit = !row["cause"].is_null() || !event["cause"].is_null();
            if row["cause"].is_null() {
                row["cause"] = cause;
            }
            if event["cause"].is_null() {
                event["cause"] = row["cause"].clone();
            }
            if let Some(active) = activation {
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
                            active.link_play(&mut row["cause"], *previous, self.g);
                            active.link_play(&mut event["cause"], *previous, self.g);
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
                && self.disclosure(entry).identifies(source)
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
            // A hidden access price can still belong to a public play.
            // Abilities and subroutines need a disclosed cause on both
            // the caption and the event, including any override above.
            if let Some(active) = activation {
                let action = active.render(self.g);
                if action["kind"] != "play"
                    && (row["cause"]["kind"] == "hidden" || event["cause"]["kind"] == "hidden")
                {
                    activation = None;
                } else {
                    row["action"] = action.clone();
                    event["action"] = action;
                }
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
            } else {
                self.concealed.push(link);
            }
        } else if !row["cause"].is_null() {
            event["cause"] = row["cause"].clone();
        }
        event["eventId"] = link.reference(self.g);
        event["at"] = link.at.into();
        self.current = Some(Emission {
            entry: id,
            link,
            activation,
        });
        if caption {
            self.report.caption(row);
        } else {
            self.report.links.offset += 1;
            event["offset"] = self.report.links.offset.into();
        }
        self.report.events.push(event);
    }

    pub(super) fn detail(&mut self, mut detail: Value) {
        let current = self.current.expect("board change has an event");
        detail["at"] = current.link.at.into();
        detail["event"] = current.link.reference(self.g);
        if let Some(action) = current.activation {
            detail["action"] = action.render(self.g);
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
                    || entry.origin.cause.source() == Some(source)
                        && self.disclosure(entry).caption() == Some(source.print))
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
        match entry.fact {
            Occurrence::Counter {
                purpose: Some(trace7_live::manual::CounterPurpose::Advance),
                ..
            } => {
                if let Some(debit) = self.parent_of(entry)
                    && let Occurrence::Credits(payment) = debit.fact
                    && payment.is_payment()
                {
                    use trace7_live::manual::Pool;
                    match payment.pool {
                        Pool::Credits => row["source"] = "pool".into(),
                        Pool::Hosted { .. } => {
                            if let Some((print, uid)) = self.paying_bank(debit) {
                                row["source"] = json!({"uid":uid,"id":print.name()});
                            }
                        }
                        Pool::Run | Pool::Payout { .. } => {}
                    }
                }
            }
            _ => {
                if let Some(slot) = self.placement_slot(entry) {
                    row["source"] = slot;
                }
            }
        }
        self.report.advances.push(row);
    }

    /// A debit can precede another cost of the same play. Bind it to
    /// the announcement without moving it past those later transactions.
    pub(super) fn resource_count(&self) -> usize {
        self.report.resources.len()
    }

    /// Some entries alias an earlier event (a load belongs to its install,
    /// for example). Hidden events are never copied into the durable links.
    fn resource_owner(&self, id: EventId) -> Option<Link> {
        self.current
            .filter(|current| current.entry == id)
            .map(|current| current.link)
            .or_else(|| self.report.links.active.get(&Receipt::Event(id)).copied())
            .or_else(|| self.concealed.iter().find(|link| link.id == id).copied())
    }

    pub(super) fn pending_play_charge(&self, entry: &JournalEntry) -> bool {
        self.pending_play_source(entry).is_some()
    }

    fn pending_play_source(&self, entry: &JournalEntry) -> Option<Source> {
        let Occurrence::Credits(t) = entry.fact else {
            return None;
        };
        if !t.is_payment() {
            return None;
        }
        match (t.purpose, entry.origin.cause) {
            // Once announced, the purchase is projected with the play
            // itself as owner. A standalone debit retains its original
            // target even if the hand handle has already rotated.
            (Some(PaymentReason::Play(card)), _) => Some(card),
            // Older journals did not distinguish the play price from
            // another standalone payment in the same invocation.
            (None, Cause::Play(card))
                if !self
                    .report
                    .links
                    .active
                    .contains_key(&Receipt::Invocation(entry.origin.invocation)) =>
            {
                Some(card)
            }
            _ => None,
        }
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
}
