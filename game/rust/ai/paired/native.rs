//! Offline adapter for the archived TypeScript chooser. The comparison
//! project links the live seat projection and the server's transcript modules.
use super::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use trace7_live::manual::{Side, view};

pub struct Reference {
    child: Child,
    reader: BufReader<ChildStdout>,
    writer: BufWriter<ChildStdin>,
}

impl Reference {
    pub fn start() -> io::Result<Self> {
        let script = std::env::args_os().nth(1).expect("reference.mjs path");
        let mut child = Command::new("node")
            .arg("--experimental-strip-types")
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        Ok(Self {
            reader: BufReader::new(child.stdout.take().unwrap()),
            writer: BufWriter::new(child.stdin.take().unwrap()),
            child,
        })
    }

    fn exchange(&mut self, message: Value) -> Result<usize, String> {
        serde_json::to_writer(&mut self.writer, &message).map_err(|e| e.to_string())?;
        writeln!(self.writer).map_err(|e| e.to_string())?;
        self.writer.flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        self.reader
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        line.trim()
            .parse()
            .map_err(|_| "TypeScript reference failed".into())
    }

    pub fn reset(&mut self, deal: &Deal, game: &Game) -> Result<Option<matches::Journal>, String> {
        let Some(seat) = deal.typescript else {
            return Ok(None);
        };
        let side = [Side::Corp, Side::Runner][seat];
        let lists = [&deal.decks[seat].cards, &deal.decks[1 - seat].cards];
        assert_eq!(deal.level, 2);
        self.exchange(json!({ "reset":lists, "side":side.name() }))?;
        Ok(Some(matches::Journal::new(side, game)))
    }

    pub fn select(
        &mut self,
        journal: &mut matches::Journal,
        point: &DecisionPoint,
        roll: Option<f64>,
    ) -> Result<usize, String> {
        self.exchange(journal.project(point, roll))
    }

    pub fn finish(mut self) -> io::Result<()> {
        drop(self.writer);
        if !self.child.wait()?.success() {
            return Err(io::Error::other(
                "TypeScript reference exited unsuccessfully",
            ));
        }
        Ok(())
    }
}

// Keep the server module names and visibility boundaries. A read-only
// game is sufficient to produce the deciding seat's private events.
#[allow(dead_code)]
pub mod matches {
    use super::*;
    const SIDES: [Side; 2] = [Side::Corp, Side::Runner];

    struct ManualMatch<'a>(&'a Game);
    impl ManualMatch<'_> {
        fn trusted_game(&self) -> &Game {
            self.0
        }
    }

    // run.py links these modules only in its temporary comparison project.
    #[rustfmt::skip]
    mod events;
    #[rustfmt::skip]
    mod language;
    #[rustfmt::skip]
    mod receipts;
    #[rustfmt::skip]
    mod transcript;

    // The transcript needs message rendering without the replay server.
    mod playback {
        use super::*;
        #[rustfmt::skip]
        pub(super) mod messages;
        const INCOMPLETE: &str = "Incomplete event";
        fn seat(value: &Value) -> Result<&'static str, String> {
            SIDES
                .into_iter()
                .map(|s| s.name())
                .find(|v| value == *v)
                .ok_or_else(|| INCOMPLETE.into())
        }
        pub(super) fn literal(text: &str) -> Value {
            json!({"key":"@legacy","args":{"0":text}})
        }
    }

    pub struct Journal {
        side: Side,
        anchors: receipts::Anchors,
        slots: Option<events::Slots>,
        pending: Vec<Value>,
        count: u64,
        log: u64,
        window: u64,
    }

    impl Journal {
        pub fn new(side: Side, game: &Game) -> Self {
            let mut journal = Self {
                side,
                anchors: Default::default(),
                slots: None,
                pending: Vec::new(),
                count: 0,
                log: 0,
                window: 18,
            };
            journal.add(game, game.side, "setup");
            journal
        }

        pub fn add(&mut self, game: &Game, actor: Side, kind: &str) {
            let m = ManualMatch(game);
            let mut events = events::Events::capture(&m);
            if let Some(slots) = &self.slots {
                events.bind_slots(slots);
            }
            let i = self.side as usize;
            events.anchors[i] = std::mem::take(&mut self.anchors);
            events.log[i] = self.log;
            events.counts[i] = self.count;
            let mut v = json!({});
            self.anchors = events.project(&m, self.side, actor, kind, &mut v).anchors;
            let count = v["eventCount"].as_u64().unwrap();
            if count > self.count {
                self.window = 18.max(count - self.count);
            }
            self.count = count;
            self.log = v["logCount"].as_u64().unwrap();
            self.pending.append(v["events"].as_array_mut().unwrap());
            self.slots = Some(events::Slots::capture(&m));
        }

        pub(super) fn project(&mut self, point: &DecisionPoint, roll: Option<f64>) -> Value {
            let mut v = view::view(point.game(), self.side, point.menu());
            assert_eq!(v["actions"].as_array().unwrap().len(), point.menu().len());
            v["eventCount"] = self.count.into();
            v["logCount"] = self.log.into();
            v["events"] = Value::Array(std::mem::take(&mut self.pending));
            json!({"roll":roll,"view":v,"window":self.window})
        }
    }
}
