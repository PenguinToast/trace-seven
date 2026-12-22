//! In-process manual play for registered matchups. Only an authorized
//! controller may hold this state. No rendering, database or JS runtime.
//! The local decision key is never a credential for an online game.
use trace7_sim::catalog::{Registration, registered_pair};
pub use trace7_sim::catalog::{Side, card, registered};
pub use trace7_sim::game::{Action, Game};

pub struct ManualMatch {
    game: Game,
    menu: Vec<Action>,
    revision: u64,
}

impl ManualMatch {
    pub fn new(seed: &str, corp: &Registration, runner: &Registration) -> Result<Self, String> {
        let [corp, runner] = registered_pair(corp, runner)?;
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

    pub fn revision(&self) -> u64 {
        self.revision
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
    fn only_the_deciding_seat_sees_the_current_hand() {
        let mut g = game("built", "docklands");
        for (owner, other) in [(Side::Corp, Side::Runner), (Side::Runner, Side::Corp)] {
            assert!(g.acting_view(other).is_none());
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
