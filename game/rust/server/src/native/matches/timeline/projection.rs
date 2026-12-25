//! The issuing module owns both historical boards. A reader receives only
//! its grant's finished document. The grant follows the board through
//! compact playback and cannot be inferred from UI orientation.
use super::super::perspective;
use super::super::{delivery::Player, spectator::Watch};
use super::{ManualMatch, Point, Result, Side, Value, View};
use serde::Serialize;
use serde_json::json;
use trace7_live::manual::view::SeatBoard;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(transparent)]
pub(in crate::native::matches) struct Projected {
    #[serde(skip)]
    grant: View,
    board: Value,
}

impl Projected {
    pub(in crate::native::matches) fn grant(&self) -> View {
        self.grant
    }
    pub(in crate::native::matches) fn into_value(self) -> Value {
        self.board
    }

    /// A recording owns its seat board. Reuse it after applying the same
    /// disclosure checks as a seat selected from a pair of live boards.
    pub(super) fn recorded_seat<T>(
        seat: SeatBoard,
        attach: impl FnOnce(&mut Value) -> T,
    ) -> Result<(Self, T)> {
        let grant = View::Seat(seat.seat());
        let (mut board, _) = seat.into_parts();
        let context = attach(&mut board);
        Ok((
            Self {
                grant,
                board: perspective::recorded_seat(board)?,
            },
            context,
        ))
    }

    /// Demonstrations get a seat issued by the engine. No caller can pass
    /// a JSON board and claim that it belongs to a particular audience.
    pub(in crate::native::matches) fn demonstration(
        seat: SeatBoard,
        messages: &[Value],
        count: usize,
    ) -> Self {
        let grant = View::Seat(seat.seat());
        let board = seat.finish(|v| {
            v.as_object_mut().expect("seat board").remove("log");
            v["logCount"] = count.into();
            v["logMessages"] = json!(messages);
        });
        Self { grant, board }
    }

    /// Only a full grant can expose order, even to a moderator. Bind
    /// the disclosure to the historical board, never a bare JSON value.
    fn add_decks(&mut self, game: &ManualMatch) {
        if self.grant != View::Full {
            return;
        }
        for side in super::SIDES {
            self.board[side.name()]["deckOrder"] = game
                .trusted_game()
                .player(side)
                .deck
                .iter()
                .map(|p| Value::from(trace7_live::manual::card(p.id).id.as_str()))
                .collect();
        }
    }

    pub(super) fn for_recording(mut self, game: &ManualMatch, side: Side) -> Self {
        self.add_decks(game);
        if self.grant == View::Full {
            self.board["side"] = side.name().into();
        }
        self
    }

    fn for_observer(mut self, game: &ManualMatch) -> Result<Value> {
        perspective::ReadOnly::Observer.filter(&mut self.board)?;
        self.add_decks(game);
        Ok(self.board)
    }

    #[cfg(test)]
    pub(in crate::native::matches) fn full_decks_for_test(&mut self, game: &ManualMatch) {
        self.add_decks(game);
    }

    #[cfg(test)]
    pub(in crate::native::matches) fn for_test(grant: View, board: Value) -> Self {
        Self { grant, board }
    }
    #[cfg(test)]
    pub(in crate::native::matches) fn test_mut(&mut self) -> &mut Value {
        &mut self.board
    }
}

impl std::ops::Deref for Projected {
    type Target = Value;
    fn deref(&self) -> &Value {
        &self.board
    }
}

impl Point {
    /// Match a live grant to its authenticated head, including its deal
    /// and registered formats. A seat alone never identifies a document.
    fn check_head(&self, table: &super::Match) -> Result<()> {
        if !self.frame.matches_scope(&table.binding(table.head)) {
            return Err(super::super::INVALID.into());
        }
        Ok(())
    }

    /// A signed step authenticates the saved boards. Live controls, deck
    /// order and pointer targets must come from that same materialization.
    pub(in crate::native::matches) fn check_live(
        &self,
        table: &super::Match,
        game: &ManualMatch,
    ) -> Result<()> {
        if !self.source.matches(game) {
            return Err(super::super::INVALID.into());
        }
        self.check_head(table)
    }

    pub(super) fn projected_for(&self, grant: View) -> Result<Projected> {
        let name = grant.name();
        let board = if let Some(tracks) = &self.observers
            && matches!(grant, View::Full | View::Public)
        {
            let track = &tracks[usize::from(grant == View::Full)];
            perspective::with_history(&self.views, &track.history, &track.masked, name)?
        } else {
            perspective::recorded(&self.views, &self.masked, name)?
        };
        Ok(Projected { grant, board })
    }

    pub(in crate::native::matches) fn watch(
        &self,
        viewer: Watch<'_>,
        game: &ManualMatch,
    ) -> Result<Value> {
        self.check_live(viewer.table(), game)?;
        self.projected_for(viewer.grant())?.for_observer(game)
    }

    pub(in crate::native::matches) fn read_only_player(
        &self,
        player: Player<'_>,
        game: &ManualMatch,
    ) -> Result<Projected> {
        self.check_live(player.table(), game)?;
        self.projected_for(View::Seat(player.seat()))
    }

    pub(in crate::native::matches) fn interactive(
        &self,
        player: Player<'_>,
        game: &ManualMatch,
    ) -> Result<Projected> {
        let m = player.table();
        self.check_live(m, game)?;
        let side = player.seat();
        let mut board = self.views[side as usize].clone();
        m.attach_controls(game, &self.timing, side, &mut board);
        if side == Side::Runner {
            self.aliases.mask_controls(&mut board);
        }
        if m.open_lesson_hand(side) {
            let other = side.other();
            let hand = &self.views[other as usize][other.name()]["hand"];
            // A teaching aid may name the other cards, never copy owner
            // annotations or physical handles into the student's controls.
            board[other.name()]["hand"] = hand
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(index, face)| json!({"uid":format!("lesson-{index}"),"id":face["id"]}))
                .collect();
        }
        Ok(Projected {
            grant: View::Seat(side),
            board,
        })
    }

    #[cfg(test)]
    pub(in crate::native::matches) fn perspective(&self, name: &str) -> Result<Value> {
        Ok(self.projected_for(View::audience(name)?)?.into_value())
    }
}
