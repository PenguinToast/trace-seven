//! Differential test adapter for ../comparison.mjs. Every policy call uses
//! the live typed observation. JSON only carries fixture input and diagnostics
//! for the comparison process, never a policy's board or action menu.
use serde::Deserialize;
use serde_json::{Value, json, value::RawValue};
use std::io::{self, BufRead, Write};
use trace7_ai::{Context, List, Memory, decide, memory_after};
use trace7_live::manual::{
    ManualMatch, Side, board,
    priority::{self, Decision, Mode},
};

#[derive(Deserialize)]
struct Registration {
    cards: List,
}

#[derive(Deserialize)]
struct Opening<'a> {
    seed: String,
    #[serde(borrow)]
    decks: &'a RawValue,
    level: u8,
    seat: Side,
    #[serde(default)]
    teacher_force: bool,
}

#[derive(Deserialize)]
struct Step {
    index: usize,
    roll: Option<f64>,
}

struct Fixture {
    game: ManualMatch,
    lists: [List; 2],
    level: u8,
    memory: Memory,
    seat: Side,
    teacher_force: bool,
}

impl Fixture {
    fn open(opening: Opening<'_>) -> Result<Self, String> {
        let raw = opening.decks.get();
        let mut game = ManualMatch::from_decks(&opening.seed, raw.as_bytes())?;
        game.set_priority([false; 2], false, false);
        game.set_start_smart([true; 2]);
        game.set_smart(true, [true; 2]);
        let decks: [Registration; 2] = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        Ok(Self {
            game,
            lists: decks.map(|deck| deck.cards),
            level: opening.level,
            seat: opening.seat,
            teacher_force: opening.teacher_force,
            memory: Default::default(),
        })
    }

    fn settle(&mut self) -> Result<(), String> {
        for _ in 0..256 {
            let state = self.game.trusted_game();
            if state.winner.is_some() {
                return Ok(());
            }
            let side = state.side;
            match priority::policy(state, self.game.menu(side), Mode::Smart, true) {
                Decision::Pass(i) => self.game.apply_automatic(side, self.game.revision(), i)?,
                Decision::Combine => return self.game.combine().map_err(String::from),
                Decision::Stop => return Ok(()),
            }
        }
        Err("Smart priority did not settle".into())
    }

    fn step(&mut self, request: Step) -> Result<Value, String> {
        let state = self.game.trusted_game();
        if let Some(winner) = state.winner {
            return Ok(json!({"winner":winner.name()}));
        }
        let side = state.side;
        let ordinal = state.decision_number();
        let mut report = json!({
            "ordinal":ordinal,
            "view":board(&self.game, side),
        });
        if side == self.seat {
            let ctx = Context {
                level: self.level,
                practice: true,
                own: Some(&self.lists[side as usize]),
                opponent: (self.level == 2).then_some(&self.lists[side.other() as usize]),
                roll: request.roll,
            };
            let view = self.game.observation(side)?;
            let decision = decide(&view, &self.memory, ctx)?;
            report["index"] = json!(decision.index);
            self.memory = if request.index == decision.index {
                decision.memory
            } else if self.teacher_force {
                // Discard the divergent proposal and its private intent.
                memory_after(&view, &self.memory, ctx, request.index)?
            } else {
                return Ok(report);
            };
            report["memory"] = json!(self.memory);
        }
        self.game.begin_recording();
        self.game.apply(side, self.game.revision(), request.index)?;
        self.settle()?;
        report["winner"] = json!(self.game.trusted_game().winner.map(|seat| seat.name()));
        Ok(report)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut game = None;
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        // RawValue retains the exact registration bytes for admission.
        let result = if let Some(request) = line.strip_prefix("start ") {
            game = None;
            Fixture::open(serde_json::from_str(request)?).map(|new| {
                let reply = json!({"ready":true, "teacherForce":new.teacher_force});
                game = Some(new);
                reply
            })
        } else {
            game.as_mut()
                .ok_or("Start a game first")?
                .step(serde_json::from_str(&line)?)
        };
        let report = result.unwrap_or_else(|error| json!({"error": error}));
        serde_json::to_writer(&mut out, &report)?;
        writeln!(out)?;
        out.flush()?;
    }
    Ok(())
}
