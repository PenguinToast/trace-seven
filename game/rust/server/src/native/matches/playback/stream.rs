//! Verify each projected position while the database cursor still owns it.
//! Retain the response and its immediate context, never a second full tape.
use super::{
    INCOMPLETE, INVALID, PAGE_SIZE, Position, RECENT, Step, available, compact, first_new_line,
    integer, log, log_through, messages, playback_move, seat, tape::Tape,
};
use serde_json::{Value, json};
use std::collections::VecDeque;

enum Output {
    Lines(Lines),
    Page {
        after: Option<i64>,
        rows: VecDeque<Position>,
    },
    Replay(Box<Tape>),
}

#[derive(Clone, Copy)]
enum LogWindow {
    /// Native facts project only the lines on this decision.
    Decision,
    /// Older recordings include a suffix of the preceding window.
    Rolling,
}

#[derive(Default)]
struct Lines {
    lines: Vec<Value>,
    previous: Vec<Value>,
    count: Option<u64>,
}

impl Lines {
    fn append(
        &mut self,
        mut view: Value,
        structured: bool,
        window: LogWindow,
    ) -> Result<(), String> {
        let end = view["logCount"].as_u64();
        let Value::Array(next) = view["logMessages"].take() else {
            return Err(INCOMPLETE.into());
        };
        let fresh = match window {
            LogWindow::Decision => next,
            LogWindow::Rolling => {
                let keep = first_new_line(&self.previous, &next, self.count, end);
                self.count = end;
                self.previous = next;
                self.previous[keep..].to_vec()
            }
        };
        for item in fresh {
            let mut entry = messages::line(item)?;
            self.lines.push(if structured {
                entry
            } else {
                entry["raw"].take()
            });
        }
        Ok(())
    }
}

pub(in super::super) struct Stream<'a> {
    frame: &'a Value,
    brief: &'a Value,
    side: &'static str,
    selected: &'a str,
    through: i64,
    last: Option<i32>,
    clicks: Option<(usize, usize)>,
    output: Output,
    pub(in super::super) prints: super::RecordingPrints,
}

impl<'a> Stream<'a> {
    pub(in super::super) fn new(
        op: &str,
        frame: &'a Value,
        brief: &'a Value,
    ) -> Result<Self, String> {
        available(brief)?;
        let side = seat(&brief["side"])?;
        // The connection grant, never a request field, authorizes a full log.
        let selected = match op {
            "log" if brief["spectatorPerspective"] == "omni" => "omni",
            "log" => side,
            "adminReplay" => "omni",
            // Solver demonstrations only supply the solver's own seat.
            // Cross-seat streams require an explicit, verified grant.
            "replay" if !brief["winner"].is_null() && frame["perspective"] == side => side,
            _ => return Err(INVALID.into()),
        };
        Self::granted(op, frame, brief, side, selected)
    }

    /// The native caller already resolved both the seat and the requested
    /// perspective under the transaction that fetched the match.
    pub(in super::super) fn granted(
        op: &str,
        frame: &'a Value,
        brief: &'a Value,
        side: &'static str,
        selected: &'static str,
    ) -> Result<Self, String> {
        let (through, output) = if op == "log" {
            let through = log_through(frame, brief)?;
            let output = if frame["details"] == true {
                Output::Page {
                    after: frame.get("after").map(integer).transpose()?,
                    rows: VecDeque::new(),
                }
            } else {
                Output::Lines(Lines::default())
            };
            (through, output)
        } else {
            (i64::MAX, Output::Replay(Box::new(Tape::new(frame, brief)?)))
        };
        Ok(Self {
            frame,
            brief,
            side,
            selected,
            through,
            last: None,
            clicks: (op != "log"
                && frame["formatVersion"] == 3
                && frame["stats"] == true
                && selected == side)
                .then_some((0, 0)),
            output,
            prints: Default::default(),
        })
    }

    pub(in super::super) fn push(&mut self, step: Step) -> Result<(), String> {
        let Step {
            rev,
            at,
            label,
            message,
            view,
            kind,
            by,
            group,
            detail,
        } = step;
        if i64::from(rev) > self.through {
            return Ok(());
        }
        // Concession and cancellation can occur without priority.
        let actor = match (rev, by) {
            (0, None) => self.side,
            (1.., Some(actor)) => actor.name(),
            _ => return Err(INCOMPLETE.into()),
        };
        if actor != self.side
            && let Some((draw, credit)) = &mut self.clicks
        {
            match kind.as_str() {
                "draw" => *draw += 1,
                "credit" => *credit += 1,
                "legacy" | "private" => self.clicks = None,
                _ => (),
            }
        }
        let movement = if rev == 0 {
            json!({"kind":"opening"})
        } else if kind == "preference" {
            json!({"kind":"preference","actor":actor})
        } else if let Some(detail) = detail
            && (actor == self.selected || self.selected == "omni")
        {
            detail.movement(actor)
        } else if let Some(group) = group
            && (actor == self.selected || self.selected == "omni")
            && kind == group.kind()
        {
            group.movement(actor)
        } else {
            playback_move(actor, self.selected, &kind, &label, message)
        };
        seat(&view["decision"])?;
        self.receive(
            Position {
                rev,
                at,
                view: compact(view)?,
                movement,
                label,
            },
            LogWindow::Decision,
        )
    }

    pub(in super::super) fn position(&mut self, position: Position) -> Result<(), String> {
        self.receive(position, LogWindow::Rolling)
    }

    fn receive(&mut self, position: Position, window: LogWindow) -> Result<(), String> {
        let rev = position.rev;
        if self.last.map_or(rev != 0, |last| rev <= last) {
            return Err(INCOMPLETE.into());
        }
        self.last = Some(rev);
        let view = &position.view;
        let orientation = if self.selected == "omni" {
            self.side
        } else {
            self.selected
        };
        if view["side"] != orientation
            || (self.selected != "omni"
                && ["corp", "runner"]
                    .iter()
                    .any(|seat| view[seat].get("deckOrder").is_some()))
        {
            return Err("Seat view unavailable".into());
        }
        if position.at.is_some_and(|at| at > 8_640_000_000_000_000)
            || !view["logMessages"].is_array()
        {
            return Err(INCOMPLETE.into());
        }
        match &mut self.output {
            Output::Replay(tape) => {
                self.prints.visit(view);
                tape.push(self.selected, position)
            }
            Output::Lines(lines) => {
                lines.append(position.view, self.frame["structured"] == true, window)
            }
            Output::Page { after, rows } => {
                // Include one preceding board for the first patch. A cursor
                // from an abandoned fork will fail the exact search in log().
                if let Some(start) = after {
                    if i64::from(rev) < *start || rows.len() > PAGE_SIZE {
                        return Ok(());
                    }
                } else if rows.len() > RECENT {
                    rows.pop_front();
                }
                rows.push_back(position);
                Ok(())
            }
        }
    }

    pub(in super::super) fn finish(self) -> Result<Value, String> {
        let clicks = self.clicks;
        self.finish_with(clicks)
    }

    pub(in super::super) fn finish_with(
        self,
        clicks: Option<(usize, usize)>,
    ) -> Result<Value, String> {
        if self.last.is_none() {
            return Err(INCOMPLETE.into());
        }
        match self.output {
            Output::Replay(tape) => {
                tape.finish(self.frame, self.brief, self.selected, clicks, self.prints)
            }
            Output::Lines(lines) => Ok(Value::Array(lines.lines)),
            Output::Page { rows, .. } => log(self.frame, rows.into(), self.prints),
        }
    }
}
