//! A commit and its browser receipt are separate facts. Watch the writer's
//! own table only. Receipts are optional, so never delay play or retry a write.
use super::{Board, Duration, Event, Instant, Label, Metrics, SocketTrace, Source};
use crate::ws::Sockets;
use std::sync::Arc;

const GRACE: Duration = Duration::from_secs(5);

pub(super) struct Expected {
    revision: i32,
    operation: Label,
    since: Instant,
    waiting: bool,
}

impl SocketTrace {
    fn expect(&mut self, board: &Board, operation: Label, now: Instant) {
        if let Some(t) = &mut self.board
            && !t.spectator
            && t.id == board.id
            && t.expected.len() < 4
            && !t
                .expected
                .iter()
                .any(|e| e.revision == board.revision && e.operation == operation)
        {
            t.expected.push_back(Expected {
                revision: board.revision,
                operation,
                since: now,
                waiting: false,
            });
        }
    }

    pub(super) fn collect(&mut self, now: Instant, boundary: Option<Label>) -> Vec<Event> {
        let mut events = Vec::new();
        if let Some(t) = &mut self.board {
            t.expected.retain_mut(|e| {
                let elapsed = now.saturating_duration_since(e.since);
                let confirmed = t.seen.is_some_and(|r| r.revision >= e.revision);
                let phase = if confirmed {
                    if e.waiting || elapsed >= GRACE {
                        "recovered"
                    } else if e.operation == "watch" {
                        "current"
                    } else {
                        return false;
                    } // ordinary moves are silent
                } else if let Some(end) = boundary {
                    end
                } else if elapsed >= GRACE && !e.waiting {
                    e.waiting = true;
                    "waiting"
                } else {
                    return true;
                };
                events.push(Source::Board {
                    operation: e.operation,
                    phase,
                    revision: e.revision,
                    elapsed,
                });
                phase == "waiting"
            });
        }
        events
            .into_iter()
            .map(|source| self.event(source, 0))
            .collect()
    }

    fn deadline(&self) -> Option<Instant> {
        self.board
            .as_ref()?
            .expected
            .iter()
            .find(|e| !e.waiting)
            .map(|e| e.since + GRACE)
    }
}

impl Metrics {
    pub(in crate::native) fn expect_board(
        self: &Arc<Self>,
        sockets: &Arc<Sockets>,
        id: u32,
        board: &Board,
        op: &str,
    ) {
        if self.traces.is_none() {
            return;
        }
        let operation = match op {
            "move" => "move",
            "answer" => "answer",
            "rewind" => "rewind",
            "watch" => "watch", // only the refresh after a stale command
            _ => return,
        };
        let mut events = Vec::new();
        let mut start = None;
        sockets.trace_board(id, |trace| {
            let now = Instant::now();
            trace.expect(board, operation, now);
            events = trace.collect(now, None);
            if !trace.checking {
                start = trace.deadline();
                trace.checking = start.is_some();
            }
        });
        self.socket_events(events);
        let Some(mut deadline) = start else {
            return;
        };
        // One sleeper per active socket, even when many moves are made in
        // quick succession. Export outside the socket lock. No idle polling.
        let sockets = Arc::downgrade(sockets);
        let metrics = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep_until(deadline.into()).await;
                let Some(sockets) = sockets.upgrade() else {
                    return;
                };
                let mut events = Vec::new();
                let mut next = None;
                sockets.trace_board(id, |trace| {
                    events = trace.collect(Instant::now(), None);
                    next = trace.deadline();
                    trace.checking = next.is_some();
                });
                metrics.socket_events(events);
                let Some(at) = next else {
                    return;
                };
                deadline = at;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture(capable: bool, spectator: bool) -> (SocketTrace, Board) {
        let metrics = Metrics {
            endpoint: None,
            traces: None,
            data: Default::default(),
        };
        let mut socket =
            SocketTrace::open(&metrics, "private", None, &json!({"socketTraces":capable}));
        let board = Board {
            id: "a".repeat(24),
            revision: 6,
            room: true,
            finished: false,
            spectator_chat: false,
            opponent: None,
            pointers: None,
            portraits: None,
        };
        socket.watch(Some(&board), spectator);
        (socket, board)
    }

    fn ack(board: &Board) -> String {
        json!({"boardSeen":{"match":board.id,"revision":board.revision,"hidden":false}}).to_string()
    }

    #[test]
    fn a_missing_confirmation_warns_once_and_only_a_delivered_board_can_resolve_it() {
        let (mut trace, mut b) = fixture(true, false);
        let start = Instant::now() - GRACE;
        trace.seen(&ack(&b));
        b.revision += 1;
        trace.expect(&b, "move", start);
        trace.expect(&b, "move", start + GRACE);
        assert_eq!(trace.deadline(), Some(start + GRACE));
        let delayed = trace.collect(start + GRACE, None);
        assert_eq!(delayed.len(), 1);
        assert!(matches!(
            delayed[0].source,
            Source::Board {
                phase: "waiting",
                revision: 7,
                ..
            }
        ));
        assert!(trace.deadline().is_none());
        assert!(trace.collect(Instant::now(), None).is_empty());
        assert!(trace.seen(&ack(&b)).is_empty()); // not sent
        trace.sent(&b);
        b.revision += 1;
        trace.sent(&b);
        let restored = trace.seen(&ack(&b));
        assert!(matches!(
            restored[0].source,
            Source::Board {
                phase: "recovered",
                revision: 7,
                ..
            }
        ));
        assert_eq!(
            restored[0].board.as_ref().unwrap().seen.unwrap().revision,
            8
        );
        assert!(trace.seen(&ack(&b)).is_empty());
        assert!(trace.collect(Instant::now(), Some("closed")).is_empty());
    }

    #[test]
    fn only_watched_writer_receipts_count_and_never_cross_navigation() {
        for (capable, spectator) in [(false, false), (true, true)] {
            let (mut trace, b) = fixture(capable, spectator);
            trace.expect(&b, "move", Instant::now());
            assert!(trace.deadline().is_none());
        }
        let (mut trace, mut b) = fixture(true, false);
        trace.expect(&b, "move", Instant::now());
        assert!(trace.seen(&ack(&b)).is_empty());
        trace.expect(&b, "watch", Instant::now());
        assert!(matches!(
            trace.collect(Instant::now(), None)[0].source,
            Source::Board {
                phase: "current",
                ..
            }
        ));
        b.revision += 1;
        trace.expect(&b, "answer", Instant::now());
        b.id = "b".repeat(24);
        let left = trace.watch(Some(&b), false);
        assert!(matches!(
            left[0].source,
            Source::Board {
                phase: "left",
                operation: "answer",
                ..
            }
        ));
        assert!(trace.seen(&ack(&b)).is_empty());
        b.revision += 1;
        trace.expect(&b, "rewind", Instant::now());
        assert!(matches!(
            trace.collect(Instant::now(), Some("closed"))[0].source,
            Source::Board {
                phase: "closed",
                operation: "rewind",
                ..
            }
        ));
    }
}
