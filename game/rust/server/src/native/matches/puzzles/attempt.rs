//! Fresh attempts from tests/puzzles/play.ts. The solver uses seat-visible
//! actions. The opponent uses the same scripted replies and policy memory as
//! the native puzzle editor, including on lines absent from the demonstration.
use super::super::{Timing, bot};
use super::{BoardChoice, Game, ManualMatch, Plan, Side, solution};
use Move::*;
use Side::{Corp, Runner};
use serde::Deserialize;
use serde_json::Value;
use std::sync::LazyLock;
use trace7_live::manual::Piece;

mod conditions;
mod corp;
mod corp_expansion;
mod corp_expert;
mod corp_reply;
mod editor_zones;
mod hosting;
mod multi_turn;
mod positions;
mod runner;
mod runner_expansion;
mod runner_expert;
mod runner_reply;
mod shortcuts;
pub(in crate::native) use positions::sample as sample_position;
pub(in crate::native) use shortcuts::solved_shortcut;
mod special_ops;
mod turn_history;
mod virus_plans;

static PUZZLES: LazyLock<Vec<Value>> = LazyLock::new(|| {
    [
        include_str!("../../../../../../puzzles/catalog.json"),
        include_str!("../../../../../../puzzles/expansion.json"),
    ]
    .into_iter()
    .flat_map(|text| serde_json::from_str::<Vec<Value>>(text).unwrap())
    .collect()
});

fn puzzle(id: &str) -> &'static Value {
    PUZZLES
        .iter()
        .find(|p| p["id"] == id)
        .unwrap_or_else(|| panic!("missing puzzle {id}"))
}

struct Attempt {
    game: ManualMatch,
    solver: Side,
    plan: Option<Plan>,
    memory: trace7_ai::Memory,
    timing: Timing,
    revision: i32,
    id: String,
}

impl std::ops::Deref for Attempt {
    type Target = Game;
    fn deref(&self) -> &Game {
        self.game.trusted_game()
    }
}

