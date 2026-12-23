//! Admission, choice ownership and persistence for the production rules.
//! The server authenticates a requested seat before asking for a projection.
use serde_json::{Value, value::RawValue};
pub use trace7_rules::run::{ArchiveOffer, ArchiveTool, Choice as RunChoice, breaker};
pub use trace7_rules::view;
pub use trace7_rules::{
    Action, Card, Game, Kind, Phase, Piece, PrintId, Side, TriggerPlan, card, cards, id, priority,
    runner::printed_cost, view::ability_terms,
};
pub use trace7_rules::{
    Activity, Cause, CounterKind, DamageType, JournalEntry, Location, Occurrence, Origin, Pool,
    Rule, ScoreExit, Source, Transaction,
};
use trace7_rules::{Deck, definition};

/// Read-only balances for seat-visible prices. Payment and eligible sources
/// stay in the same rules module as the actions that consume them.
pub mod funding {
    pub use trace7_rules::pay::{ability, install, ordinary, stealth, trash};
}

pub mod facts;
#[cfg(feature = "checkpoint")]
mod import;
mod install;
mod mission;
pub mod puzzle;
#[cfg(feature = "checkpoint")]
mod save;
#[cfg(feature = "checkpoint")]
pub use save::{Binding, Failure, Frame, MAX_DELTAS};

#[derive(Clone)]
pub struct ManualMatch {
    game: Game,
    menu: Vec<Action>,
    revision: u64,
}

/// Check the whole registration before it can be selected or dealt. An
/// absent definition is distinct from an intentionally blank identity.
pub fn registration(raw: &RawValue, side: Side) -> Result<Deck, String> {
    let deck = trace7_formats::manual_deck(raw.get().as_bytes())
        .ok_or("Choose a legal deck for this side and format.")?;
    if deck.side != side.name() {
        return Err("Wrong seat".into());
    }
    let supported = |name: &str| {
        let print = id(name)?;
        if definition(print).is_none() {
            return Err(format!(
                "{} is unavailable in this version.",
                card(print).title
            ));
        }
        Ok(print)
    };
    let identity = supported(&deck.identity)?;
    let size = deck.cards.values().map(|&n| usize::from(n)).sum::<usize>();
    if !(5..=1024).contains(&size) {
        return Err("Invalid registration size".into());
    }
    // Report a stable missing print even when several cards lack definitions.
    let mut entries = deck.cards.into_iter().collect::<Vec<_>>();
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let mut copies = Vec::with_capacity(size);
    for (name, count) in entries {
        copies.extend(std::iter::repeat_n(supported(&name)?, count.into()));
    }
    Ok(Deck {
        identity,
        copies,
        format: deck.format.into_owned(),
    })
}

pub fn board(game: &ManualMatch, seat: Side) -> Value {
    view::view(&game.game, seat, game.menu(seat))
}

impl ManualMatch {
    /// Record the chosen action and any automatic steps as one unit.
    pub fn begin_recording(&mut self) {
        self.game.begin_recording();
    }

    fn parse_pair(bytes: &[u8]) -> Result<[Deck; 2], String> {
        let [left, right]: [&RawValue; 2] =
            serde_json::from_slice(bytes).map_err(|_| "Expected [corp, runner]")?;
        let decks = [
            registration(left, Side::Corp)?,
            registration(right, Side::Runner)?,
        ];
        if !trace7_formats::can_pair_formats(&decks[0].format, &decks[1].format) {
            return Err("Pick matching introductory or constructed decks".into());
        }
        Ok(decks)
    }

