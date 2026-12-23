//! Native counterpart of tests/matches/driver.ts. Only the acting player's
//! public menu is used for selectors, including on branches off a saved state.
use crate::{
    Action, Game, Side,
    priority::{self, Decision, Mode},
    puzzle::Position,
    view,
};
use serde_json::{Value, from_slice, to_vec};

mod agenda;

pub(super) struct Board {
    pub game: Game,
    seed: String,
    pub hold_encounter: bool,
    pub accesses: Vec<String>,
    pub installs: Vec<crate::Uid>,
}

impl Board {
    pub fn open(position: Value) -> Self {
        let seed = format!("puzzle/{}", position["id"].as_str().unwrap());
        let game = serde_json::from_value::<Position>(position)
            .unwrap()
            .open()
            .unwrap();
        Self::start(game, seed)
    }

    pub fn start(game: Game, seed: String) -> Self {
        let mut board = Self {
            game,
            seed,
            hold_encounter: false,
            accesses: Vec::new(),
            installs: Vec::new(),
        };
        board.present();
        board
    }

    fn present(&mut self) {
        // Apply the same automatic passes as a Smart game. Always stop on
        // an actual decision, even if the next test selector would miss it.
        for _ in 0..64 {
            let actions = self.game.actions();
            let hold = self.hold_encounter
                && self.game.side == Side::Runner
                && self.game.window() == Some("encounter-ice");
            let mode = if hold { Mode::Always } else { Mode::Smart };
            match priority::policy(&self.game, &actions, mode, !hold) {
                Decision::Stop => return,
                Decision::Combine => self.game.combine().unwrap(),
                Decision::Pass(i) => {
                    let mut revealed = std::mem::take(&mut self.game.revealed);
                    let mut looks = std::mem::take(&mut self.game.looks);
                    self.game.apply_automatic(actions[i].clone()).unwrap();
                    revealed.append(&mut self.game.revealed);
                    self.game.revealed = revealed;
                    for (prior, next) in looks.iter_mut().zip(&mut self.game.looks) {
                        prior.append(next);
                    }
                    self.game.looks = looks;
                }
            }
        }
        panic!("automatic passes never yielded a menu");
    }

    pub fn reopen(&self) -> Self {
        let mut game: Game = from_slice(&to_vec(&self.game).unwrap()).unwrap();
        game.bind(&self.seed, self.game.formats.each_ref().map(String::as_str))
            .unwrap();
        let other = Self {
            game,
            seed: self.seed.clone(),
            hold_encounter: self.hold_encounter,
            accesses: self.accesses.clone(),
            installs: self.installs.clone(),
        };
        self.compare(&other);
        other
    }

    fn compare(&self, other: &Self) {
        let menu = self.game.actions();
        assert_eq!(menu, other.game.actions());
        for side in [Side::Corp, Side::Runner] {
            assert_eq!(
                view::view(&self.game, side, &menu),
                view::view(&other.game, side, &menu),
                "restored {side:?} projection"
            );
        }
        assert_eq!(
            serde_json::to_value(&self.game).unwrap(),
            serde_json::to_value(&other.game).unwrap(),
            "private position diverged"
        );
    }

    pub fn offers(&self) -> Vec<Value> {
        let frame = view::view(&self.game, self.game.side, &self.game.actions());
        frame["actions"].as_array().unwrap().clone()
    }

    #[track_caller]
    pub fn choose(&mut self, pick: impl Fn(&Value) -> bool) {
        let offers = self.offers();
        let index = offers
            .iter()
            .position(pick)
            .unwrap_or_else(|| panic!("no matching choice among {offers:?}"));
        self.choose_index(index, None);
    }

    #[track_caller]
    pub fn choose_index(&mut self, index: usize, rows: Option<&[usize]>) {
        let menu = self.game.actions();
        let offers = self.offers();
        assert_eq!(offers.len(), menu.len());
        let action = menu[index].clone();
        let plan = rows.map(|rows| (offers[index]["breakQuote"]["ice"].as_str().unwrap(), rows));
        let mut cold = self.reopen();
        let result = self.submit(action.clone(), plan);
        assert_eq!(result, cold.submit(action, plan));
        assert_eq!(self.game.activity(), cold.game.activity());
        self.compare(&cold);
    }

    fn submit(&mut self, action: Action, plan: Option<(&str, &[usize])>) -> Vec<Action> {
        self.game.begin_recording();
        let result = match plan {
            Some((ice, rows)) => self.game.apply_break(action, ice, rows.to_vec()),
            None => self.game.apply_and_offer(action),
        }
        .unwrap();
        self.present();
        for event in &self.game.activity().events {
            match &event.fact {
                crate::Occurrence::Accessed { from, .. } => self.accesses.push(from.clone()),
                crate::Occurrence::Installed { card, .. } => self.installs.push(card.uid),
                _ => {}
            }
        }
        result
    }

    #[track_caller]
    pub fn card(&mut self, id: &str) {
        self.choose(|a| a["id"] == id);
    }

    #[track_caller]
    pub fn kind(&mut self, kind: &str) {
        self.choose(|a| a["kind"] == kind);
    }

    #[track_caller]
    pub fn until_action(&mut self) {
        for _ in 0..12 {
            if self.game.phase == crate::Phase::Action {
                return;
            }
            self.kind("continue");
        }
        assert_eq!(self.game.phase, crate::Phase::Action);
    }

    #[track_caller]
    pub fn run(&mut self, server: &str) {
        self.choose(|a| a["kind"] == "run" && a["server"] == server);
    }
}
