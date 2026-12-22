//! In-process manual play for registered and constructed decks. Only an authorized
//! controller may hold this state. No rendering, database or JS runtime.
//! The local decision key is never a credential for an online game.
use serde_json::value::RawValue;
pub use trace7_sim::catalog::{Card, Kind, Side, card, id, registered};
use trace7_sim::catalog::{Deck, Registration, registered_pair};
pub use trace7_sim::game::{Action, Game, Phase};
#[cfg(feature = "checkpoint")]
pub use trace7_sim::project::{Payment, RowEffects};

pub mod facts;
#[cfg(feature = "checkpoint")]
mod import;
#[cfg(feature = "checkpoint")]
mod save;
#[cfg(feature = "checkpoint")]
pub use save::{Anchor, Binding, Failure};

/// A board is projected independently for each authenticated seat.
/// At terminal there is no outstanding choice, including after concession.
pub fn board(game: &ManualMatch, seat: Side) -> serde_json::Value {
    match game.view(seat) {
        Some(view) => view,
        None => trace7_sim::project::seat_board(&game.game, seat),
    }
}

pub struct ManualMatch {
    game: Game,
    menu: Vec<Action>,
    revision: u64,
}

impl ManualMatch {
    pub fn new(seed: &str, corp: &Registration, runner: &Registration) -> Result<Self, String> {
        Self::deal(seed, registered_pair(corp, runner)?)
    }

    /// Read the two original registrations before normalizing card quantities.
    /// Parsing into a JSON map first could silently accept duplicate prints.
    pub fn from_decks(seed: &str, bytes: &[u8]) -> Result<Self, String> {
        let [corp, runner]: [&RawValue; 2] =
            serde_json::from_slice(bytes).map_err(|_| "Expected [corp, runner]")?;
        let expand = |list: &RawValue, side: Side| -> Result<Deck, String> {
            let d = trace7_formats::manual_deck(list.get().as_bytes())
                .ok_or("Invalid or unsupported deck")?;
            if d.side != side.name() {
                return Err("Wrong seat".into());
            }
            // The registration uses a BTreeMap so the initial pile (and every
            // shuffle) is independent of input order.
            Registration {
                side,
                identity: d.identity.into_owned(),
                format: d.format.into_owned(),
                cards: d
                    .cards
                    .into_iter()
                    .map(|(id, copies)| (id.into_owned(), usize::from(copies)))
                    .collect(),
            }
            .expand(side)
        };
        let corp = expand(corp, Side::Corp)?;
        let runner = expand(runner, Side::Runner)?;
        let fixed = |d: &Deck| matches!(d.format.as_str(), "starter" | "boosted");
        if (fixed(&corp) || fixed(&runner)) && corp.format != runner.format {
            return Err("Starter decks must use the same format".into());
        }
        Self::deal(seed, [corp, runner])
    }

    fn deal(seed: &str, [corp, runner]: [Deck; 2]) -> Result<Self, String> {
        let game = Game::new(seed, &corp, &runner)?;
        let mut menu = Vec::new();
        game.actions(&mut menu);
        Ok(Self {
            game,
            menu,
            revision: 0,
        })
    }

    /// The simulation uses private print identities, including unseen piles.
    /// An application must project the board before sending it to a seat.
    pub fn trusted_game(&self) -> &Game {
        &self.game
    }

    pub fn menu(&self, seat: Side) -> &[Action] {
        if self.game.side == seat {
            &self.menu
        } else {
            &[]
        }
    }

    /// Unavailable to the waiting player and to spectators. The chosen
    /// seat must come from the authenticated caller, never from a payload.
    pub fn acting_view(&self, seat: Side) -> Option<serde_json::Value> {
        (seat == self.game.side && self.game.winner.is_none())
            .then(|| trace7_sim::project::acting_view(&self.game, &self.menu))
    }

    /// Project exactly one authorized seat. Waiting players receive the
    /// public board and their own hidden information without any menu.
    pub fn view(&self, seat: Side) -> Option<serde_json::Value> {
        if self.game.winner.is_some() {
            return None;
        }
        self.acting_view(seat)
            .or_else(|| Some(trace7_sim::project::waiting_view(&self.game)))
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn concede(&mut self, side: Side) -> Result<(), &'static str> {
        if self.game.winner.is_some() {
            return Err("Match finished");
        }
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("Decision limit reached")?;
        self.game.winner = Some(side.other());
        self.game.reason = Some("concession");
        self.menu.clear();
        Ok(())
    }

