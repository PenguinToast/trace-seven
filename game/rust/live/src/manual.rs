//! Admission, choice ownership and persistence for the production rules.
//! The server authenticates a requested seat before asking for a projection.
use serde_json::Value;
pub use trace7_rules::observation;
pub use trace7_rules::pay::Source as FundingSource;
pub use trace7_rules::resource::Choice as ResourceChoice;
pub use trace7_rules::run::early as early_approach;
pub use trace7_rules::run::{
    AccessDecision, ArchiveOffer, ArchiveTool, BypassCharge, Choice as RunChoice, RowChoice, RowId,
    RowOperation, RunOwner, TrashMethod, break_plan, breaker, combined_movement,
};
pub use trace7_rules::runner::{
    Choice as RunnerChoice, Pending as RunnerPending, cost as runner_install_cost, install_price,
};
pub use trace7_rules::runner::{grip_limit, max_memory};
pub use trace7_rules::terms::{AccessReply, Reply, ReplyValue};
pub use trace7_rules::visibility::hand_order;
pub use trace7_rules::{
    Action, BoundTarget, CURRENT_CARD_POOL, CURRENT_TIMING, Card, ClickTarget, Game, GameResult,
    GripFollow, GripPump, Kind, Phase, Piece, PrintId, Side, TriggerPlan, card, cards, id,
    priority, runner::printed_cost,
};
pub use trace7_rules::{
    Activity, AdditionalRez, BreakActivation, Cause, ClickChange, CounterKind, CounterPurpose,
    DamageType, EventId, Finish, JournalEntry, Location, ModifierChange, Occurrence, Origin,
    Outcome, PaymentReason, Pool, Receipt, Rule, ScoreExit, ShuffleBatch, Source, TagPurpose,
    Transaction, WagerGuess, mission::MissionView, play::HandBlock, terms::CardPayment,
};
use trace7_rules::{Deck, Uid, definition};
pub use trace7_rules::{corp_extra::orders::Choice as CorpChoice, run::Window as RunWindow};
pub use trace7_view::view::{self, ability_terms};

/// Read-only balances for seat-visible prices. Payment and eligible sources
/// stay in the same rules module as the actions that consume them.
pub mod funding {
    pub use trace7_rules::pay::{ability, install, ordinary, stealth, trash};
}

pub mod facts;
// Only recovery tests reconstruct decisions from historical fixtures.
#[cfg(all(test, feature = "checkpoint"))]
pub mod import;
mod install;
mod mission;
pub mod puzzle;
#[cfg(feature = "checkpoint")]
mod save;
#[cfg(feature = "checkpoint")]
pub use save::{Binding, Failure, Frame, MAX_DELTAS, ProjectionSource, write_offer};

#[derive(Clone)]
pub struct ManualMatch {
    game: Game,
    // A successful move returns the next offer. Its revision always comes
    // from the position that produced it, including for order cancellation.
    menu: Vec<Action>,
    #[cfg(feature = "checkpoint")]
    instance: save::Instance,
}

/// Defaults for new windows, with optional per-seat timing overrides.
/// The server can keep a consumed hold in effect while applying other changes.
pub struct WindowPolicy {
    pub manual: [bool; 2],
    pub start_smart: Option<[bool; 2]>,
    pub encounter_smart: Option<[bool; 2]>,
    pub review_programs: bool,
    pub always_review_programs: bool,
}

mod registration;
pub use registration::{Pair, RegisteredDeck, registration};

pub fn board(game: &ManualMatch, seat: Side) -> Value {
    view::view(&game.game, seat, game.menu(seat))
}

impl ManualMatch {
    /// Record the chosen action and any automatic steps as one unit.
    pub fn begin_revision(&mut self, revision: u32) {
        self.game.begin_revision(revision);
        self.game.begin_recording();
    }

    pub fn begin_recording(&mut self) {
        self.game.begin_recording();
    }

    pub fn from_decks(seed: &str, bytes: &[u8]) -> Result<Self, String> {
        Self::from_pair(seed, Pair::parse(bytes)?)
    }

    pub fn from_pair(seed: &str, pair: Pair) -> Result<Self, String> {
        Self::from_pair_at(seed, pair, CURRENT_CARD_POOL)
    }

