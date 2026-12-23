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
    Scored,
    Other,
    Aside,
    /// Public cards set aside from R&D keep that access origin until they
    /// leave the set. They are no longer in the deck or resolving a play.
    SetAsideRd,
}

impl Location {
    /// Legacy return receipts did not distinguish held and installed
    /// cards. A hidden print alone cannot establish a public board slot.
    pub(super) fn unknown() -> Self {
        Self::Other
    }

    pub fn zone(&self) -> &'static str {
        match self {
            Self::Hand => "hand",
            Self::Deck => "deck",
            Self::Discard => "discard",
            Self::Installed(_) => "installed",
            Self::Hosted => "hosted",
            Self::Resolving => "resolving",
            Self::Scored => "scored",
            Self::Other | Self::SetAsideRd => "other",
            Self::Aside => "aside",
        }
    }

    pub fn origin(&self, owner: Side) -> Option<&str> {
        if owner != Side::Corp {
            return None;
        }
        match self {
            Self::Hand => Some("hq"),
            Self::Deck | Self::SetAsideRd => Some("rd"),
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
            if contains(&player.scored) {
                return Location::Scored;
            }
            if contains(&player.hand) {
                return Location::Hand;
            }
            if contains(&player.discard) {
                return Location::Discard;
            }
            if contains(&player.resolving) {
                return if self.is_set_aside_from_rd(uid) {
                    Location::SetAsideRd
                } else {
                    Location::Resolving
                };
            }
            if contains(&player.deck) {
                return Location::Deck;
            }
        }
        Location::Other
    }
}

impl Game {
    /// Resolve from the same visibility predicate as the hand itself,
    /// while the original copy is still in HQ.
    pub(crate) fn announce_known_install(&mut self, uid: crate::Uid) -> bool {
        let Some(card) = self.corp.hand.iter().find(|p| p.uid == uid) else {
            return false;
        };
        if !(crate::visibility::Board {
            g: self,
            seat: Side::Runner,
        })
        .hand_visible(Side::Corp)(card)
        {
            return false;
        }
        self.record_occurrence(super::Occurrence::KnownHqInstall(card.id));
        true
    }

    /// The pre-move hand copy and new board slot may have different handles.
    /// Resolve the host now, before install abilities can move either copy.
    pub(crate) fn record_install(
        &mut self,
        card: super::Source,
        original: super::Source,
        from: Location,
        swap: Option<(super::Source, bool)>,
    ) -> Option<crate::EventRef> {
        self.activity.as_ref()?;
        let hand = (from == Location::Hand).then_some(original);
        let installed = self.piece(card.uid);
        let public = installed.is_some_and(|p| {
            crate::visibility::Board {
                g: self,
                seat: card.print.card().side.other(),
            }
            .visible(p, crate::visibility::Zone::Installed)
        });
        let host = installed
            .and_then(|p| p.host)
            .and_then(|uid| self.piece(uid))
            .map(super::Source::from);
        let click_cost = self.queue.installed_clicks(card.uid);
        let server = if card.print.card().side == Side::Corp {
            self.servers
                .iter()
                .find(|s| s.ice.iter().chain(&s.root).any(|p| p.uid == card.uid))
                .map(|s| s.id.clone())
        } else {
            None
        };
        let receipt = self.record_occurrence(super::Occurrence::Installed {
            public,
            server,
            click_cost,
            card,
            from,
            hand,
            host,
            swap,
        });
        self.settle_payment(super::PaymentReason::Install(card.uid), receipt);
        self.resolved_by(receipt);
        receipt
    }
}
