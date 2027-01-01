//! A completed match can have no winning seat. The phase, seat and reason
//! are already in each frame, so the wire result is derived from them.
use crate::{Game, Phase, Side};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "&'static str")]
pub enum GameResult {
    Won(Side),
    Draw,
}

impl GameResult {
    pub fn winning_side(self) -> Option<Side> {
        match self {
            Self::Won(side) => Some(side),
            Self::Draw => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Won(side) => side.name(),
            Self::Draw => "draw",
        }
    }
}

impl From<Side> for GameResult {
    fn from(side: Side) -> Self {
        Self::Won(side)
    }
}

impl From<GameResult> for &'static str {
    fn from(result: GameResult) -> Self {
        result.name()
    }
}

impl TryFrom<String> for GameResult {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        match name.as_str() {
            "corp" => Ok(Self::Won(Side::Corp)),
            "runner" => Ok(Self::Won(Side::Runner)),
            "draw" => Ok(Self::Draw),
            _ => Err("Invalid game result"),
        }
    }
}

impl Game {
    pub fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// Read both live thresholds together. Removal or suppression of
    /// an ability can change the result without any movement of points.
    pub(crate) fn point_result(&self) -> Option<GameResult> {
        match (
            self.has_winning_score(Side::Corp),
            self.has_winning_score(Side::Runner),
        ) {
            (true, true) => Some(GameResult::Draw),
            (true, false) => Some(GameResult::Won(Side::Corp)),
            (false, true) => Some(GameResult::Won(Side::Runner)),
            (false, false) => None,
        }
    }

    pub fn result(&self) -> Option<GameResult> {
        self.is_finished()
            .then(|| self.winner.map_or(GameResult::Draw, GameResult::Won))
    }

    /// Check the recorded result without recomputing historical point totals
    /// or other rules from a later version.
    pub(crate) fn valid_result(&self) -> bool {
        match self.result() {
            None => self.winner.is_none() && self.reason.is_none(),
            Some(GameResult::Draw) => self.reason.as_deref() == Some("simultaneousPoints"),
            Some(GameResult::Won(_)) => self
                .reason
                .as_deref()
                .is_some_and(|r| r != "simultaneousPoints"),
        }
    }
}
