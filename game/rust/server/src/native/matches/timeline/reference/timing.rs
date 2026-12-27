//! Test-only counterpart of rules/timing.mjs. Observe actual transitions in
//! Timing::settle_until, including opportunities absent from the final board.
//! Resolve scripts against the authorized menu by type and physical source,
//! never by caption, order or an expected decision supplied by the other engine.
use super::super::super::{board, plan, wire};
use super::{Case, Deck, Game, ManualMatch, PrintId, SIDES, Side, TestResult, Timing, live_table};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{cell::RefCell, io::Write};
use trace7_live::manual::{Action, Binding, RunChoice, combined_movement};

#[derive(Deserialize)]
struct Trace {
    #[serde(flatten)]
    case: Case,
    timing: Value,
    moves: Vec<Move>,
    restore: bool,
}

#[derive(Deserialize)]
struct Move {
    by: Side,
    #[serde(flatten)]
    command: Command,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Command {
    Keep,
    Credit,
    EndTurn,
    Continue,
    JackOut,
    Run { server: String },
    Discard { id: PrintId },
    Select { id: PrintId },
    Rez { id: PrintId },
    FullBreak { id: PrintId },
    Ability { id: PrintId },
}

impl Command {
    fn matches(&self, g: &Game, action: &Action) -> bool {
        match (self, action) {
            (Self::Keep, Action::Keep)
            | (Self::Credit, Action::Credit)
            | (Self::EndTurn, Action::EndTurn)
            | (Self::Continue, Action::Continue)
            | (Self::JackOut, Action::Encounter(RunChoice::JackOut)) => true,
            (Self::Run { server }, Action::Run(target)) => server == target,
            (Self::Discard { id }, Action::Discard(uid))
            | (Self::Select { id }, Action::Select(uid))
            | (Self::Rez { id }, Action::Rez { uid, .. })
            | (Self::FullBreak { id }, Action::Encounter(RunChoice::FullBreak { uid, .. }))
            | (Self::Ability { id }, Action::Ability { uid, .. }) => {
                g.piece(*uid).is_some_and(|card| card.id == *id)
            }
            _ => false,
        }
    }
}

pub(super) fn compare(line: &str, out: &mut impl Write, walk: bool) -> TestResult {
    let Trace {
        case,
        timing: settings,
        moves,
        restore,
    } = serde_json::from_str(line)?;
    let mut table = live_table(&case)?;
    let mut timing = Timing::puzzle(&json!({"timing":settings}))?;
    let position = if let Some(puzzle) = case.puzzle {
        puzzle.open()?
    } else {
        let decks = case.decks.ok_or("Missing lists")?.map(|d| Deck {
            format: case.format.clone(),
            identity: d.identity,
            copies: d.copies,
        });
        Game::recorded_deal(&case.seed, decks, None)?
    };
    let mut game = ManualMatch::opened(position);
    timing.configure(&mut game);
    let mut actor = None;
    let mut frames = Vec::new();
    for step in 0..=64 {
        let trace = RefCell::new(Vec::new());
        timing.settle_until(&mut game, actor, |state| {
            let g = state.trusted_game();
            if let Some(window) = g.window() {
                trace.borrow_mut().push((g.side, window, g.passed, "pass"));
            }
            false
        })?;
        let mut trace = trace.into_inner();
        let g = game.trusted_game();
        let side = g.side;
        if let Some(opportunity) = trace.last_mut()
            && g.window().is_some()
        {
            opportunity.3 = if g.combined() || combined_movement(g) {
                "combine"
            } else {
                "stop"
            };
        }
        table.revision = step.try_into()?;
        table.head = table.revision;
        table.track(&game);
        let views = SIDES.map(|seat| {
            let mut view = table.interactive_view(&game, &timing, seat, board::view(&game, seat));
            wire::live(&mut view).unwrap();
            view
        });
        let frame = json!({"trace":trace, "by":side, "views": views});
        let command: Option<Move>;
        let request = if walk {
            serde_json::to_writer(&mut *out, &frame)?;
            writeln!(out)?;
            out.flush()?;
            command = super::read()?;
            command.as_ref()
        } else {
            frames.push(frame);
            moves.get(step)
        };
        let Some(request) = request else {
            break;
        };
        if !walk && restore {
            let binding = Binding {
                key: &[77; 32],
                id: "reference",
                seed: &case.seed,
                formats: [&case.format; 2],
                step: step.try_into()?,
            };
            let (_, frame) = binding.save_step(&game, &timing, None)?;
            (game, timing) = binding.resume_step::<Timing>(&frame)?;
        }
        let legal: Vec<_> = timing
            .player_indices(&game, side)
            .filter(|&i| {
                request
                    .command
                    .matches(game.trusted_game(), &game.menu(side)[i])
            })
            .collect();
        // Return the first divergent board for a useful diff. An unfinished
        // trace or a rejected command always fails the JavaScript harness.
        if side != request.by || legal.len() != 1 {
            return Err(format!("Expected one authorized move, got {legal:?} for {side:?}").into());
        }
        let i = legal[0];
        let choice = plan::Choice::planned(&game, side, i, plan::Plan::Single)?;
        timing.configure(&mut game);
        timing.before_choice(&game, i)?;
        timing.plan_approach(&game, i, false)?;
        choice.apply(&mut game, side)?;
        actor = Some(side);
    }
    if !walk {
        serde_json::to_writer(&mut *out, &frames)?;
        writeln!(out)?;
    }
    Ok(())
}
