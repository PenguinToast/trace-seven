//! The journal is private. Build viewer-local caption and event ordinals
//! together. Only a disclosed print and the exact opaque handle of its
//! occurrence may give a receipt a name, action key or copy reference.
use super::{
    Side,
    events::{Events, Visibility},
    playback,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use trace7_live::manual::{Cause, Game, JournalEntry, Occurrence, Rule, Source, id};

pub(super) mod archives;
fn pile(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// Private invocation and fact identifiers never leave the authenticated
/// timeline. The corresponding local ordinals are safe only for this seat.
#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Anchors(BTreeMap<u64, Link>);

impl Anchors {
    pub(super) fn empty(seats: &[Self; 2]) -> bool {
        seats.iter().all(|a| a.0.is_empty())
    }

    fn remaining(&self, game: &Game) -> Self {
        Self(
            game.pending_receipts()
                .filter_map(|id| self.0.get(&id).map(|link| (id, *link)))
                .collect(),
        )
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Link {
    at: u64,
    event: u64,
}

impl Link {
    fn cause(self) -> Value {
        json!({"kind":"event","event":self.event})
    }
}

#[derive(Default)]
pub(super) struct Report {
    links: Anchors,
    start: u64,
    count: u64,
    pub(super) rows: Vec<Value>,
    events: Vec<Value>,
    board: Vec<Value>,
    resources: Vec<Value>,
    advances: Vec<Value>,
    incomplete: bool,
    archives: bool,
}

impl Report {
    pub(super) fn write(self, game: &Game, view: &mut Value) -> Anchors {
        view["logCount"] = (self.start + self.rows.len() as u64).into();
        view["eventCount"] = (self.count + self.events.len() as u64).into();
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
        self.links.remaining(game)
    }
}

pub(super) fn title(card: Source) -> Value {
    json!({"key":"@card","args":{"0":card.print.card().title}})
}

pub(super) fn rule(name: &str) -> Value {
    json!({"kind":"rule","rule":name})
}

pub(super) struct Writer<'a> {
    events: &'a Events,
    g: &'a Game,
    pub(super) seat: &'a Visibility,
    pub(super) report: Report,
    command: &'a str,
    current: Option<Link>,
    action: Option<Value>,
}

impl<'a> Writer<'a> {
    pub(super) fn new(g: &'a Game, kind: &'a str, events: &'a Events, side: Side) -> Self {
        let i = side as usize;
        Self {
            events,
            g,
            seat: &events.seats[i],
            command: kind,
            current: None,
            action: None,
            report: Report {
                links: events.anchors[i].clone(),
                start: events.log[i],
                count: events.counts[i],
                ..Report::default()
            },
        }
    }

    pub(super) fn uid(&self, card: Source) -> &'a str {
        self.events.handle(card)
    }
    pub(super) fn named(&self, card: Source) -> Option<&'a str> {
        let uid = self.uid(card);
        self.seat.known(uid, card).then_some(uid)
    }
    pub(super) fn public_uid(&self, card: Source) -> Option<&'a str> {
        let uid = self.uid(card);
        self.events
            .seats
            .iter()
            .all(|seat| seat.known(uid, card))
            .then_some(uid)
    }
    pub(super) fn origin(&self, entry: &JournalEntry) -> Option<Source> {
        let card = entry.origin.cause.source()?;
        // The private play key was only anchored if this viewer saw the
        // exact physical copy. It survives that copy leaving play.
        let announced = matches!(entry.origin.cause, Cause::Play(_))
            && self.report.links.0.contains_key(&entry.origin.invocation);
        (announced || self.named(card).is_some()).then_some(card)
    }
    pub(super) fn partial(&mut self) {
        self.report.incomplete = true;
    }
    pub(super) fn flipped(&mut self) {
        self.report.archives = true;
    }

    pub(super) fn plain(&mut self, text: String) {
        self.report
            .rows
            .push(json!({"kind":"other","message":playback::literal(&text),"raw":text}));
    }

    pub(super) fn record(
        &mut self,
        entry: Option<&JournalEntry>,
        mut row: Value,
        mut event: Value,
    ) {
        let link = Link {
            at: self.report.start + self.report.rows.len() as u64 + 1,
            event: self.report.count + self.report.events.len() as u64 + 1,
        };
        self.action = None;
        if let Some(entry) = entry {
            let invocation = entry.origin.invocation;
            let cause = match entry.origin.cause {
                Cause::Card(_) | Cause::Play(_) | Cause::Subroutine(_) => {
                    if let Some(card) = self.origin(entry) {
                        let uid = self.uid(card);
                        let kind = match entry.origin.cause {
                            Cause::Play(_) => "play",
                            Cause::Subroutine(_) => "subroutine",
                            _ => "ability",
                        };
                        self.action =
                            Some(json!({"kind":kind,"key":self.g.journal_action(invocation),
                            "id":card.print.name(),"uid":uid}));
                        json!({"kind":"card","id":card.print.name(),"uid":uid})
                    } else {
                        json!({"kind":"hidden"})
                    }
                }
                Cause::Rule(r) => rule(match r {
                    Rule::Action => self.command,
                    Rule::Turn | Rule::MandatoryDraw => "turn",
                    Rule::Mulligan | Rule::Setup => "setup",
                    Rule::Access => "access",
                    Rule::Run => "run",
                    Rule::Discard => "discard",
                }),
            };
            if row["cause"].is_null() {
                row["cause"] = cause;
            }
            event["cause"] = row["cause"].clone();
            if let Some(action) = &self.action {
                row["action"] = action.clone();
                event["action"] = action.clone();
                if let Cause::Play(source) = entry.origin.cause {
                    if let Some(previous) = self.report.links.0.get(&invocation) {
                        row["cause"]["playAt"] = previous.at.into();
                        event["cause"]["playEvent"] = previous.event.into();
                    } else if matches!(entry.fact, Occurrence::Played(card) if card == source) {
                        self.report.links.0.insert(invocation, link);
                    }
                }
            } else if row["cause"]["kind"] == "rule"
                && matches!(entry.origin.cause, Cause::Rule(Rule::Action))
                && let Some(parent) = entry.parent.and_then(|id| self.report.links.0.get(&id))
            {
                row["cause"] = json!({"kind":"entry","at":parent.at});
                event["cause"] = parent.cause();
            }
            if row["cause"]["kind"] != "hidden" {
                self.report.links.0.insert(entry.id, link);
            }
        } else if !row["cause"].is_null() {
            event["cause"] = row["cause"].clone();
        }
        event["at"] = link.at.into();
        self.current = Some(link);
        self.report.events.push(event);
        self.report.rows.push(row);
    }

    pub(super) fn detail(&mut self, mut detail: Value) {
        let link = self.current.expect("board change has an event");
        detail["at"] = link.at.into();
        detail["event"] = link.event.into();
        if let Some(action) = &self.action {
            detail["action"] = action.clone();
        }
        self.report.board.push(detail);
    }

    pub(super) fn placement(&mut self, uid: &str, n: i16) {
        let mut row = json!({"uid":uid,"amount":n});
        if let Some(action) = &self.action {
            row["source"] = json!({"uid":action["uid"],"id":action["id"]});
        } else if self.command == "advance" {
            row["source"] = "pool".into();
        }
        self.report.advances.push(row);
    }

    pub(super) fn resource(
        &mut self,
        entry: &JournalEntry,
        side: Side,
        kind: &str,
        amount: i16,
        bank: Option<Source>,
        payment: bool,
    ) {
        let link = self.current.expect("resource movement has an event");
        let mut row =
            json!({"side":side,"kind":kind,"amount":amount,"owner":link.at,"cause":link.cause()});
        if payment {
            row["reason"] = "paid".into();
        }
        if let Some(action) = &self.action {
            row["action"] = action.clone();
        }
        if let Some(card) = self.origin(entry) {
            row["sourceMessage"] = title(card);
            row["source"] = card.print.card().title.as_str().into();
            row["sourceId"] = card.print.name().into();
            if kind != "storedCredits" {
                row["sourceUid"] = self.uid(card).into();
            }
        } else {
            let label = if payment {
                "Payment"
            } else if self.command == "credit"
                && matches!(entry.origin.cause, Cause::Rule(Rule::Action))
            {
                row["activation"] = "credit".into();
                "Gain 1 credit"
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
            row["bankUid"] = uid.into();
        }
        self.report.resources.push(row);
    }
}