    /// Apply a choice from this generation only. A resolving effect can
    /// fail *after* payment. Publish state and the next offer together.
    pub fn apply(&mut self, seat: Side, generation: u64, index: usize) -> Result<(), &'static str> {
        if self.game.winner.is_some() {
            return Err("Match finished");
        }
        if generation != self.revision || seat != self.game.side {
            return Err("Invalid or stale input");
        }
        let action = *self.menu.get(index).ok_or("Invalid or stale input")?;
        let revision = generation.checked_add(1).ok_or("Decision limit reached")?;
        let mut next = self.game.clone();
        next.apply(action)?;
        let mut menu = Vec::with_capacity(self.menu.len());
        if next.winner.is_none() {
            next.actions(&mut menu);
            if menu.is_empty() {
                return Err("Invalid rules continuation");
            }
        }
        *self = Self {
            game: next,
            menu,
            revision,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game(c: &str, r: &str) -> ManualMatch {
        ManualMatch::new(
            "manual-finish",
            registered(c).unwrap(),
            registered(r).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn constructed_pairs_use_the_same_opening_and_reject_crossed_seats_or_teaching_sets() {
        let lists: serde_json::Value =
            serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
        let make = |corp: &str, runner: &str| {
            let pair = serde_json::to_vec(&[&lists[corp], &lists[runner]]).unwrap();
            ManualMatch::from_decks("manual-finish", &pair)
        };
        let native = make("built", "conduit").unwrap();
        let builtin = game("built", "conduit");
        assert_eq!(
            native.acting_view(Side::Corp),
            builtin.acting_view(Side::Corp)
        );
        assert!(make("conduit", "built").is_err());
        assert!(make("starter-corp", "boosted-runner").is_err());
        assert!(make("mirror", "starter-runner").is_err());
    }

    #[test]
    fn only_the_deciding_seat_sees_the_current_hand() {
        let mut g = game("built", "docklands");
        for (owner, other) in [(Side::Corp, Side::Runner), (Side::Runner, Side::Corp)] {
            assert!(g.acting_view(other).is_none());
            let waiting = g.view(other).unwrap();
            assert!(waiting.get("actions").is_none() && waiting.get("focus").is_none());
            assert_eq!(waiting["side"], other.name());
            assert_eq!(
                waiting[owner.name()]["hand"],
                serde_json::json!([null, null, null, null, null])
            );
            assert!(
                waiting[other.name()]["hand"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|c| c.is_string())
            );
            let v = g.acting_view(owner).unwrap();
            assert_eq!(v[owner.name()]["hand"].as_array().unwrap().len(), 5);
            assert!(
                v[owner.name()]["hand"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|c| c.is_string())
            );
            assert_eq!(
                v[other.name()]["hand"],
                serde_json::json!([null, null, null, null, null])
            );
            assert_eq!(v["actions"][1]["kind"], "mulligan");
            g.apply(owner, g.revision(), 1).unwrap();
        }
    }

    #[test]
    fn stale_and_out_of_turn_choices_leave_the_pending_hand_intact() {
        let mut g = game("starter-corp", "starter-runner");
        let opening = g.trusted_game().hand(Side::Corp).to_owned();
        assert!(g.menu(Side::Runner).is_empty());
        assert!(g.apply(Side::Runner, 0, 0).is_err());
        assert!(g.apply(Side::Corp, 0, 2).is_err());
        g.apply(Side::Corp, 0, 0).unwrap();
        assert!(g.apply(Side::Runner, 0, 1).is_err());
        assert_eq!(g.revision(), 1);
        assert_eq!(g.trusted_game().hand(Side::Corp), opening);
    }

    #[test]
    fn complete_registered_games_with_both_redraws_and_mandatory_exhaustion() {
        for (c, r) in [
            ("starter-corp", "starter-runner"),
            ("boosted-corp", "boosted-runner"),
            ("built", "docklands"),
            ("built", "conduit"),
            ("mirror", "docklands"),
            ("mirror", "conduit"),
        ] {
            let mut g = game(c, r);
            for _ in 0..6000 {
                let actor = g.trusted_game().side;
                if g.trusted_game().winner.is_some() {
                    break;
                }
                let options = g.menu(actor);
                let i = ["mulligan", "continue", "credit", "end-turn", "decline"]
                    .into_iter()
                    .find_map(|kind| options.iter().position(|a| a.kind == kind))
                    .unwrap_or(0);
                g.apply(actor, g.revision(), i).unwrap();
            }
            assert_eq!(g.trusted_game().winner, Some(Side::Runner));
            assert!(g.menu(Side::Runner).is_empty());
            assert!(g.menu(Side::Corp).is_empty());
        }
    }
}
