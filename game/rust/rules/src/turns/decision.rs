use super::{Action, Batch, Game, Result, priority};
use crate::{Side, TriggerPlan, Uid, observation::Observation, priority::WindowPolicy};

/// A branch owns its current offers. Only a successful transition replaces
/// them. Live callers keep the branch on failure, search consumes it.
#[derive(Clone)]
pub struct DecisionPoint {
    current: Box<Snapshot>,
    mode: DecisionMode,
}

/// What the caller can do with this materialization. Never persisted.
/// A verified head can be closed even when its decision cannot resume.
/// A historical frame, including one of the same game, cannot be closed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DecisionMode {
    Resume,
    Playback,
    ConcedeOnly(Side),
}

#[derive(Clone)]
pub struct Snapshot {
    pub game: Game,
    pub menu: Vec<Action>,
}

/// A selected offer may carry one refinement. Validation and payment still
/// belong to the ordinary Game operations. These are never saved as intent.
pub enum Selection<'a> {
    Play,
    Automatic,
    Planned,
    KeepPass,
    /// The action identifies the incoming program. Only a suggestion for
    /// the outgoing copy can come from the player.
    Review(Option<&'a str>),
    ReverseGroups,
    Break {
        ice: &'a str,
        rows: Vec<usize>,
    },
    Install(Vec<Uid>),
    Funding(Vec<(String, i16)>),
    Discards(&'a [String]),
}

impl DecisionPoint {
    pub fn new(game: Game) -> Self {
        Self::with_mode(game, DecisionMode::Resume)
    }

    /// Bind the permitted input once, before issuing any rules offers.
    pub fn with_mode(game: Game, mode: DecisionMode) -> Self {
        let mut point = Self {
            current: Box::new(Snapshot {
                game,
                menu: Vec::new(),
            }),
            mode,
        };
        point.refresh();
        point
    }

    fn live(&mut self) -> Result<&mut Snapshot> {
        match self.mode {
            DecisionMode::Resume => Ok(&mut self.current),
            DecisionMode::Playback | DecisionMode::ConcedeOnly(_) => Err("No live decision"),
        }
    }

    pub fn game(&self) -> &Game {
        &self.current.game
    }
    pub fn into_game(self) -> Game {
        self.current.game
    }
    pub fn menu(&self) -> &[Action] {
        &self.current.menu
    }

    /// Only fixture builders can deliberately perturb the game or menu.
    #[cfg(feature = "test-fixtures")]
    pub fn fixture(&self) -> &Snapshot {
        &self.current
    }
    #[cfg(feature = "test-fixtures")]
    pub fn fixture_mut(&mut self) -> &mut Snapshot {
        &mut self.current
    }

    pub fn observation(&self) -> std::result::Result<Observation, String> {
        self.current
            .game
            .observe(self.current.game.side, &self.current.menu)
    }

    /// Start a journal span for the next command and its priority passes.
    pub fn begin_revision(&mut self, revision: u32) {
        self.current.game.begin_revision(revision);
        self.current.game.begin_recording();
    }

    pub fn begin_recording(&mut self) {
        self.current.game.begin_recording();
    }
    pub fn disclose(&mut self) {
        self.current.game.disclose();
    }

    /// Replacing an offer does not necessarily advance the decision number.
    /// Keep observation-only changes separate from eligibility changes.
    fn refresh(&mut self) {
        if self.mode == DecisionMode::Resume && !self.game().is_finished() {
            self.current.menu = self.current.game.actions();
        }
    }

    pub fn set_window_policy(&mut self, policy: WindowPolicy) {
        let changed = self.game().window_policy() != policy;
        self.current.game.configure_windows(policy);
        if changed {
            self.refresh();
        }
    }

    pub fn set_start_smart(&mut self, smart: [bool; 2]) {
        if self.game().window_policy().start_smart != Some(smart) {
            self.current.game.set_start_smart(smart);
            self.refresh();
        }
    }

    // These defaults govern future questions. The current run window
    // keeps its own mode and a funding question keeps its own accounts.
    pub fn set_manual_funding(&mut self, manual: [bool; 2]) {
        self.current.game.manual_funding = manual;
    }
    pub fn set_smart(&mut self, movement: bool, approach: [bool; 2]) {
        crate::run::set_smart(&mut self.current.game, movement, approach);
    }
    pub fn offer_trial(&mut self, match_id: &str) {
        if let Some(raid) = &mut self.current.game.heist {
            raid.offer_trial(match_id);
        }
    }

    pub fn combine_with(&mut self, responder: priority::Mode) -> Result<()> {
        self.live()?.game.combine_with(responder)?;
        self.refresh();
        Ok(())
    }
    pub fn reopen_response(&mut self, responder: Side) -> Result<()> {
        self.live()?.game.reopen_response(responder)?;
        self.refresh();
        Ok(())
    }
    pub fn forget_turn_pass(&mut self, seat: Side, owner: Side) -> Result<()> {
        self.live()?.game.forget_turn_pass(seat, owner)?;
        self.refresh();
        Ok(())
    }

    pub fn concede(&mut self, side: Side) -> Result<()> {
        if self.mode != DecisionMode::Resume && self.mode != DecisionMode::ConcedeOnly(side) {
            return Err("No live decision");
        }
        let game = &mut self.current.game;
        if game.is_finished() {
            return Err("Match finished");
        }
        game.generation = game.generation.checked_add(1).ok_or("Decision limit")?;
        game.win(side.other(), "concession");
        self.current.menu.clear();
        Ok(())
    }

    pub fn apply_picks(&mut self, picks: Vec<Uid>) -> Result<()> {
        let current = self.live()?;
        current.menu = current.game.apply_picks(picks)?;
        Ok(())
    }

    pub fn apply_order(&mut self, actions: &[Action], plan: TriggerPlan) -> Result<()> {
        let current = self.live()?;
        current.menu = current.game.apply_order(actions, plan)?;
        Ok(())
    }

    pub fn cancel_order(&mut self, seat: Side) -> Result<()> {
        let current = self.live()?;
        current.menu = current.game.cancel_order(seat)?;
        Ok(())
    }

    /// Authenticate the seat and revision outside the rules. Resolve the
    /// resulting local index against this exact snapshot once.
    pub fn select(&mut self, index: usize, selection: Selection<'_>) -> Result<()> {
        let Snapshot { game, menu } = self.live()?;
        let action = menu.get(index).ok_or("Invalid or stale input")?.clone();
        *menu = match selection {
            Selection::Play => game.apply_and_offer(action),
            Selection::Planned => game.follow_up_planned(action),
            Selection::Automatic => game.follow_up_automatic(action),
            Selection::ReverseGroups => game.apply_reverse_groups(action),
            Selection::Install(order) => game.apply_install_plan(action, order),
            Selection::Break { ice, rows } => game.apply_break(action, ice, rows),
            Selection::Funding(parts) => game.apply_funding(action, parts),
            Selection::Discards(ids) => game.apply_discards(action, ids),
            Selection::KeepPass => game.perform(action, Batch::KeepPass),
            Selection::Review(target) => {
                let suggestion = game.review_target(&action, target)?;
                game.perform(action, Batch::Review(suggestion))
            }
        }?;
        Ok(())
    }

    /// The index is local to this menu. Persisted or remote choices must
    /// first be resolved against the current signed offer.
    pub fn play(mut self, index: usize) -> Result<Self> {
        self.step(index, false)?;
        Ok(self)
    }

    fn step(&mut self, index: usize, automatic: bool) -> Result<()> {
        if self.current.game.is_finished()
            || self.current.game.chance.is_none()
            || index >= self.current.menu.len()
        {
            return Err("Invalid or stale action");
        }
        let action = self.current.menu.swap_remove(index);
        let apply = |game: &mut Game| {
            game.known_pick = game.announced_pick(&action);
            let batch = if automatic {
                Batch::automatic(&action)
            } else {
                Batch::Single
            };
            game.resolve_offered(action, batch)
        };
        self.current.menu = if automatic {
            self.current.game.continue_recording(apply)?
        } else {
            apply(&mut self.current.game)?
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
        priority::settle(
            &mut self,
            limit,
            |p| priority::policy(p.game(), p.menu(), priority::Mode::Smart, true),
            |p, index| {
                passes[p.game().side as usize] += 1;
                p.step(index, true)
            },
            Self::combine_with,
        )?;
        Ok((self, passes))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Side::Runner,
        id,
        runner::{Choice, Pending},
        test_support::{install, restore, table},
    };

    #[test]
    fn an_unrelated_refinement_cannot_change_a_credit_action_or_the_next_install() {
        let mut game = table();
        game.manual_windows = [false; 2];
        install(&mut game, "buzzsaw");
        game.runner.hand[0].id = id("cleaver").unwrap();
        let uid = game.runner.hand[0].uid;
        let mut point = DecisionPoint::new(game);
        let menu = point.menu().to_vec();
        let credit = menu.iter().position(|a| *a == Action::Credit).unwrap();
        for plan in [
            Selection::Review(None),
            Selection::KeepPass,
            Selection::ReverseGroups,
            Selection::Install(vec![]),
            Selection::Funding(vec![("pool".into(), 1)]),
            Selection::Discards(&[]),
            Selection::Break {
                ice: "",
                rows: vec![0],
            },
        ] {
            assert!(point.select(credit, plan).is_err());
            assert_eq!(point.menu(), menu);
            let g = point.game();
            assert_eq!(
                (g.generation, g.runner.clicks, g.runner.credits),
                (0, 4, 12)
            );
            assert!(!g.runner_state.review_programs);
            assert!(g.runner_state.program_target.is_none());
        }
        point.select(credit, Selection::Play).unwrap();
        let mut g = restore(point.game());
        assert_eq!((g.runner.clicks, g.runner.credits), (3, 13));
        for _ in 0..2 {
            if !g.actions().contains(&Action::Continue) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        g.apply(Action::Install {
            uid,
            server: None,
            cost: 3,
        })
        .unwrap();
        assert!(g.rig.iter().any(|p| p.uid == uid));
        assert_eq!((g.runner.clicks, g.runner.credits), (2, 10));
    }

    #[test]
    fn a_review_can_suggest_only_a_current_replacement_and_never_commits_it() {
        let mut g = table();
        g.manual_windows = [false; 2];
        let old = install(&mut g, "buzzsaw");
        let stale = g.uid(old);
        g.trash_by(Runner, old).unwrap();
        let other = install(&mut g, "buzzsaw");
        let handle = g.uid(other);
        g.runner.hand[0].id = id("cleaver").unwrap();
        let uid = g.runner.hand[0].uid;
        let action = Action::Install {
            uid,
            server: None,
            cost: 3,
        };
        let mut point = DecisionPoint::new(restore(&g));
        let i = point.menu().iter().position(|a| *a == action).unwrap();
        assert!(point.select(i, Selection::Review(Some(&stale))).is_err());
        assert_eq!(point.game().generation, 0);
        assert!(point.game().runner_state.program_target.is_none());
        point.select(i, Selection::Review(Some(&handle))).unwrap();
        let mut g = restore(point.game());
        assert_eq!(g.runner_state.program_target, Some((uid, other)));
        assert!(matches!(
            g.runner_pending,
            Some(Pending::Memory {
                requested: true,
                ..
            })
        ));
        assert_eq!(g.runner.credits, 12);
        g.apply(Action::Runner(Choice::Keep)).unwrap();
        assert!(g.runner_state.program_target.is_none());
        assert!(g.rig.iter().any(|p| p.uid == other));
        assert!(g.rig.iter().any(|p| p.uid == uid));
        assert_eq!((g.runner.clicks, g.runner.credits), (3, 9));
    }
}
