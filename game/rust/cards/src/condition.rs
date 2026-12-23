//! A condition's play instruction identifies the host and the preparation
//! required before attachment. Its ongoing text lives on the hosted copy.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Host {
    FacedownAgenda,
    Connection,
    Ice,
    RezzedIce { prompt_host: bool },
    RezzedBioroid,
    RezFree { bioroid: bool },
}

impl Host {
    pub fn prompt(self) -> &'static str {
        match self {
            Self::RezFree { .. } => "Rez a piece of ice for free",
            Self::FacedownAgenda | Self::Connection | Self::RezzedIce { prompt_host: true } => {
                "Host"
            }
            _ => "Choose ice",
        }
    }
}