    pub fn from_pair_at(seed: &str, pair: Pair, version: u8) -> Result<Self, String> {
        Ok(Self::opened(Game::recorded_deal_at(
            seed, pair.0, None, version,
        )?))
    }

    pub fn from_room(seed: &str, pair: Pair) -> Result<Self, String> {
        Ok(Self::opened(Game::room_deal(seed, pair.0)?))
    }

    /// Recover a pinned room opening before the initial offers are made.
    pub fn from_room_at(seed: &str, pair: Pair, version: u8) -> Result<Self, String> {
        Ok(Self::opened(Game::room_deal_at(seed, pair.0, version)?))
    }

    /// Begin a new session with a trusted engine opening. Restored sessions
    /// must go through Binding so revision, seed and ancestry are verified.
    pub fn opened(game: Game) -> Self {
        debug_assert_eq!(game.generation, 0);
        Self::interactive(game)
    }

    fn interactive(game: Game) -> Self {
        Self {
            menu: game.actions(),
            game,
            #[cfg(feature = "checkpoint")]
            instance: Default::default(),
        }
    }

    pub fn set_priority(
        &mut self,
        manual_windows: [bool; 2],
        review_programs: bool,
        always_review_programs: bool,
    ) {
        self.set_window_policy(WindowPolicy {
            manual: manual_windows,
            start_smart: None,
            encounter_smart: None,
            review_programs,
            always_review_programs,
        });
    }

    // The same preview policy also covers answering a trigger while
    // ending the Runner's action phase after the last click.
    fn smart_turn_preview(&self) -> bool {
        let g = &self.game;
        (g.phase == Phase::Start
            || g.phase == Phase::Action && g.side == Side::Runner && g.runner.clicks == 0)
            && g.smart_start()
    }

    /// Rebuild interactive shortcuts from the same state used on reconnect.
    /// No priority passes or queued answers are consumed by reconfiguration.
    pub fn set_window_policy(&mut self, policy: WindowPolicy) {
        let previous = self.game.manual_windows;
        let preview = self.smart_turn_preview();
        trace7_rules::run::configure(&mut self.game, policy.manual);
        if let Some(smart) = policy.start_smart {
            self.game.set_start_smart(smart);
        }
        if let Some(smart) = policy.encounter_smart {
            self.game.set_encounter_smart(smart);
        }
        let runner = &mut self.game.runner_state;
        runner.review_programs = policy.review_programs;
        runner.always_review_programs = policy.always_review_programs;
        // Runner joint declines are interactive shortcuts on both kinds
        // of question. A timing change must rebuild them just as reopening
        // would, without advancing the source or answering the prompt.
        let changed = self.smart_turn_preview() != preview
            || matches!(self.game.phase, Phase::Runner | Phase::Choice)
                && self.game.side == Side::Runner
                && self.game.manual_windows[Side::Runner as usize]
                    != previous[Side::Runner as usize]
            || matches!(self.game.phase, Phase::Run | Phase::End)
                && self.game.manual_windows != previous;
        if changed {
            self.menu = self.game.actions();
        }
    }

    pub fn set_manual_funding(&mut self, manual: [bool; 2]) {
        self.game.manual_funding = manual;
    }

    pub fn set_smart(&mut self, movement: bool, approach_server: [bool; 2]) {
        trace7_rules::run::set_smart(&mut self.game, movement, approach_server);
    }

    pub fn set_start_smart(&mut self, smart: [bool; 2]) {
        let preview = self.smart_turn_preview();
        self.game.set_start_smart(smart);
        if self.smart_turn_preview() != preview {
            self.menu = self.game.actions();
        }
    }

