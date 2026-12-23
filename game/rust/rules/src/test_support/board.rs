//! Native counterpart of tests/matches/driver.ts. Select from the acting
//! player's menu, including on branches off a saved state. For anonymous
//! duplicate prints, check the physical selection against the engine action.
use crate::{
    Action, Game, Side,
    priority::{self, Decision, Mode},
    puzzle::Position,
    view,
};
use serde_json::{Value, from_slice, to_vec};

mod agenda;
mod agenda_audit;
mod asset_audit;
mod cascades;
mod condition_order;
mod corp_order;
mod equipment_audit;
mod identity;
mod positions;

pub(super) struct Board {
    pub game: Game,
    seed: String,
    held_window: Option<(Side, &'static str)>,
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
            held_window: None,
            accesses: Vec::new(),
            installs: Vec::new(),
        };
        board.present();
        board
    }

    /// Keep an explicit stop for this seat across moves and restored branches.
    pub fn hold(&mut self, side: Side, window: &'static str) {
        self.held_window = Some((side, window));
    }

    fn present(&mut self) {
        // Apply the same automatic passes as a Smart game. Always stop on
        // an actual decision, even if the next test selector would miss it.
        for _ in 0..64 {
            let actions = self.game.actions();
            let hold = self.held_window.is_some_and(|(seat, window)| {
                seat == self.game.side && self.game.window() == Some(window)
            });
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
            held_window: self.held_window,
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
        let menu = self.game.actions();
        let frame = view::view(&self.game, self.game.side, &menu);
        let rows = frame["actions"].as_array().unwrap();
        let hand = &self.game.player(self.game.side.other()).hand;
        let mut previous = None;
        for (action, row) in menu.iter().zip(rows) {
            let Action::Select(uid) = action else {
                continue;
            };
            let Some(piece) = hand.iter().find(|p| p.uid == *uid) else {
                continue;
            };
            let print = piece.id.name();
            assert_eq!(row["id"], print);
            assert_eq!(row["cardPick"], true);
            assert!(row.get("card").is_none() && row.get("uid").is_none());
            assert!(
                previous.is_none_or(|last| last <= print),
                "hand picks must be in print order"
            );
            previous = Some(print);
        }
        rows.clone()
    }

    /// A disclosed print authorizes the choice without revealing its handle.
    /// A title alone would silently pick the wrong copy in a duplicate hand.
    pub(super) fn offers_copy(&self, row: &Value, index: usize, uid: crate::Uid) -> bool {
        if row.get("card").is_some() {
            return row["card"] == self.game.uid(uid);
        }
        row["cardPick"] == true
            && self
                .game
                .player(self.game.side.other())
                .hand
                .iter()
                .any(|p| p.uid == uid)
            && self.game.actions()[index] == Action::Select(uid)
    }

    #[track_caller]
    fn choose_copy(&mut self, uid: crate::Uid, filter: impl Fn(&Value) -> bool) {
        let rows = self.offers();
        let index = rows
            .iter()
            .enumerate()
            .position(|(i, row)| filter(row) && self.offers_copy(row, i, uid))
            .unwrap_or_else(|| panic!("missing copy {uid:?} in {rows:?}"));
        self.choose_index(index, None);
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

mod cost_cases;

mod target_cases;

mod damage_choices;
mod driver;
mod red_corp;
mod roots;

mod ice_windows;

mod installation;

mod interrupts;
mod program_audit;

mod event_audit;

mod operation_modes;

mod ice_rows;
mod run_cases;

mod rig_audit;

mod ice_choices;
mod upgrade_audit;

mod amounts;
mod operation_costs;
mod shared_legality;

mod rig_rulings;
mod rulings;

mod heist;
