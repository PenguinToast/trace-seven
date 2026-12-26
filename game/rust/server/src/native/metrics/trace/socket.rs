//! One close per accepted socket, one link per authenticated replacement
//! and at most one receipt for a restored board. No per-move trace stream.
use super::{Duration, Instant, Label, Metrics, Request, Root, position, wire};
use crate::native::delivery::Board;
use serde_json::Value;
use std::collections::VecDeque;
mod boards;

pub(crate) struct SocketTrace {
    id: String,
    capable: bool,
    previous: Option<String>,
    board: Option<Table>,
    checking: bool,
}

struct Table {
    id: String,
    spectator: bool,
    room: bool,
    // Keep a short window in case several frames arrive before React commits.
    sent: VecDeque<(i32, bool)>,
    seen: Option<Receipt>,
    expected: VecDeque<boards::Expected>,
}

#[derive(Clone, Copy)]
struct Receipt {
    revision: i32,
    finished: bool,
    hidden: bool,
    leaving: bool,
    at: Instant,
}

pub(crate) struct Event {
    socket: Option<String>,
    state: Label,
    board: Option<BoardFields>,
    pending: u64,
    source: Source,
}

struct BoardFields {
    id: String,
    room: bool,
    revision: i32,
    seen: Option<Receipt>,
    age: Duration,
}

enum Source {
    Close(Label),
    Board {
        operation: Label,
        phase: Label,
        revision: i32,
        elapsed: Duration,
    },
    Resume {
        previous: String,
        phase: Label,
        elapsed: u32,
        hidden: bool,
    },
}

impl SocketTrace {
    pub(in crate::native) fn open(
        metrics: &Metrics,
        connection: &str,
        previous: Option<&str>,
        hello: &Value,
    ) -> Self {
        // A connectionId is a signed retry credential. Keep only its digest.
        let mut trace = Self {
            id: position::match_lookup(connection),
            capable: hello["socketTraces"] == true,
            previous: None,
            board: None,
            checking: false,
        };
        let resume = &hello["resumeSocket"];
        if let Some(raw) = previous {
            trace.previous = Some(position::match_lookup(raw));
            if let Some(event) = trace.resume("hello", resume) {
                metrics.socket_event(event);
            } else {
                trace.previous = None;
            }
        }
        trace
    }

    pub(in crate::native) fn watch(
        &mut self,
        board: Option<&Board>,
        spectator: bool,
    ) -> Vec<Event> {
        // An explicit refresh may resend the same revision. The browser
        // suppresses duplicate receipts until it leaves this screen.
        if let (Some(board), Some(t)) = (board, &self.board)
            && t.id == board.id
            && t.spectator == spectator
        {
            self.sent(board);
            return Vec::new();
        }
        let events = self.collect(Instant::now(), Some("left"));
        self.board = board
            .filter(|b| self.capable && position::shaped(&b.id))
            .map(|b| Table {
                id: b.id.clone(),
                spectator,
                room: b.room,
                sent: VecDeque::from([(b.revision, b.finished)]),
                seen: None,
                expected: VecDeque::new(),
            });
        events
    }

    pub(in crate::native) fn sent(&mut self, board: &Board) {
        if let Some(table) = self.board.as_mut().filter(|t| t.id == board.id)
            && table
                .sent
                .back()
                .is_none_or(|&(rev, _)| rev < board.revision)
        {
            if table.sent.len() == 4 {
                table.sent.pop_front();
            }
            table.sent.push_back((board.revision, board.finished));
        }
    }