    pub fn forget_turn_pass(&mut self, seat: Side, owner: Side) -> Result<(), &'static str> {
        self.game.forget_turn_pass(seat, owner)?;
        // A remembered pass suppresses this seat's early answers.
        if self.game.phase == Phase::Start && self.game.side == seat && self.game.active == owner {
            self.menu = self.game.actions();
        }
        Ok(())
    }

    /// Save consent for this seat and active turn only if the pass succeeds.
    pub fn apply_kept_pass(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
    ) -> Result<(), &'static str> {
        if self.revision() != generation || self.menu(seat).get(index) != Some(&Action::Continue) {
            return Err("Invalid or stale input");
        }
        let mut next = self.clone();
        next.game.keep_turn_pass()?;
        next.apply(seat, generation, index)?;
        *self = next;
        Ok(())
    }

    /// Resolve the current install's review offer before committing a reply.
    /// Even an untargeted review requires an available replacement decision.
    pub fn review_target(
        &self,
        seat: Side,
        index: usize,
        target: Option<&str>,
    ) -> Result<Option<(Uid, Uid)>, &'static str> {
        const INVALID: &str = "Invalid install plan";
        if seat != Side::Runner {
            return Err(INVALID);
        }
        let action = self.menu(seat).get(index).ok_or(INVALID)?;
        let review = self.game.program_review(action).ok_or(INVALID)?;
        let Some(handle) = target else {
            return Ok(None);
        };
        let old = review
            .targets
            .into_iter()
            .find(|&uid| self.game.uid(uid) == handle)
            .ok_or(INVALID)?;
        Ok(Some((review.incoming, old)))
    }

    /// A program replacement requested on an install is a *suggestion*.
    /// Host choice and memory checks still run before the player confirms it.
    pub fn apply_review(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
        target: Option<&str>,
    ) -> Result<(), &'static str> {
        if self.revision() != generation {
            return Err("Invalid install plan");
        }
        let suggested = self.review_target(seat, index, target)?;
        let runner = &mut self.game.runner_state;
        let prior = (runner.review_programs, runner.program_target);
        if suggested.is_some() {
            runner.program_target = suggested;
        } else {
            runner.review_programs = true;
        }
        if let Err(e) = self.apply(seat, generation, index) {
            let runner = &mut self.game.runner_state;
            (runner.review_programs, runner.program_target) = prior;
            return Err(e);
        }
        Ok(())
    }

    /// An automatic pass belongs to the preceding command. Preserve all
    /// public reveals in order until that command's transcript is recorded.
    pub fn apply_automatic(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
    ) -> Result<(), &'static str> {
        self.apply_selected(seat, generation, index, Game::follow_up_automatic)
    }

    /// A prepared answer already has the player's consent, including a
    /// previously confirmed pass that can cover the next approach.
    pub fn apply_planned(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
    ) -> Result<(), &'static str> {
        self.apply_selected(seat, generation, index, Game::follow_up_planned)
    }

    /// Mark an information-bearing priority decision, including any
    /// automatic pass consumed as part of this same player command.
    pub fn disclose(&mut self) {
        self.game.disclose();
    }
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
    /// Capture only the decision maker's information, including its exact
    /// authenticated menu order. Do not derive AI data from signed JSON.
    pub fn observation(&self, seat: Side) -> Result<observation::Observation, String> {
        self.game.observe(seat, self.menu(seat))
    }
    pub fn acting_view(&self, seat: Side) -> Option<Value> {
        (seat == self.game.side && !self.game.is_finished()).then(|| board(self, seat))
    }
    pub fn view(&self, seat: Side) -> Option<Value> {
        (!self.game.is_finished()).then(|| board(self, seat))
    }
    pub fn revision(&self) -> u64 {
        self.game.generation
    }
    pub fn combine(&mut self) -> Result<(), &'static str> {
        self.combine_with(priority::Mode::Smart)
    }
    pub fn combine_with(&mut self, responder: priority::Mode) -> Result<(), &'static str> {
        self.game.combine_with(responder)?;
        self.menu = self.game.actions();
        Ok(())
    }
    /// Split a combined menu at the current revision. Any pass that
    /// follows must use normal turn order and the newly issued menu.
    pub fn reopen_response(&mut self, side: Side) -> Result<(), &'static str> {
        self.game.reopen_response(side)?;
        self.menu = self.game.actions();
        Ok(())
    }
    pub fn concede(&mut self, side: Side) -> Result<(), &'static str> {
        if self.game.is_finished() {
            return Err("Match finished");
        }
        self.game.generation = self.revision().checked_add(1).ok_or("Decision limit")?;
        self.game.win(side.other(), "concession");
        self.menu.clear();
        Ok(())
    }
    /// Decode the runner's ordered selection against the current encounter.
    /// Validate the entire set before starting a payment or spending a click.
    pub fn break_rows(&self, handles: &[String]) -> Option<Vec<RowId>> {
        let run = self.game.run.as_ref()?.displayed_encounter();
        if handles.is_empty() || handles.len() > run.subs.len() {
            return None;
        }
        let mut offered = (0..run.subs.len())
            .filter_map(|i| run.row_id(i))
            .map(|id| (self.game.row_handle(id), id))
            .collect::<std::collections::HashMap<_, _>>();
        handles
            .iter()
            .map(|handle| offered.remove(handle))
            .collect()
    }

    fn break_selection(
        &self,
        seat: Side,
        index: usize,
        handles: &[String],
    ) -> Result<(&Action, Vec<usize>), &'static str> {
        if seat != Side::Runner {
            return Err("Invalid or stale input");
        }
        let action = self.menu(seat).get(index).ok_or("Invalid or stale input")?;
        let rows = self.break_rows(handles).ok_or("Invalid or stale input")?;
        let run = self.game.run.as_ref().ok_or("Invalid or stale input")?;
        let rows = rows
            .into_iter()
            .map(|id| run.row_index(id))
            .collect::<Option<_>>()
            .ok_or("Invalid or stale input")?;
        Ok((action, rows))
    }

    pub fn check_break(
        &self,
        seat: Side,
        index: usize,
        ice: &str,
        handles: &[String],
    ) -> Result<(), &'static str> {
        let (action, rows) = self.break_selection(seat, index, handles)?;
        self.game.check_break_plan(action, ice, rows)
    }

    pub fn apply_break(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
        ice: &str,
        handles: &[String],
    ) -> Result<(), &'static str> {
        if self.revision() != generation {
            return Err("Invalid or stale input");
        }
        let (action, rows) = self.break_selection(seat, index, handles)?;
        self.menu = self.game.apply_break(action.clone(), ice, rows)?;
        Ok(())
    }

    pub fn check_funding(
        &self,
        seat: Side,
        index: usize,
        parts: &[(String, i16)],
    ) -> Result<(), &'static str> {
        let Some(Action::Funding(amount)) = self.menu(seat).get(index) else {
            return Err("Invalid or stale input");
        };
        self.game
            .funding
            .as_ref()
            .ok_or("Invalid or stale input")?
            .plan(&self.game, *amount, parts)
            .map(drop)
    }

    pub fn apply_funding(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
        parts: Vec<(String, i16)>,
    ) -> Result<(), &'static str> {
        self.apply_selected(seat, generation, index, |game, first| {
            game.apply_funding(first, parts)
        })
    }

    pub fn apply_discards(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
        ids: &[String],
    ) -> Result<(), &'static str> {
        self.apply_selected(seat, generation, index, |g, a| g.apply_discards(a, ids))
    }

    pub fn apply_picks(
        &mut self,
        seat: Side,
        generation: u64,
        picks: Vec<trace7_rules::Uid>,
    ) -> Result<(), &'static str> {
        if self.game.side != seat || self.revision() != generation {
            return Err("Invalid or stale input");
        }
        self.menu = self.game.apply_picks(picks)?;
        Ok(())
    }

    fn validate_order(&self, seat: Side, actions: &[Action]) -> Result<(), &'static str> {
        let offered = self.menu(seat);
        if actions.is_empty() || actions.iter().any(|a| !offered.contains(a)) {
            return Err("Invalid or stale input");
        }
        Ok(())
    }

    pub fn check_order(
        &self,
        seat: Side,
        actions: &[Action],
        plan: TriggerPlan,
    ) -> Result<(), &'static str> {
        self.validate_order(seat, actions)?;
        self.game.check_order(actions, plan)
    }

    pub fn apply_order(
        &mut self,
        seat: Side,
        generation: u64,
        actions: &[Action],
        plan: TriggerPlan,
    ) -> Result<(), &'static str> {
        if self.revision() != generation {
            return Err("Invalid or stale input");
        }
        self.validate_order(seat, actions)?;
        self.menu = self.game.apply_order(actions, plan)?;
        Ok(())
    }

    pub fn cancel_order(&mut self, seat: Side) -> Result<(), &'static str> {
        self.menu = self.game.cancel_order(seat)?;
        Ok(())
    }

    pub fn apply(&mut self, seat: Side, generation: u64, index: usize) -> Result<(), &'static str> {
        self.apply_selected(seat, generation, index, Game::apply_and_offer)
    }

    pub fn apply_reverse_groups(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
    ) -> Result<(), &'static str> {
        self.apply_selected(seat, generation, index, Game::apply_reverse_groups)
    }

    fn apply_selected(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
        execute: impl FnOnce(&mut Game, Action) -> Result<Vec<Action>, &'static str>,
    ) -> Result<(), &'static str> {
        if self.game.side != seat || self.revision() != generation {
            return Err("Invalid or stale input");
        }
        let action = self
            .menu
            .get(index)
            .ok_or("Invalid or stale input")?
            .clone();
        self.menu = execute(&mut self.game, action)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn starter(seed: &str) -> ManualMatch {
        let decks: Value = serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
        ManualMatch::from_decks(
            seed,
            &serde_json::to_vec(&[&decks["starter-corp"], &decks["starter-runner"]]).unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn program_review_preselects_without_trashing_or_paying_a_second_time() {
        use Side::Runner;
        use trace7_rules::runner::Choice;
        let mut m = starter("runner review");
        let g = &mut m.game;
        g.side = Runner;
        g.active = Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.runner.credits = 5;
        let mut installed = g.runner.deck.pop().unwrap();
        installed.id = id("buzzsaw").unwrap();
        installed.faceup = true;
        let target = g.handle(&installed);
        g.rig.push(installed);
        g.runner.hand[0].id = id("cleaver").unwrap();
        let incoming = g.runner.hand[0].uid;
        m.menu = g.actions();
        let index = m
            .menu
            .iter()
            .position(|a| matches!(a,Action::Install{uid,..} if *uid==incoming))
            .unwrap();
        let before = m.view(Runner);
        assert!(m.apply_review(Runner, 0, index, Some("unknown")).is_err());
        assert_eq!(m.view(Runner), before);
        let mut open = m.clone();
        open.apply_review(Runner, 0, index, None).unwrap();
        assert!(open.view(Runner).unwrap()["programInstall"]["target"].is_null());
        m.apply_review(Runner, 0, index, Some(&target)).unwrap();
        assert_eq!(m.view(Runner).unwrap()["programInstall"]["target"], target);
        assert!(m.view(Side::Corp).unwrap()["programInstall"].is_null());
        assert_eq!(m.game.rig.len(), 1);
        let keep = m
            .menu
            .iter()
            .position(|a| *a == Action::Runner(Choice::Keep))
            .unwrap();
        m.apply(Runner, m.revision(), keep).unwrap();
        assert_eq!(m.game.rig.len(), 2);
        assert_eq!(m.game.runner.clicks, 3);
        assert_eq!(m.game.runner.credits, 2);
        assert!(m.game.runner_state.program_target.is_none());
    }

    #[test]
    fn effect_picks_allow_review_but_cannot_name_a_replacement_or_trash_their_host() {
        use Side::Runner;
        use trace7_rules::cards::selection::ProgramArea;
        use trace7_rules::runner::Choice;

        for hosted in [false, true] {
            let mut game = starter("effect review");
            let g = &mut game.game;
            g.side = Runner;
            g.active = Runner;
            g.phase = Phase::Action;
            g.manual_windows = [false; 2];
            g.runner.credits = 10;
            g.runner.clicks = 4;
            let mut old = g.runner.deck.pop().unwrap();
            old.id = id("cleaver").unwrap();
            old.faceup = true;
            let target = old.uid;
            let handle = g.handle(&old);
            g.rig.push(old);
            let incoming = g.runner.hand[1].uid;
            g.runner.hand[1].id = id("unity").unwrap();

            let first = if hosted {
                g.runner.hand[0].id = id("muse").unwrap();
                let p = &g.runner.hand[0];
                Action::Install {
                    uid: p.uid,
                    server: None,
                    cost: p.id.card().cost.unwrap(),
                }
            } else {
                g.runner.identity.id = id("arissana_rocha_nahu_street_artist").unwrap();
                Action::Run("rd".into())
            };
            game.menu = g.actions();
            let mut step = |a| {
                let index = game
                    .menu(Runner)
                    .iter()
                    .position(|option| *option == a)
                    .unwrap();
                game.apply(Runner, game.revision(), index).unwrap();
            };
            if hosted {
                step(first);
                step(Action::Runner(Choice::Area(ProgramArea::Grip)));
            } else {
                step(first);
                let identity = game.game.runner.identity.uid;
                let index = game
                    .menu(Runner)
                    .iter()
                    .position(|a| matches!(a, Action::Ability {uid,..} if *uid == identity))
                    .unwrap();
                game.apply(Runner, game.revision(), index).unwrap();
            }

            let pick = Action::Runner(Choice::Pick(incoming));
            let index = game.menu(Runner).iter().position(|a| *a == pick).unwrap();
            let offer = view::action(&game.game, &pick);
            assert_eq!(offer["programInstall"], "optional");
            assert!(offer.get("programTargets").is_none());
            let revision = game.revision();
            assert!(
                game.apply_review(Runner, revision, index, Some(&handle))
                    .is_err()
            );
            assert_eq!(game.revision(), revision);
            let mut direct = game.clone();
            direct.apply(Runner, revision, index).unwrap();
            assert!(direct.game.rig.iter().any(|p| p.uid == incoming));
            game.apply_review(Runner, revision, index, None).unwrap();
            let replacements: Vec<_> = game
                .menu(Runner)
                .iter()
                .filter_map(|a| match a {
                    Action::Runner(Choice::Replace(uid)) => Some(*uid),
                    _ => None,
                })
                .collect();
            assert_eq!(replacements, [target]);
            assert!(game.view(Side::Corp).unwrap()["programInstall"].is_null());
            let keep = game
                .menu(Runner)
                .iter()
                .position(|a| *a == Action::Runner(Choice::Keep))
                .unwrap();
            game.apply(Runner, game.revision(), keep).unwrap();
            assert_eq!(game.game.runner.credits, direct.game.runner.credits);
            assert!(game.game.rig.iter().any(|p| p.uid == incoming));
        }
    }

    #[test]
    fn public_reveals_survive_automatic_passes_but_expire_on_new_input() {
        let mut m = starter("transcript");
        m.apply(Side::Corp, 0, 0).unwrap();
        m.apply(Side::Runner, 1, 0).unwrap();
        let revealed = id("hedge_fund").unwrap();
        m.game.revealed.push(revealed);
        m.game.looks[Side::Corp as usize].push((Side::Corp, revealed));
        m.game.looks[Side::Runner as usize].push((Side::Runner, revealed));
        for side in [Side::Corp, Side::Runner] {
            let pass = m
                .menu(side)
                .iter()
                .position(|a| *a == Action::Continue)
                .unwrap();
            m.apply_automatic(side, m.revision(), pass).unwrap();
            assert_eq!(m.game.revealed, [revealed]);
            assert_eq!(m.game.looks[Side::Corp as usize], [(Side::Corp, revealed)]);
            assert_eq!(
                m.game.looks[Side::Runner as usize],
                [(Side::Runner, revealed)]
            );
        }
        m.combine().unwrap();
        let credit = m.menu.iter().position(|a| *a == Action::Credit).unwrap();
        m.apply(Side::Corp, m.revision(), credit).unwrap();
        assert!(m.game.revealed.is_empty());
        assert!(m.game.looks.iter().all(Vec::is_empty));
    }

    #[test]
    fn crossed_or_stale_offers_cannot_change_the_opening() {
        let mut game = starter("authorized decisions");
        assert!(game.apply(Side::Runner, 0, 0).is_err());
        assert!(game.apply(Side::Corp, 0, 2).is_err());
        game.apply(Side::Corp, 0, 0).unwrap();
        let waiting = game.view(Side::Corp);
        assert!(game.apply(Side::Runner, 0, 1).is_err());
        assert_eq!(game.view(Side::Corp), waiting);
        assert!(game.menu(Side::Corp).is_empty());
        assert!(game.acting_view(Side::Corp).is_none());
    }
}
