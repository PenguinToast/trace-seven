//! A match freezes exactly two registrations. Optional credentials, user
//! preferences and mode-specific data never become an alternative seat list.
use super::{INVALID, Result, Seats, Side};
use crate::native::rooms::deck::{DeckSlot, Seat};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    ops::{Index, IndexMut},
};
use trace7_command::Side as RoomSide;

pub(in crate::native) fn live_side(side: RoomSide) -> Side {
    match side {
        RoomSide::Corp => Side::Corp,
        RoomSide::Runner => Side::Runner,
    }
}

pub(in crate::native) fn room_side(side: Side) -> RoomSide {
    match side {
        Side::Corp => RoomSide::Corp,
        Side::Runner => RoomSide::Runner,
    }
}

// Expired records keep the format and identity for history. No deck name,
// choices or printings survive expiry. Empty inventories are distinct from
// absent ones, in particular for puzzle setups.
#[derive(Default, Deserialize, Serialize)]
pub(in crate::native) struct Deck {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
    pub format: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards: Option<BTreeMap<String, u32>>,
}

impl DeckSlot for Deck {
    fn absent(&self) -> bool {
        false
    }
}

#[derive(Serialize, Deserialize)]
pub(in crate::native) struct Players {
    corp: Seat<Deck>,
    runner: Seat<Deck>,
}

impl Players {
    pub(super) fn freeze(table: &Seats) -> Result<Self> {
        let player = |side: RoomSide| -> Result<Seat<Deck>> {
            let seat = table.get(&side).ok_or(INVALID)?;
            let deck =
                Deck::deserialize(seat.deck.as_ref().ok_or(INVALID)?).map_err(|_| INVALID)?;
            if seat.owner.is_empty()
                || deck.side != Some(live_side(side))
                || deck.identity.is_none()
                || deck.cards.is_none()
            {
                return Err(INVALID.into());
            }
            Ok(Seat {
                owner: seat.owner.clone(),
                name: seat.name.clone(),
                account: seat.account,
                ready: seat.ready,
                names_table: seat.names_table,
                viewing_consent: seat.viewing_consent.clone(),
                style: seat.style.clone(),
                deck,
            })
        };
        let corp = player(RoomSide::Corp)?;
        let runner = player(RoomSide::Runner)?;
        if corp.owner == runner.owner {
            return Err(INVALID.into());
        }
        Ok(Self { corp, runner })
    }

    pub(super) fn history_only(&mut self) {
        for seat in [&mut self.corp, &mut self.runner] {
            seat.deck.cards = None;
            seat.deck.name = None;
            seat.deck.side = None;
            seat.names_table = false;
            seat.ready = false;
            seat.viewing_consent = None;
            seat.style.printings = None;
        }
    }
}

impl Index<Side> for Players {
    type Output = Seat<Deck>;
    fn index(&self, side: Side) -> &Self::Output {
        match side {
            Side::Corp => &self.corp,
            Side::Runner => &self.runner,
        }
    }
}

impl IndexMut<Side> for Players {
    fn index_mut(&mut self, side: Side) -> &mut Self::Output {
        match side {
            Side::Corp => &mut self.corp,
            Side::Runner => &mut self.runner,
        }
    }
}

// Keep the wire order for pending offers. A repeated owner's consent must
// never count as the other owner's vote, including after a restart.
#[derive(Default, Deserialize, Serialize)]
#[serde(try_from = "Vec<RoomSide>")]
pub(in crate::native) struct Votes(Vec<RoomSide>);

impl TryFrom<Vec<RoomSide>> for Votes {
    type Error = &'static str;
    fn try_from(sides: Vec<RoomSide>) -> std::result::Result<Self, Self::Error> {
        match sides.as_slice() {
            [] | [_] => Ok(Self(sides)),
            [a, b] if a != b => Ok(Self(sides)),
            _ => Err(INVALID),
        }
    }
}

