//! Inspect only the envelope. The game still checks the original wire bytes
//! against the session and command policy after the socket's previous reply.
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};

#[derive(Deserialize)]
struct Name<'a>(#[serde(borrow)] Cow<'a, str>);

#[derive(Debug, PartialEq)]
pub(super) enum Route<'a> {
    Pointer,
    BrowserError,
    BoardSeen,
    Command(Option<Cow<'a, str>>),
    Unknown,
}

impl<'a> Route<'a> {
    pub fn parse(wire: &'a str) -> Self {
        let mut json = serde_json::Deserializer::from_str(wire);
        match json.deserialize_map(Envelope) {
            Ok(route) if json.end().is_ok() => route,
            // Ambiguous envelopes still go through normal dispatch, in
            // order. Don't let parser differences bypass the archive cap.
            _ => Self::Unknown,
        }
    }
}

struct Envelope;
impl<'de> serde::de::Visitor<'de> for Envelope {
    type Value = Route<'de>;

    fn expecting(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.write_str("a game message")
    }

    fn visit_map<M: serde::de::MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let (mut op, mut pointer, mut command, mut report) = (None, false, false, false);
        let mut seen = false;
        while let Some(Name(key)) = map.next_key()? {
            let value: &RawValue = map.next_value()?;
            match key.as_ref() {
                "op" => {
                    command = true;
                    // Match JSON.parse for duplicate keys. Ordinary operation
                    // names borrow the frame. Escaped names require decoding.
                    op = serde_json::from_str::<Name>(value.get()).ok().map(|s| s.0);
                }
                "id" => command = true,
                "browserError" => report = true,
                "boardSeen" => seen = true,
                "pointer" | "pointerWatch" => pointer = true,
                _ => {}
            }
        }
        Ok(if pointer && !command {
            Route::Pointer
        } else if report && !command {
            Route::BrowserError
        } else if seen && !command {
            Route::BoardSeen
        } else {
            Route::Command(op)
        })
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Full {
    Queue,
    Archive,
    Service,
}

struct Ticket {
    archive: bool,
    behind_archive: bool,
}

/// Socket order is also the completion order. Tickets survive disconnection
/// until dispatch finishes, including work blocked behind another lane.
#[derive(Default)]
pub(super) struct Pending {
    queues: HashMap<u32, VecDeque<Ticket>>,
    count: usize,
    behind: usize,
}

impl Pending {
    #[cfg(feature = "native-metrics")]
    pub fn count(&self, id: u32) -> usize {
        self.queues.get(&id).map_or(0, VecDeque::len)
    }

    pub fn contains(&self, id: u32) -> bool {
        self.queues.contains_key(&id)
    }

    pub fn submit(
        &mut self,
        id: u32,
        archive: bool,
        send: impl FnOnce() -> bool,
    ) -> Result<(), Full> {
        let prior = self.queues.get(&id);
        if prior.is_some_and(|q| q.len() >= 12) {
            return Err(Full::Queue);
        }
        if self.count >= 128 {
            return Err(Full::Service);
        }
        let behind_archive = archive || prior.is_some_and(|q| q.iter().any(|t| t.archive));
        if behind_archive && self.behind >= 64 {
            return Err(Full::Archive);
        }
        // Commit the reservation only if the game service accepted it.
        if !send() {
            return Err(Full::Service);
        }
        self.queues.entry(id).or_default().push_back(Ticket {
            archive,
            behind_archive,
        });
        self.count += 1;
        self.behind += usize::from(behind_archive);
        Ok(())
    }

    pub fn complete(&mut self, id: u32) {
        let Some(q) = self.queues.get_mut(&id) else {
            return;
        };
        let ticket = q.pop_front().expect("only nonempty queues are retained");
        self.count -= 1;
        self.behind -= usize::from(ticket.behind_archive);
        if q.is_empty() {
            self.queues.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_errors_never_steal_game_commands() {
        assert_eq!(Route::parse(r#"{"browserError":{}}"#), Route::BrowserError);
        assert_eq!(Route::parse(r#"{"boardSeen":null}"#), Route::BoardSeen);
        assert_eq!(
            Route::parse(r#"{"boardSeen":{},"op":"log"}"#),
            Route::Command(Some("log".into()))
        );
        assert_eq!(
            Route::parse(r#"{"id":"a","browserError":{}}"#),
            Route::Command(None)
        );
        assert_eq!(
            Route::parse(r#"{"browserError":{},"op":"log"}"#),
            Route::Command(Some("log".into()))
        );
    }

    #[test]
    fn pointer_shortcut_never_steals_a_command() {
        assert_eq!(Route::parse(r#"{"pointer":null}"#), Route::Pointer);
        assert_eq!(
            Route::parse(r#"{"pointerWatch":"match","id":null}"#),
            Route::Command(None)
        );
        assert_eq!(
            Route::parse(r#"{"pointer":{},"op":null}"#),
            Route::Command(None)
        );
        assert_eq!(
            Route::parse(r#"{"pointer":{},"op":"move","o\u0070":"lo\u0067"}"#),
            Route::Command(Some("log".into()))
        );
        assert_eq!(Route::parse(r#"{"pointer":false}{}"#), Route::Unknown);
    }

    #[test]
    fn pipelined_live_work_reserves_archive_capacity_until_completion() {
        let mut p = Pending::default();
        assert_eq!(p.submit(33, true, || false), Err(Full::Service));
        assert!(!p.contains(33));
        for id in 1..=32 {
            p.submit(id, true, || true).unwrap();
            p.submit(id, false, || true).unwrap();
        }
        assert_eq!(p.submit(1, false, || true), Err(Full::Archive));
        assert_eq!(p.submit(33, true, || true), Err(Full::Archive));
        p.complete(1);
        p.submit(33, true, || true).unwrap();
        p.submit(1, false, || true).unwrap(); // no longer waiting on the first read
        assert_eq!(p.submit(34, true, || true), Err(Full::Archive));
        p.complete(1);
        p.submit(34, true, || true).unwrap();
        for _ in 0..12 {
            p.submit(35, false, || true).unwrap();
        }
        assert_eq!(p.submit(35, false, || true), Err(Full::Queue));
        for id in 36..87 {
            p.submit(id, false, || true).unwrap();
        }
        assert_eq!(p.submit(87, false, || true), Err(Full::Service));
        p.complete(34);
        assert!(!p.contains(34));
        p.submit(87, false, || true).unwrap();
    }
}