    pub fn from_decks(seed: &str, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self::opened(Game::recorded_deal(
            seed,
            Self::parse_pair(bytes)?,
            None,
        )?))
    }

    fn opened(game: Game) -> Self {
        let menu = game.actions();
        Self {
            game,
            menu,
            revision: 0,
        }
    }

    /// Preferences only affect the next instruction. Applying them must not
    /// change the offer or invalidate a choice while its owner is waiting.
    pub fn set_priority(
        &mut self,
        manual_windows: [bool; 2],
        review_programs: bool,
        always_review_programs: bool,
    ) {
        trace7_rules::run::configure(&mut self.game, manual_windows);
        let runner = &mut self.game.runner_state;
        runner.review_programs = review_programs;
        runner.always_review_programs = always_review_programs;
    }

    pub fn set_manual_funding(&mut self, manual: [bool; 2]) {
        self.game.manual_funding = manual;
    }

    pub fn set_smart(&mut self, movement: bool, approach_server: [bool; 2]) {
        trace7_rules::run::set_smart(&mut self.game, movement, approach_server);
    }

    pub fn set_start_smart(&mut self, smart: [bool; 2]) {
        self.game.set_start_smart(smart);
        if self.game.phase == Phase::Start {
            self.menu = self.game.actions();
        }
    }

    pub fn forget_turn_pass(&mut self, seat: Side, owner: Side) -> Result<(), &'static str> {
        self.game.forget_turn_pass(seat, owner)
    }

    /// Save consent for this seat and active turn only if the pass succeeds.
    pub fn apply_kept_pass(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
    ) -> Result<(), &'static str> {
        if self.revision != generation || self.menu(seat).get(index) != Some(&Action::Continue) {
            return Err("Invalid or stale input");
        }
        let mut next = self.clone();
        next.game.keep_turn_pass()?;
        next.apply(seat, generation, index)?;
        *self = next;
        Ok(())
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
        const INVALID: &str = "Invalid install plan";
        if seat != Side::Runner || self.revision != generation {
            return Err(INVALID);
        }
        let action = self.menu(seat).get(index).ok_or(INVALID)?;
        let Action::Install {
            uid, server: None, ..
        } = action
        else {
            return Err(INVALID);
        };
        let offer = view::action(&self.game, action);
        if !offer["programInstall"].is_string() {
            return Err(INVALID);
        }
        let suggested = match target {
            None => None,
            Some(handle) => {
                if !offer["programTargets"]
                    .as_array()
                    .is_some_and(|targets| targets.iter().any(|id| id == handle))
                {
                    return Err(INVALID);
                }
                let old = self
                    .game
                    .rig
                    .iter()
                    .find(|p| self.game.handle(p) == handle)
                    .ok_or(INVALID)?;
                Some((*uid, old.uid))
            }
        };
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
        if self.game.revealed.is_empty() && self.game.looks.iter().all(Vec::is_empty) {
            return self.apply(seat, generation, index);
        }
        let mut revealed = std::mem::take(&mut self.game.revealed);
        let mut private = std::mem::take(&mut self.game.looks);
        let result = self.apply(seat, generation, index);
        revealed.append(&mut self.game.revealed);
        self.game.revealed = revealed;
        for (prior, next) in private.iter_mut().zip(&mut self.game.looks) {
            prior.append(next);
        }
        self.game.looks = private;
        result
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
    pub fn acting_view(&self, seat: Side) -> Option<Value> {
        (seat == self.game.side && self.game.winner.is_none()).then(|| board(self, seat))
    }
    pub fn view(&self, seat: Side) -> Option<Value> {
        self.game.winner.is_none().then(|| board(self, seat))
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn combine(&mut self) -> Result<(), &'static str> {
        self.game.combine()?;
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
        if self.game.winner.is_some() {
            return Err("Match finished");
        }
        self.revision = self.revision.checked_add(1).ok_or("Decision limit")?;
        self.game.generation = self.revision;
        self.game.win(side.other(), "concession");
        self.menu.clear();
        Ok(())
    }
    pub fn apply_break(
        &mut self,
        seat: Side,
        generation: u64,
        index: usize,
        ice: &str,
        rows: Vec<usize>,
    ) -> Result<(), &'static str> {
        if seat != Side::Runner || self.revision != generation {
            return Err("Invalid or stale input");
        }
        let action = self
            .menu(seat)
            .get(index)
            .ok_or("Invalid or stale input")?
            .clone();
        self.menu = self.game.apply_break(action, ice, rows)?;
        self.revision = self.game.generation;
        Ok(())
    }

    pub fn apply_picks(
        &mut self,
        seat: Side,
        generation: u64,
        picks: Vec<trace7_rules::Uid>,
    ) -> Result<(), &'static str> {
        if self.game.side != seat || self.revision != generation {
            return Err("Invalid or stale input");
        }
        self.menu = self.game.apply_picks(picks)?;
        self.revision = self.game.generation;
        Ok(())
    }

    pub fn apply_order(
        &mut self,
        seat: Side,
        generation: u64,
        indices: &[usize],
        plan: TriggerPlan,
    ) -> Result<(), &'static str> {
        if self.revision != generation {
            return Err("Invalid or stale input");
        }
        let actions = indices
            .iter()
            .map(|&i| {
                self.menu(seat)
                    .get(i)
                    .cloned()
                    .ok_or("Invalid or stale input")
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.menu = self.game.apply_order(&actions, plan)?;
        self.revision = self.game.generation;
        Ok(())
    }

    pub fn cancel_order(&mut self, seat: Side) -> Result<(), &'static str> {
        self.game.cancel_order(seat)?;
        self.revision = self.game.generation;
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
        if self.game.side != seat || self.revision != generation {
            return Err("Invalid or stale input");
        }
        let action = self
            .menu
            .get(index)
            .ok_or("Invalid or stale input")?
            .clone();
        self.menu = execute(&mut self.game, action)?;
        self.revision = self.game.generation;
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