    pub(crate) fn seen(&mut self, text: &str) -> Vec<Event> {
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            return Vec::new();
        };
        if message.get("boardSeen").is_some_and(Value::is_null) {
            let events = self.collect(Instant::now(), Some("left"));
            self.board = None;
            return events;
        }
        let linked = self.acknowledge(&message["boardSeen"]);
        let mut events = self.collect(Instant::now(), None);
        events.extend(linked);
        events
    }

    fn acknowledge(&mut self, ack: &Value) -> Option<Event> {
        let table = self.board.as_mut()?;
        let rev = i32::try_from(ack["revision"].as_u64()?).ok()?;
        if ack["match"] != table.id || table.seen.is_some_and(|last| last.revision > rev) {
            return None;
        }
        let &(_, finished) = table.sent.iter().find(|&&(sent, _)| sent == rev)?;
        let hidden = ack["hidden"].as_bool()?;
        // A visibility update must not make an idle table look newly active.
        let at = table
            .seen
            .filter(|r| r.revision == rev)
            .map_or_else(Instant::now, |r| r.at);
        table.seen = Some(Receipt {
            revision: rev,
            finished,
            hidden,
            leaving: ack["leaving"] == true,
            at,
        });
        // The first accepted board consumes the link, even when navigation
        // changed destinations and the browser has no recovery time for it.
        let event = self.resume("board", ack);
        self.previous = None;
        event
    }

    fn resume(&self, phase: Label, data: &Value) -> Option<Event> {
        let source = Source::Resume {
            previous: self.previous.clone()?,
            phase,
            elapsed: data["elapsedMs"].as_u64()?.try_into().ok()?,
            hidden: data["hidden"].as_bool()?,
        };
        Some(self.event(
            source,
            u64::from(u16::try_from(data["pending"].as_u64()?).ok()?),
        ))
    }

    fn event(&self, source: Source, pending: u64) -> Event {
        let state = match &self.board {
            None if !self.capable => "unavailable",
            None => "away",
            Some(t) => match t.seen {
                None => "unconfirmed",
                Some(_) if t.spectator => "spectating",
                Some(r) if r.finished => "finished",
                Some(_) => "playing",
            },
        };
        Event {
            socket: Some(self.id.clone()),
            source,
            pending,
            state,
            board: self.board.as_ref().map(|t| BoardFields {
                id: t.id.clone(),
                room: t.room,
                revision: t.sent.back().unwrap().0,
                seen: t.seen,
                age: t.seen.map(|r| r.at.elapsed()).unwrap_or_default(),
            }),
        }
    }
}

impl Event {
    pub(super) fn fields(&self) -> (Label, Vec<Value>) {
        use wire::{attr, number};
        let expected = match self.source {
            Source::Board { revision, .. } => Some(revision),
            _ => None,
        };
        let mut fields = Vec::new();
        if expected.is_none() {
            fields.push(attr("board_state", self.state));
            fields.push(number("pending_count", self.pending));
        }
        if let Some(id) = self.socket.clone().or_else(wire::id::<10>) {
            fields.push(attr("socket_id", &id));
        }
        if let Some(board) = &self.board {
            fields.push(attr("match_id", &board.id));
            fields.push(attr(
                "mode",
                if board.room { "multiplayer" } else { "solo" },
            ));
            fields.push(number(
                "match_revision",
                expected.unwrap_or(board.revision) as u64,
            ));
            if let Some(receipt) = board.seen {
                fields.push(number("ack_revision", receipt.revision as u64));
                fields.push(number("hidden", u64::from(receipt.hidden)));
                fields.push(number("page_exit", u64::from(receipt.leaving)));
                if expected.is_none() {
                    fields.push(number("ack_age_ms", board.age.as_millis() as u64));
                }
            }
        }
        match &self.source {
            Source::Board {
                operation,
                phase,
                elapsed,
                ..
            } => {
                fields.push(attr("operation", operation));
                fields.push(attr("phase", phase));
                fields.push(number("elapsed_ms", elapsed.as_millis() as u64));
                ("ws.board", fields)
            }
            Source::Close(reason) => {
                fields.push(attr("close_reason", reason));
                ("ws.close", fields)
            }
            Source::Resume {
                previous,
                phase,
                elapsed,
                hidden,
            } => {
                fields.push(attr("previous_socket", previous));
                fields.push(attr("phase", phase));
                fields.push(number("elapsed_ms", u64::from(*elapsed)));
                if self.board.is_none() {
                    fields.push(number("hidden", u64::from(*hidden)));
                }
                ("ws.reconnect", fields)
            }
        }
    }
}

