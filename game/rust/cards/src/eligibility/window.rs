//! A paid opportunity, independent of the instruction that opened it.
//! Preferences and signed preparations use the same stable wire keys.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "&'static str")]
pub enum PaidWindow {
    Start,
    Response,
    End,
    Initiation,
    ApproachIce,
    EncounterIce,
    Movement,
    Inward,
    ApproachServer,
}

use PaidWindow::*;

pub const WINDOWS: &[PaidWindow] = &[
    Start,
    Response,
    End,
    Initiation,
    ApproachIce,
    EncounterIce,
    Movement,
    Inward,
    ApproachServer,
];

impl PaidWindow {
    pub const fn key(self) -> &'static str {
        match self {
            Start => "start-window",
            Response => "response",
            End => "end-window",
            Initiation => "initiation",
            ApproachIce => "approach-ice",
            EncounterIce => "encounter-ice",
            Movement => "movement",
            Inward => "inward",
            ApproachServer => "approach-server",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        WINDOWS.iter().copied().find(|window| window.key() == key)
    }
}

impl From<PaidWindow> for &'static str {
    fn from(window: PaidWindow) -> Self {
        window.key()
    }
}

impl TryFrom<String> for PaidWindow {
    type Error = &'static str;

    fn try_from(key: String) -> Result<Self, Self::Error> {
        Self::parse(&key).ok_or("Unknown paid window")
    }
}