#[derive(Debug, Clone, Copy)]
enum Move<'a> {
    Play(&'a str),
    Install(&'a str, &'a str),
    Run(&'a str),
    Server(&'a str),
    Advance(&'a str),
    Score(&'a str),
    Rez(&'a str),
    Ability(&'a str),
    Break(&'a str),
    Pick(&'a str),
    Mode(&'a str),
    Amount(i16),
    Answer(bool),
    Decline,
    Pass,
    Credit,
    End,
    Steal,
    TrashWith(&'a str),
    Effect(&'a str, &'a str),
    Take(&'a str),
    Row(usize),
    Leave,
    Hidden,
    Kind(&'a str),
}

impl Move<'_> {
    fn matches(self, a: &Value) -> bool {
        let kind = &a["kind"];
        let card = &a["id"];
        match self {
            Play(id) => kind == "play" && card == id,
            Install(id, server) => kind == "play" && card == id && a["server"] == server,
            Run(server) => kind == "run" && a["server"] == server,
            Server(server) => kind == "choice" && (a["server"] == server || a["mode"] == server),
            Advance(id) => kind == "advance" && card == id,
            Score(id) => kind == "score" && card == id,
            Rez(id) => kind == "rez" && card == id,
            Ability(id) => kind == "ability" && card == id,
            Effect(id, mode) => {
                card == id
                    && (a["abilityMode"] == mode
                        || a["dynamic"] == mode
                        || mode == "break" && a["breakCount"].is_number() && kind == "ability")
            }
            Break(id) => {
                kind == "dynamic-ability" && card == id && a["dynamic"] == "auto-pump-and-break"
            }
            Pick(id) => matches!(kind.as_str(), Some("choice" | "select")) && card == id,
            Mode(mode) => kind == "choice" && a["mode"] == mode,
            Amount(n) => {
                kind == "choice"
                    && (a["mode"] == n
                        || a["mode"]
                            .as_str()
                            .is_some_and(|s| s.parse::<i16>() == Ok(n)))
            }
            TrashWith(id) => a["access"] == "trash" && a["accessSource"] == id,
            Answer(yes) => a["answer"] == yes,
            Decline => a["answer"] == false || a["mode"] == "decline",
            Pass => kind == "continue",
            Credit => kind == "credit",
            End => kind == "end-turn",
            Steal | Take(_) => a["access"] == "steal",
            Row(i) => a["subIndex"] == i || a["pickPurpose"] == "fireSub" && a["mode"] == i,
            Leave => a["access"] == "leave",
            Hidden => a["card"].is_string() && card.is_null(),
            Kind(k) => kind == k,
        }
    }
}

fn start(id: &str) -> Attempt {
    Attempt::open(puzzle(id), 0)
}

impl Attempt {
    fn open(def: &Value, preferred: usize) -> Self {
        let mut game = ManualMatch::from_puzzle(def).unwrap();
        let mut timing = Timing::puzzle(def).unwrap();
        timing.configure(&mut game);
        timing.settle(&mut game).unwrap();
        let mut plan = Plan::load(def).unwrap();
        if let Some(plan) = &mut plan {
            plan.tie_break = preferred;
        }
        let mut g = Self {
            game,
            timing,
            plan,
            memory: Default::default(),
            solver: Side::deserialize(&def["side"]).unwrap(),
            revision: 0,
            id: def["id"].as_str().unwrap().into(),
        };
        g.respond();
        g
    }

    fn view(&self) -> Value {
        solution::with_modes(
            &self.game,
            self.side,
            trace7_live::manual::board(&self.game, self.side),
        )
    }

    fn installed(&self, id: &str) -> &Piece {
        self.rig
            .iter()
            .find(|p| p.id.name() == id)
            .unwrap_or_else(|| panic!("missing installed {id}"))
    }

    fn offered(&self, movement: Move<'_>) -> bool {
        self.view()["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| movement.matches(a))
    }

    fn apply(&mut self, choice: BoardChoice) {
        let side = self.side;
        self.revision += 1;
        self.game.begin_revision(self.revision.try_into().unwrap());
        choice
            .apply_scripted(&mut self.game, side, &mut self.timing)
            .unwrap_or_else(|e| panic!("{} move {}: {e}", self.id, self.revision));
    }

    fn respond(&mut self) {
        let start = self.revision;
        while self.winner.is_none() && self.side != self.solver {
            assert!(self.revision - start < 50, "{} opponent stalled", self.id);
            let scripted = self
                .plan
                .as_mut()
                .and_then(|p| p.choose(&self.game, self.revision + 1).unwrap());
            let scripted = match scripted {
                Some(super::Reply::Control(c)) => {
                    self.revision += 1;
                    c.apply(&mut self.game, &mut self.timing).unwrap();
                    continue;
                }
                Some(super::Reply::Move(choice)) => Some(choice),
                None => None,
            };
            let choice = bot::puzzle_decision(&self.game, &mut self.memory, scripted).unwrap();
            self.apply(choice);
        }
    }

    #[track_caller]
    fn choose(&mut self, what: impl std::fmt::Debug, predicate: impl Fn(&Value) -> bool) {
        let v = self.view();
        let i = v["actions"].as_array().unwrap().iter().position(predicate);
        assert!(
            i.is_some(),
            "{} missing {what:?} at {} ({}, {:?}) {}",
            self.id,
            self.revision,
            v["phase"],
            self.winner,
            v["actions"]
        );
        self.apply(BoardChoice::single(&self.game, self.side, i.unwrap()).unwrap());
        self.respond();
    }

    #[track_caller]
    fn play<'a>(&mut self, moves: impl IntoIterator<Item = Move<'a>>) {
        for movement in moves {
            if let Take(id) = movement {
                let v = self.view();
                assert_eq!(
                    v["focus"]["id"].as_str().or(v["access"]["id"].as_str()),
                    Some(id)
                );
            }
            self.choose(movement, |a| movement.matches(a));
        }
    }
}
