//! One authorized seat, scoped to a single branch read. A live Point must
//! have both seats and all observer tracks. A replay or history for one
//! seat can instead carry just that audience's receipt numbering forward.
use super::super::{Decision, DecisionPoint, Projected};
use super::{Events, Frame, ManualMatch, Match, Mode, Result, Side, action, board};
use crate::native::matches::receipts::{Anchors, Cursor, Projection};
use serde_json::json;

struct Previous {
    step: u32,
    game: ManualMatch,
    cursor: Cursor,
    anchors: Anchors,
}

pub(in super::super) struct SeatReader {
    side: Side,
    previous: Option<Previous>,
}

impl SeatReader {
    pub(in super::super) fn new(side: Side) -> Self {
        Self {
            side,
            previous: None,
        }
    }

    fn next<T>(
        &mut self,
        table: &Match,
        frame: &Frame,
        base: Option<&Frame>,
        render: impl FnOnce(&ManualMatch, &Events<'_>, Side, &str) -> Result<(T, Projection)>,
    ) -> Result<(T, Option<Decision>, Option<u64>)> {
        let (game, facts) = table.decode(frame, Mode::Playback)?;
        let previous = self
            .previous
            .take()
            .filter(|p| Some(p.step) == frame.parent());
        let prior = previous.as_ref().map(|p| (&p.game, None));
        let activity = facts.activity.unwrap_or_default();
        let (decision, mut events) =
            table.transition(frame, base, prior, &game, facts.decision, &activity)?;
        // When a page skips a prefix, resume from the signed cursor. Once
        // rendering starts, use this build's actual caption and event counts.
        if let Some(last) = previous {
            let i = self.side as usize;
            events.log[i] = last.cursor.logs;
            events.counts[i] = last.cursor.events;
            events.anchors[i] = last.anchors;
        } else {
            facts.seek.apply(&mut events);
        }
        let (actor, kind) = action(decision.as_ref());
        let (value, projection) = render(&game, &events, actor, kind)?;
        self.previous = Some(Previous {
            step: frame.step(),
            game,
            cursor: projection.cursor,
            anchors: projection.anchors,
        });
        Ok((value, decision, facts.at))
    }

    pub(in super::super) fn board(
        &mut self,
        table: &Match,
        frame: &Frame,
        base: Option<&Frame>,
    ) -> Result<(Projected, Option<Decision>, Option<u64>)> {
        let seat = self.side;
        self.next(table, frame, base, |game, events, actor, kind| {
            let board = trace7_live::manual::view::seat_board(game.trusted_game(), seat, None);
            Projected::recorded_seat(board, |view| events.project(game, seat, actor, kind, view))
        })
    }

    pub(in super::super) fn history(
        &mut self,
        table: &Match,
        frame: &Frame,
        base: Option<&Frame>,
    ) -> Result<Option<DecisionPoint>> {
        let seat = self.side;
        let turn = self
            .previous
            .as_ref()
            .filter(|_| table.option("puzzle").is_string())
            .map(|p| {
                let state = p.game.trusted_game();
                crate::native::matches::solver_turn(i64::from(state.turn), seat, state.active)
            });
        let (view, decision, _) = self.next(table, frame, base, |game, events, actor, kind| {
            // Captions come from the journal. A terminal caption can also
            // name a rule supplied by the seat's result projection.
            let mut view = if game.trusted_game().outcome.is_some() {
                board::view(game, seat)
            } else {
                json!({})
            };
            let projection = events.project(game, seat, actor, kind, &mut view);
            Ok((view, projection))
        })?;
        Ok(decision.map(|d| {
            let parent = frame.parent().expect("verified decision parent") as i32;
            let mut point = d.with_event(parent, seat, &view);
            point.free = table.free_decision(parent, seat, &d);
            if let Some(turn) = turn {
                point.turn = turn;
            }
            point
        }))
    }
}
