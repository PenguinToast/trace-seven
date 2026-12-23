//! Routing data travels beside a rendered board, never inside the public wire.
//! An observer receives an invalidation, then proves its grant again. Only
//! the matching owner can receive a seat's already rendered snapshot.
use super::{opponent::Pace, pointers::Targets};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Board {
    pub id: String,
    pub revision: i32,
    pub room: bool,
    pub finished: bool,
    pub spectator_chat: bool,
    pub opponent: Option<Pace>,
    pub pointers: Option<Arc<Targets>>,
    pub portraits: Option<super::portraits::Seats>,
}

#[derive(PartialEq, Eq)]
pub(super) struct Waiting {
    pub table: super::audience::Table,
    pub address: String,
}

pub(super) struct Snapshot {
    pub board: Board,
    pub wire: Value,
}

pub(super) enum Notice {
    LobbyChat,
    Seat { owner: String, snapshot: Snapshot },
}
