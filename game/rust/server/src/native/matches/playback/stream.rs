//! Verify each projected position while the database cursor still owns it.
//! Retain the response and its immediate context, never a second full tape.
use super::{
    Format, INCOMPLETE, INVALID, Position, RECENT, Side, Step, View, available, detail_after,
    first_new_line, log_through, messages, page::Page, playback_move, recorded, seat, tape::Tape,
};
use serde_json::{Value, json};
use std::collections::VecDeque;

enum Output {
    Lines(Lines),
    Recent(VecDeque<Position>),
    Page(Box<Page>),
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
    side: Side,
    grant: View,
    through: i64,
    last: Option<i32>,
    clicks: Option<(usize, usize)>,
    output: Output,
    pub(in super::super) prints: super::RecordingPrints,
}

impl<'a> Stream<'a> {
    /// Synthetic fixtures supply only the solver's own seat. Production
    /// streams require the caller's independently authorized scope.
    #[cfg(test)]
    pub(in super::super) fn new(
        op: &str,
        frame: &'a Value,
        brief: &'a Value,
    ) -> Result<Self, String> {
        let actor = super::side(&brief["side"])?;
        match op {
            "log" => (),
            "replay" if !brief["winner"].is_null() && frame["perspective"] == actor.name() => (),
            _ => return Err(INVALID.into()),
        }
        Self::granted(op, frame, brief, actor, View::Seat(actor))
    }

    /// The native caller already resolved both the seat and the requested
    /// perspective under the transaction that fetched the match.
    pub(in super::super) fn granted(
        op: &str,
        frame: &'a Value,
        brief: &'a Value,
        side: Side,
        grant: View,
    ) -> Result<Self, String> {
        available(brief)?;
        if brief["side"] != side.name()
            || !matches!(op, "log" | "replay" | "adminReplay")
            || (op == "adminReplay" && grant != View::Full)
            || (op != "log" && grant == View::Public)
        {
            return Err(INVALID.into());
        }
        let (through, output) = if op == "log" {
            let through = log_through(frame, brief)?;
            let output = if frame["details"] == true {
                match detail_after(frame, through)? {
                    Some(after) => Output::Page(Box::new(Page::forward(after))),
                    None => Output::Recent(VecDeque::new()),
                }
            } else {
                Output::Lines(Lines::default())
            };
            (through, output)
        } else {
            let format = Format::requested(frame)?;
            (
                i64::MAX,
                Output::Replay(Box::new(Tape::new(format, frame, brief)?)),
            )
        };
        Ok(Self {
            frame,
            brief,
            side,
            grant,
            through,
            last: None,
            clicks: (matches!(&output, Output::Replay(tape) if tape.format == Format::Playback)
                && frame["stats"] == true
                && grant == View::Seat(side))
            .then_some((0, 0)),
            output,
            prints: Default::default(),
        })
    }

    pub(in super::super) fn needs_caption(&self) -> bool {
        matches!(&self.output, Output::Replay(tape) if tape.format != Format::Playback)
    }

    /// Native reads know the selected suffix in advance. Archives can also
    /// supply a whole branch, in which case we keep the rolling suffix.
    pub(in super::super) fn start_page(&mut self, path: &[(i32, i32)]) {
        if self.last.is_none()
            && matches!(self.output, Output::Recent(_))
            && let Some(&(first, _)) = path.first()
            && ((first == 0 && path.len() <= RECENT) || path.len() == RECENT + 1)
        {
            self.output = Output::Page(Box::new(Page::recent(first, path.len())));
        }
    }

    /// Stop projecting boards only. The caller still authenticates the
    /// remainder of the branch and checks the recording deadline.
    pub(in super::super) fn page_complete(&self) -> bool {
        matches!(&self.output, Output::Page(page) if page.complete())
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
        if view.grant() != self.grant {
            return Err("Seat view unavailable".into());
        }
        // Concession and cancellation can occur without priority.
        let actor = match (rev, by) {
            (0, None) => self.side,
            (1.., Some(actor)) => actor,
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
        let disclose = self.grant == View::Full || self.grant == View::Seat(actor);
        let actor = actor.name();
        let movement = if !matches!(self.output, Output::Replay(_)) {
            Value::Null
        } else if rev == 0 {
            json!({"kind":"opening"})
        } else if kind == "preference" {
            json!({"kind":"preference","actor":actor})
        } else if let Some(detail) = detail
            && disclose
        {
            detail.movement(actor)
        } else if let Some(group) = group
            && disclose
            && kind == group.kind()
        {
            group.movement(actor)
        } else {
            playback_move(actor, self.grant.name(), &kind, &label, message)
        };
        seat(&view["decision"])?;
        self.receive(
            Position {
                rev,
                at,
                view: recorded(view)?,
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
        let view = position.view.as_value();
        let orientation = match self.grant {
            View::Seat(side) => side,
            View::Full => self.side,
            View::Public => Side::Runner,
        };
        if position.view.grant != self.grant
            || view["side"] != orientation.name()
            || (self.grant != View::Full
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
        self.last = Some(rev);
        match &mut self.output {
            Output::Replay(tape) => {
                self.prints.visit(view);
                tape.push(self.grant.name(), position)
            }
            Output::Lines(lines) => lines.append(
                position.view.value,
                self.frame["structured"] == true,
                window,
            ),
            Output::Page(page) => page.push(position, &mut self.prints),
            Output::Recent(rows) => {
                if rows.len() > RECENT {
                    rows.pop_front();
                }
                rows.push_back(position);
                Ok(())
            }
        }
    }

    // Imported histories compute these totals from their own annotations.
    // Use the same format and seat grant as a streamed native history.
    pub(in super::super) fn recorded_clicks(
        &mut self,
        read: impl FnOnce() -> Option<(usize, usize)>,
    ) {
        if self.clicks.is_some() {
            self.clicks = read();
        }
    }

    pub(in super::super) fn finish(self) -> Result<Value, String> {
        if self.last.is_none() {
            return Err(INCOMPLETE.into());
        }
        match self.output {
            Output::Replay(tape) => tape.finish(
                self.frame,
                self.brief,
                self.grant.name(),
                self.clicks,
                self.prints,
            ),
            Output::Lines(lines) => Ok(Value::Array(lines.lines)),
            Output::Page(page) => page.finish(self.prints),
            Output::Recent(rows) => {
                let mut page = Page::recent(rows.front().ok_or(INCOMPLETE)?.rev, rows.len());
                let mut prints = self.prints;
                for position in rows {
                    page.push(position, &mut prints)?;
                }
                page.finish(prints)
            }
        }
    }
}