impl Votes {
    pub fn as_slice(&self) -> &[RoomSide] {
        &self.0
    }
    pub fn has(&self, side: Side) -> bool {
        self.0.contains(&room_side(side))
    }
    pub fn both(&self) -> bool {
        self.0.len() == 2
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn list(&self) -> Vec<RoomSide> {
        self.0.clone()
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Score {
    pub turn: u32,
    pub corp: i16,
    pub runner: i16,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DecisionPoint {
    pub rev: i32,
    pub turn: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
    pub phase: String,
    pub side: Side,
    pub label_message: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_message: Option<Value>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Proposal {
    pub proposal: String,
    pub by: Side,
    pub to: i32,
    pub count: usize,
    /// Child revision of the move being reviewed. The target and the
    /// child are both needed across a gap in branch revision numbers.
    pub first: i32,
}

#[derive(Deserialize, Serialize)]
pub(super) struct LastRewind {
    pub by: Side,
    pub branch: i32,
    pub count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<u32>,
}

// A signed reversible action is only individually eligible. This permit
// limits undo to the current uninterrupted actor's suffix of the branch.
// A consensual fork must never revive a permit from an older position.
#[derive(Serialize, Deserialize)]
pub(super) struct FreeRewind {
    by: Side,
    to: i32,
}

impl FreeRewind {
    /// A free rewind is anchored at a specific parent on the retained
    /// branch. Revision numbers may have gaps after a fork.
    pub(super) fn anchored(&self, revisions: &[i32]) -> bool {
        revisions
            .split_last()
            .is_some_and(|(_, ancestors)| ancestors.binary_search(&self.to).is_ok())
    }

    pub fn allows(&self, side: Side, target: i32) -> bool {
        self.by == side && target >= self.to
    }
    pub fn append(window: &mut Option<Self>, side: Side, parent: i32, reversible: bool) {
        if !reversible {
            *window = None;
        } else if window.as_ref().is_none_or(|w| w.by != side) {
            *window = Some(Self {
                by: side,
                to: parent,
            });
        }
    }
    pub fn fork(window: &mut Option<Self>, side: Side, target: i32, consent: bool) {
        if consent
            || window
                .as_ref()
                .is_some_and(|w| w.by != side || target <= w.to)
        {
            *window = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::matches::{Match, test_seats};
    use Side::{Corp, Runner};
    use serde_json::json;

    fn game() -> Value {
        json!({"id":"game", "at":1, "title":"Test", "seed":"seed", "revision":12,
            "branch":2, "head":12, "score":{"turn":3,"corp":0,"runner":-1},
            "room":"table", "seats":test_seats(), "winner":"corp"})
    }

    #[test]
    fn rematch_and_replay_votes_cannot_double_count_or_grant_the_wrong_seat() {
        let mut row = game();
        row["votes"] = json!(["runner", "runner"]);
        assert!(serde_json::from_value::<Match>(row.clone()).is_err());
        row["votes"] = json!(["runner"]);
        row["shares"] = json!(["corp"]);
        row["grantedView"] = json!("runner");
        let mut m: Match = serde_json::from_value(row).unwrap();
        assert_eq!(m.granted(Runner), None);
        m.granted_view = Some(Corp);
        let loaded: Match = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
        assert_eq!(loaded.granted(Runner), Some(Corp));
        assert!(loaded.votes.has(Runner) && !loaded.votes.both());
        assert_eq!(loaded.score.runner, -1);
        assert_eq!(loaded.option("room"), "table");
    }

    #[test]
    fn a_guest_can_only_act_for_an_unclaimed_solo_seat() {
        let mut m: Match = serde_json::from_value(game()).unwrap();
        assert!(m.player("first", false).is_err());
        m.seats[Corp].account = false;
        assert!(m.player("first", false).is_err());
        m.settings.remove("room");
        m.seats[Runner].owner = "AI".into();
        assert_eq!(m.player("first", false).unwrap(), Corp);
        assert!(m.player("AI", false).is_err());
        m.seats[Corp].account = true;
        assert!(m.player("first", false).is_err());
        assert_eq!(m.player("first", true).unwrap(), Corp);
        m.seats[Runner].owner = "first".into();
        assert!(m.player("first", true).is_err());
    }

    #[test]
    fn consent_clears_uninterrupted_undo_even_when_a_reversible_parent_is_restored() {
        let mut window = None;
        FreeRewind::append(&mut window, Corp, 5, true);
        FreeRewind::append(&mut window, Corp, 9, true);
        FreeRewind::fork(&mut window, Corp, 9, false);
        assert!(
            window
                .as_ref()
                .is_some_and(|w| w.allows(Corp, 5) && !w.allows(Runner, 9))
        );
        FreeRewind::append(&mut window, Runner, 9, true);
        FreeRewind::fork(&mut window, Corp, 5, true);
        assert!(window.is_none());
        FreeRewind::append(&mut window, Corp, 5, true);
        let mut row = game();
        row["freeRewind"] = json!(window);
        row.as_object_mut().unwrap().remove("winner");
        let mut restored: Match = serde_json::from_value(row).unwrap();
        let permit = restored.free_rewind.as_ref().unwrap();
        assert!(permit.allows(Corp, 5) && !permit.allows(Corp, 4));
        FreeRewind::append(&mut restored.free_rewind, Corp, 10, false);
        assert!(restored.free_rewind.is_none());
    }

    #[test]
    fn freeze_preserves_admitted_lists_and_refuses_wrong_side_before_dealing() {
        let mut table: Seats = serde_json::from_value(test_seats()).unwrap();
        for (side, seat) in &mut table {
            seat.deck = Some(json!({"name":"Registered","format":"starter","side":side,
                "identity":"id","cards":{"first":3}, "editorNotes":"local copy"}));
        }
        let frozen = Players::freeze(&table).unwrap();
        let output = json!(frozen);
        assert_eq!(output["corp"]["deck"]["cards"]["first"], 3);
        assert!(!output.to_string().contains("editorNotes"));
        table
            .get_mut(&RoomSide::Runner)
            .unwrap()
            .deck
            .as_mut()
            .unwrap()["side"] = json!("corp");
        assert!(Players::freeze(&table).is_err());
    }
}
