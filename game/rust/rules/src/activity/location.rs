//! Capture the physical zone before a move can change a face, rotate a
//! handle or resume the outer breach. Only installed cards have a server.
use super::{Game, Piece, Side, Uid};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Location {
    Hand,
    Deck,
    Discard,
    Installed(Option<String>),
    Hosted,
    Resolving,
    Other,
}

impl Location {
    pub fn zone(&self) -> &'static str {
        match self {
            Self::Hand => "hand",
            Self::Deck => "deck",
            Self::Discard => "discard",
            Self::Installed(_) => "installed",
            Self::Hosted => "hosted",
            Self::Resolving => "resolving",
            Self::Other => "other",
        }
    }

    pub fn origin(&self, owner: Side) -> Option<&str> {
        if owner != Side::Corp {
            return None;
        }
        match self {
            Self::Hand => Some("hq"),
            Self::Deck => Some("rd"),
            Self::Discard => Some("archives"),
            Self::Installed(server) => server.as_deref(),
            _ => None,
        }
    }
}

impl Game {
    pub(crate) fn location_before_move(&self, uid: Uid) -> Location {
        let contains = |pieces: &[Piece]| pieces.iter().any(|p| p.uid == uid);
        for server in &self.servers {
            if contains(&server.root) || contains(&server.ice) {
                return Location::Installed(Some(server.id.clone()));
            }
        }
        if contains(&self.rig) {
            return Location::Installed(None);
        }
        if contains(&self.hosted) {
            return Location::Hosted;
        }
        for player in [&self.corp, &self.runner] {
            if contains(&player.hand) {
                return Location::Hand;
            }
            if contains(&player.discard) {
                return Location::Discard;
            }
            if contains(&player.resolving) {
                return Location::Resolving;
            }
            if contains(&player.deck) {
                return Location::Deck;
            }
        }
        Location::Other
    }
}
