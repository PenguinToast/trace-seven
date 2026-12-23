//! Derive live routing permissions from the same authorized match and head
//! used to render this audience's view. The wire payload is never authority.
use super::{ManualMatch, Match, Point, Side, now};
use crate::native::{
    commands,
    delivery::{Board, Notice, Snapshot},
    opponent::Pace,
    pointers::Targets,
    portraits::Seats,
};
use serde_json::json;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(super) enum Audience {
    Player(Side),
    Viewer,
    Admin,
}

impl Match {
    pub(super) fn delivery(&self, game: &ManualMatch, point: &Point, audience: Audience) -> Board {
        let g = game.trusted_game();
        let room = self.option("room").is_string();
        let live = self.winner.is_none() && self.active(now());
        let opponent = match audience {
            Audience::Player(side)
                if live
                    && self.owner(side.other()) == "AI"
                    && self.paused_from().is_none()
                    && g.side != side =>
            {
                Some(Pace::visible(
                    g.phase_name(),
                    point.resources[side as usize],
                ))
            }
            _ => None,
        };
        let can_point = match audience {
            Audience::Player(_) => room,
            Audience::Viewer => true,
            Audience::Admin => false,
        };
        let pointers = (live
            && can_point
            && self.option("livePointers") == true
            && commands::valid_id(&self.id))
        .then(|| {
            let seat = if let Audience::Player(side) = audience {
                Some(side)
            } else {
                None
            };
            Arc::new(Targets::installed(
                g,
                seat,
                self.open_expires_at
                    .into_iter()
                    .chain(self.guest_expires_at)
                    .min(),
            ))
        });
        Board {
            id: self.id.clone(),
            revision: self.revision,
            room,
            finished: self.winner.is_some(),
            spectator_chat: matches!(audience, Audience::Viewer) && self.spectator_chat(),
            opponent,
            pointers,
            portraits: if live && room && !matches!(audience, Audience::Admin) {
                Seats::new(
                    &self.id,
                    super::SIDES.map(|s| self.seats[s].account.then(|| self.owner(s))),
                )
            } else {
                None
            },
        }
    }

    pub(super) fn notice(&self, game: &ManualMatch, point: &Point, side: Side) -> Notice {
        Notice::Seat {
            owner: self.owner(side).into(),
            snapshot: Snapshot {
                board: self.delivery(game, point, Audience::Player(side)),
                wire: json!({"snapshot":self.snapshot(game,point,side)}),
            },
        }
    }
}