impl Metrics {
    pub(crate) fn socket_closed(
        &self,
        trace: Option<Box<SocketTrace>>,
        reason: Label,
        pending: usize,
    ) {
        if self.traces.is_none() {
            return;
        }
        let source =
            Source::Close(super::super::known(super::super::CLOSES, reason).unwrap_or("other"));
        self.socket_event(match trace {
            Some(mut trace) => {
                self.socket_events(trace.collect(Instant::now(), Some("closed")));
                trace.event(source, pending as u64)
            }
            None => Event {
                socket: None,
                state: "pre_hello",
                board: None,
                pending: pending as u64,
                source,
            },
        });
    }

    pub(crate) fn socket_event(&self, event: Event) {
        if let Some(traces) = &self.traces {
            traces.pending.lock().unwrap().offer(
                Request {
                    root: Root::Socket(event),
                    ended: Instant::now(),
                    duration: Duration::ZERO,
                    error: false,
                    link: None,
                    details: Default::default(),
                },
                false,
            );
        }
    }

    pub(crate) fn socket_events(&self, events: Vec<Event>) {
        for event in events {
            self.socket_event(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::{Identity, receipts};
    use serde_json::json;

    fn metrics() -> Metrics {
        Metrics {
            endpoint: None,
            traces: None,
            data: Default::default(),
        }
    }

    #[test]
    fn only_signed_links_from_this_session_are_accepted() {
        let who = Identity::fixture("owner".into(), None, Some("session".into()));
        let other = Identity::fixture("owner".into(), None, Some("other".into()));
        let previous = receipts::connection_id(&who).unwrap();
        let next = receipts::connection_id(&who).unwrap();
        let mut hello = json!({"socketTraces":true, "resumeSocket":{
            "previous":previous,"pending":1,"elapsedMs":123,"hidden":false
        }});
        let open = |who: &Identity, hello: &Value| {
            SocketTrace::open(&metrics(), &next, receipts::predecessor(hello, who), hello)
        };
        assert!(open(&who, &hello).previous.is_some());
        assert!(open(&other, &hello).previous.is_none());
        hello["socketTraces"] = json!(false);
        assert!(open(&who, &hello).previous.is_none());
        hello["socketTraces"] = json!(true);
        hello["resumeSocket"]["previous"] = json!(&previous[..36]);
        assert!(open(&who, &hello).previous.is_none());
    }

    #[test]
    fn only_receipts_for_a_delivered_revision_link_a_live_seat() {
        let mut trace = SocketTrace::open(&metrics(), "local", None, &json!({"socketTraces":true}));
        trace.previous = Some(position::match_lookup("previous"));
        let mut b = Board {
            id: "a".repeat(24),
            revision: 7,
            room: true,
            finished: false,
            spectator_chat: false,
            opponent: None,
            pointers: None,
            portraits: None,
        };
        let ack = |id: &str, revision| {
            json!({"boardSeen":{"match":id,"revision":revision,
            "hidden":false,"elapsedMs":300,"pending":0}})
            .to_string()
        };
        let state = |trace: &SocketTrace| trace.event(Source::Close("abnormal"), 0).state;
        trace.sent(&b);
        assert_eq!(state(&trace), "away");
        trace.watch(Some(&b), false);
        b.revision = 9;
        b.finished = true;
        trace.sent(&b);
        assert!(trace.seen(&ack(&b.id, 8)).is_empty());
        assert!(trace.seen(&ack(&"b".repeat(24), 7)).is_empty());
        assert_eq!(state(&trace), "unconfirmed");
        assert_eq!(trace.seen(&ack(&b.id, 7))[0].state, "playing");
        trace.watch(Some(&b), false);
        assert_eq!(state(&trace), "playing");
        assert!(trace.seen(&ack(&b.id, 9)).is_empty());
        trace.seen(&ack(&b.id, 7));
        assert_eq!(state(&trace), "finished");
        trace.watch(Some(&b), true);
        trace.seen(&ack(&b.id, 9));
        assert_eq!(state(&trace), "spectating");
        trace.seen(r#"{"boardSeen":null}"#);
        trace.sent(&b);
        trace.seen(&ack(&b.id, 9));
        assert_eq!(state(&trace), "away");
    }
}
