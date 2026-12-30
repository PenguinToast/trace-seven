//! An optional Runner selection commits physical copies together. The
//! printed continuation receives the result after the movement is settled.
use super::RunnerPile;
use crate::Effect;
use serde::{Deserialize, Serialize};
use trace7_catalog::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GripCards {
    Any,
    Equipment,
    Programs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Movement {
    TrashGrip(GripCards),
    TrashInstalled,
    BottomGrip,
}

impl Movement {
    pub const fn select(self, limit: Option<u8>) -> Effect {
        Effect::RunnerPile(RunnerPile::MoveCards {
            movement: self,
            limit,
        })
    }

    pub fn accepts(self, kind: Kind) -> bool {
        match self {
            Self::TrashGrip(GripCards::Programs) => kind == Kind::Program,
            Self::TrashGrip(GripCards::Equipment) => matches!(kind, Kind::Hardware | Kind::Program),
            _ => true,
        }
    }

    pub fn verb(self) -> &'static str {
        match self {
            Self::BottomGrip => "Bottom",
            _ => "Trash",
        }
    }

    pub fn purpose(self) -> Option<crate::selection::PickPurpose> {
        match self {
            Self::TrashGrip(GripCards::Equipment) | Self::TrashInstalled => None,
            Self::TrashGrip(_) => Some(crate::selection::PickPurpose::Trash),
            Self::BottomGrip => Some(crate::selection::PickPurpose::Order),
        }
    }

    pub fn prompt(self) -> &'static str {
        match self {
            Self::TrashGrip(GripCards::Equipment) | Self::TrashInstalled => "Trash",
            Self::TrashGrip(GripCards::Programs) => "Choose programs to trash",
            Self::TrashGrip(GripCards::Any) => "Choose cards to trash",
            Self::BottomGrip => "Bottom of stack",
        }
    }
}
