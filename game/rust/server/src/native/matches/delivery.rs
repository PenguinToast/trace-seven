//! Derive live routing permissions from the same authorized match and head
//! used to render this audience's view. The wire payload is never authority.
use super::{ManualMatch, Match, Point, Result, Side, now};
use crate::native::Identity;

/// Bind a requested board or history to a validated seat of this exact
/// match. A push has no requester, so derive its destination from the
/// same binding used to render it. No caller supplies a second seat.
#[derive(Clone, Copy)]
pub(super) struct Player<'a> {
    table: &'a Match,
    seat: Side,
}

impl<'a> Player<'a> {
    pub(super) fn authenticate(table: &'a Match, who: &Identity) -> Result<Self> {
        let seat = table.player(&who.owner, who.user.is_some())?;
        Ok(Self { table, seat })
    }

    /// A retired room guest or an AI has no socket destination. Skip
    /// that address while continuing to notify any other active seat.
    /// A publisher may enqueue an addressed notice for another player.
    /// It must never receive that player's read capability.
    pub(super) fn notification(
        table: &'a Match,
        seat: Side,
        game: &ManualMatch,
        point: &Point,
    ) -> Result<Option<Notice>> {
        let owner = table.owner(seat);
        if owner == "AI" || table.player(owner, table.seats[seat].account).ok() != Some(seat) {
            return Ok(None);
        }
        Self { table, seat }.notice(game, point).map(Some)
    }

    pub(super) fn table(self) -> &'a Match {
        self.table
    }
    pub(super) fn seat(self) -> Side {
        self.seat
    }

    #[cfg(test)]
    pub(super) fn for_test(table: &'a Match, seat: Side) -> Self {
        Self { table, seat }
    }
}

use crate::native::{
    commands,
    delivery::{Board, Notice},
    opponent::Pace,
    peer::Destination,
    pointers::Targets,
    portraits::{Portraits, Seats},
};
use serde_json::{Value, json};
use std::sync::Arc;

/// Only a bound player can issue a payload. Replicas need its address and
/// the local registry needs its routing flags. Neither can open the body.
pub(in crate::native) struct Addressed {
    owner: String,
    account: bool,
    board: Board,
    wire: Value,
}

impl Addressed {
    pub(in crate::native) fn route(&self) -> (&str, &str) {
        (&self.board.id, &self.owner)
    }

    pub(in crate::native) fn owner(&self) -> &str {
        &self.owner
    }

    pub(in crate::native) fn board(&self) -> &Board {
        &self.board
    }

    pub(in crate::native) fn accepts(&self, owner: &str, member: bool) -> bool {
        self.owner == owner && self.account == member && (member || !self.board.room)
    }

    pub(in crate::native) fn for_peer(&self, target: Destination<'_>) -> Option<&Value> {
        let who = target.identity();
        self.accepts(&who.owner, who.user.is_some())
            .then_some(&self.wire)
    }

    pub(in crate::native) async fn attach_portraits(
        &mut self,
        cache: &Portraits,
        db: &(impl tokio_postgres::GenericClient + Sync),
    ) -> std::result::Result<(), tokio_postgres::Error> {
        if let Some(seats) = &mut self.board.portraits {
            self.wire["snapshot"]["portraits"] = cache.get(db, seats).await?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::native) fn for_test(
        owner: &str,
        account: bool,
        board: Board,
        wire: Value,
    ) -> Self {
        Self {
            owner: owner.into(),
            account,
            board,
            wire,
        }
    }
}

impl Player<'_> {
    pub(super) fn notice(self, game: &ManualMatch, point: &Point) -> Result<Notice> {
        let owner = self.table.owner(self.seat);
        let account = self.table.seats[self.seat].account;
        Ok(Notice::Seat(Addressed {
            owner: owner.into(),
            account,
            board: self
                .table
                .delivery(game, point, Audience::Player(self.seat))?,
            wire: json!({"snapshot":self.snapshot(game, point)?}),
        }))
    }
}

#[derive(Clone, Copy)]
pub(super) enum Audience {
    Player(Side),
    Viewer,
    Admin,
}

impl Match {
    pub(super) fn delivery(
        &self,
        game: &ManualMatch,
        point: &Point,
        audience: Audience,
    ) -> Result<Board> {
        point.check_live(self, game)?;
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
                Some(Pace::visible(g.phase_name(), point.resources_changed(side)))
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
        Ok(Board {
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
        })
    }
}

#[cfg(test)]
#[test]
fn a_misrouted_frame_can_only_be_opened_by_the_addressed_socket() {
    let socket = |owner: &str, member: bool| {
        Identity::fixture(owner.into(), member.then(|| "signed in".into()), None)
    };
    let board = Board {
        id: "room".into(),
        revision: 8,
        room: true,
        finished: false,
        spectator_chat: false,
        opponent: None,
        pointers: None,
        portraits: None,
    };
    let wire = json!({"snapshot":{"view":{"hand":["secret"]}}});
    let frame = Addressed::for_test("first", true, board.clone(), wire.clone());
    let first = socket("first", true);
    let other = socket("second", true);
    let guest = socket("first", false);
    let open =
        |payload: &Addressed, who: &Identity| payload.for_peer(Destination::for_test(who)).cloned();

    // Do not rely on the registry to have delivered to the right queue.
    assert_eq!(open(&frame, &other), None);
    assert_eq!(open(&frame, &guest), None);
    assert_eq!(open(&frame, &first), Some(wire.clone()));
    let historical = Addressed::for_test("first", false, board.clone(), wire.clone());
    assert_eq!(open(&historical, &guest), None);

    // A pending solo push must not cross the guest-to-account transition.
    let solo = Addressed::for_test(
        "first",
        false,
        Board {
            room: false,
            ..board
        },
        wire.clone(),
    );
    assert_eq!(open(&solo, &guest), Some(wire));
    assert_eq!(open(&solo, &first), None);
}
