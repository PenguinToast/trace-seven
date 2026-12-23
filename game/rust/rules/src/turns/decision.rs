use super::{Action, Batch, Game, Result, priority};
use crate::observation::Observation;

/// A branch and its exact current menu, owned together. Consuming the branch
/// makes rollback unnecessary for a failed move. Callers that must keep the
/// current position on failure can use Game::apply or explicitly fork here.
///
/// The game is read-only until the menu is discarded. Mutable access or a
/// caller-supplied menu would allow stale offers even at the same generation.
#[derive(Clone)]
pub struct DecisionPoint {
    game: Box<Game>,
    menu: Vec<Action>,
}

impl DecisionPoint {
    pub fn new(game: Game) -> Self {
        let menu = game.actions();
        Self {
            game: Box::new(game),
            menu,
        }
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn into_game(self) -> Game {
        *self.game
    }

    pub fn menu(&self) -> &[Action] {
        &self.menu
    }

    pub fn observation(&self) -> std::result::Result<Observation, String> {
        self.game.observe(self.game.side, &self.menu)
    }

    /// Start a journal span for the next command and its priority passes.
    pub fn begin_revision(&mut self, revision: u32) {
        self.game.begin_revision(revision);
        self.game.begin_recording();
    }

    /// The index is local to this menu. Persisted or remote choices must
    /// first be resolved against the current signed offer.
    pub fn play(mut self, index: usize) -> Result<Self> {
        self.step(index, false)?;
        Ok(self)
    }

    fn step(&mut self, index: usize, automatic: bool) -> Result<()> {
        if self.game.is_finished() || self.game.chance.is_none() || index >= self.menu.len() {
            return Err("Invalid or stale action");
        }
        let action = self.menu.swap_remove(index);
        let apply = |game: &mut Game| {
            game.known_pick = game.announced_pick(&action);
            let batch = if automatic {
                Batch::automatic(&action)
            } else {
                Batch::Single
            };
            game.resolve_offered(action, batch)
        };
        self.menu = if automatic {
            self.game.continue_recording(apply)?
        } else {
            apply(&mut self.game)?
        };
        Ok(())
    }

    /// Settle both Smart seats, retaining the current journal and actor
    /// choices. Return automatic step counts by side for accounting.
    pub fn settle_smart(self) -> Result<(Self, [u64; 2])> {
        self.settle_smart_with_limit(256)
    }

    pub fn settle_smart_with_limit(mut self, limit: usize) -> Result<(Self, [u64; 2])> {
        let mut passes = [0; 2];
        for _ in 0..limit {
            match priority::policy(&self.game, &self.menu, priority::Mode::Smart, true) {
                priority::Decision::Stop => return Ok((self, passes)),
                priority::Decision::Combine => {
                    self.game.combine()?;
                    self.menu = self.game.actions();
                    return Ok((self, passes));
                }
                priority::Decision::Pass(index) => {
                    passes[self.game.side as usize] += 1;
                    self.step(index, true)?;
                }
            }
        }
        Err("Smart priority did not settle")
    }
}

impl Game {
    pub fn follow_up_automatic(&mut self, action: Action) -> Result<Vec<Action>> {
        self.continue_recording(|game| game.apply_automatic(action))
    }

    pub fn follow_up_planned(&mut self, action: Action) -> Result<Vec<Action>> {
        self.continue_recording(|game| game.apply_and_offer(action))
    }

    /// A follow-up belongs to the same command. Preserve earlier reveals
    /// and both private looks in order, including on a rejected follow-up.
    fn continue_recording<T>(&mut self, apply: impl FnOnce(&mut Game) -> Result<T>) -> Result<T> {
        if self.revealed.is_empty() && self.looks.iter().all(Vec::is_empty) {
            return apply(self);
        }
        let mut revealed = std::mem::take(&mut self.revealed);
        let mut private = std::mem::take(&mut self.looks);
        let result = apply(self);
        revealed.append(&mut self.revealed);
        self.revealed = revealed;
        for (prior, next) in private.iter_mut().zip(&mut self.looks) {
            prior.append(next);
        }
        self.looks = private;
        result
    }
}
