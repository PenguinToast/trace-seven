//! Test-only independent game traces. Drive the production manual session,
//! journal projection and authenticated history, including automatic windows.
//! Test commands and responses stay outside the server protocol.
use super::{Events, ManualMatch, Match, PendingLog, SIDES, Side, Timing};
use serde::Deserialize;
use serde_json::Value;
use std::io::{self, Write};
use trace7_live::manual::{
    Binding, board,
    priority::{self, Decision, Mode},
};
use trace7_rules::{Deck, Game, PrintId, mission::Mission, setup::Setup};

mod controls;
mod timing;
use controls::Control;

#[derive(Deserialize)]
struct Seat {
    identity: PrintId,
    copies: Vec<PrintId>,
}

#[derive(Deserialize)]
struct Case {
    seed: String,
    #[serde(default)]
    manual: bool,
    #[serde(default)]
    interactive: bool,
    control: Option<Control>,
    format: String,
    decks: Option<[Seat; 2]>,
    puzzle: Option<trace7_rules::puzzle::Position>,
    choices: Vec<usize>,
    browser: Option<Browser>,
    raid: Option<(trace7_heist::Attempt, String)>,
    mission: Option<(String, Setup)>,
}

/// Render an authored position through the signed, two-seat board bridge.
/// The test browser supplies production wire moves, including any draft.
#[derive(Deserialize)]
struct Browser {
    moves: Vec<Value>,
    #[serde(default)]
    timing: Value,
    #[serde(default)]
    bad_pub: u8,
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn live_table(case: &Case) -> Result<Match, Box<dyn std::error::Error>> {
    use serde_json::json;
    crate::native::KEY.get_or_init(|| [42; 32]);
    let mut seats = super::super::test_seats();
    let puzzle;
    let decks = if let Some(position) = &case.puzzle {
        puzzle = position.decks()?.map(|d| Seat {
            identity: d.identity,
            copies: d.copies,
        });
        &puzzle
    } else {
        case.decks.as_ref().ok_or("Missing lists")?
    };
    for (side, deck) in SIDES.into_iter().zip(decks) {
        let mut cards = std::collections::BTreeMap::new();
        for id in &deck.copies {
            *cards.entry(id.name()).or_insert(0u32) += 1;
        }
        seats[side.name()]["deck"] =
            json!({"format":case.format, "identity":deck.identity, "cards":cards});
    }
    // A live game only offers these to two players in a shared room.
    Ok(serde_json::from_value(json!({
        "id":"reference","room":"reference","seed":case.seed,"title":"Reference","at":1,"revision":0,
        "head":0,"branch":0,"score":{},"seats":seats
    }))?)
}

fn compare(case: Case, out: &mut impl Write, restore: bool, walk: bool) -> TestResult {
    let mut table = if case.interactive {
        Some(live_table(&case)?)
    } else {
        None
    };
    let mut timing = if let Some(browser) = &case.browser {
        Timing::puzzle(&serde_json::json!({"timing":browser.timing}))?
    } else if case.manual {
        Timing::manual()
    } else {
        Timing::smart()
    };
    let mut position = if let Some(puzzle) = case.puzzle {
        puzzle.open()?
    } else if let Some((attempt, private)) = case.raid {
        let deal = attempt.briefing().deal(&private)?;
        Game::from_heist(&case.seed, attempt, deal)?
    } else {
        let decks = case.decks.ok_or("Missing decks")?.map(|d| Deck {
            format: case.format.clone(),
            identity: d.identity,
            copies: d.copies,
        });
        let mission = match case.mission {
            Some((name, setup)) => Some((Mission::new(&name)?, setup)),
            None => None,
        };
        Game::recorded_deal(&case.seed, decks, mission)?
    };
    position.manual_windows = [case.manual; 2];
    if let Some(browser) = &case.browser {
        position.bad_pub = browser.bad_pub;
    }
    let mut game = ManualMatch::opened(position);
    if case.browser.is_some() {
        timing.configure(&mut game);
        timing.settle_move(&mut game, None)?;
    }
    if matches!(case.control, Some(Control::Review)) {
        timing.update(Side::Runner, "review-programs")?;
        timing.update(Side::Runner, "stop/payment/always")?;
        timing.configure(&mut game);
    }
    let mode = if case.manual {
        Mode::Always
    } else {
        Mode::Smart
    };
    let mut choices = case.choices.into_iter();
    let mut previous: Option<PendingLog> = None;
    let mut offsets = [Value::Null, Value::Null];
    let mut anchors = Default::default();
    let mut parent = None;
    let mut step = 0;
    for _ in 0..512 {
        let current = game.trusted_game();
        let by = current.side;
        let menu = game.menu(by);
        // A direct response is already settled by the live timing policy.
        let decision = if case.browser.is_some() || timing.requested() {
            Decision::Stop
        } else {
            priority::policy(current, menu, mode, !case.manual)
        };
        match decision {
            Decision::Pass(i) => game.apply_automatic(by, game.revision(), i)?,
            Decision::Combine(responder) => game.combine_with(responder)?,
            Decision::Stop => {
                let mut events = Events::capture(&game);
                events.offsets(&offsets);
                events.anchors = std::mem::take(&mut anchors);
                if let Some(pending) = &mut previous {
                    pending.decision.finish(&game, pending.disclosure);
                    events.bind_slots(&pending.prior);
                }
                let mut views = SIDES.map(|s| board(&game, s));
                for (s, v) in SIDES.into_iter().zip(&mut views) {
                    let (actor, kind) = previous.as_ref().map_or((Side::Corp, "opening"), |p| {
                        (p.decision.by, p.decision.kind())
                    });
                    anchors[s as usize] = events.project(&game, s, actor, kind, v).anchors;
                }
                if let Some(m) = table.as_mut() {
                    m.revision = i32::try_from(step)?;
                    m.head = m.revision;
                    m.track(&game);
                    for (side, view) in SIDES.into_iter().zip(&mut views) {
                        *view = m.interactive_view(&game, &timing, side, view.take());
                        // The socket transports the seat list beside the view.
                        view["decklist"] = serde_json::to_value(&m.deck(side).cards)?;
                    }
                    controls::check_menu(m, &game, &timing, by, &views)?;
                    if restore && std::env::var_os("TRACE7_TRANSITIONS").is_some() {
                        // Include terminal samples where the catalog driver
                        // observes a menu without submitting another command.
                        let binding = Binding {
                            key: &[77; 32],
                            id: "reference",
                            seed: &case.seed,
                            formats: [&case.format; 2],
                            step,
                        };
                        let (_, checkpoint) = binding.save_step(&game, &(), None)?;
                        let cold = binding.resume_step::<()>(&checkpoint)?.0;
                        super::transitions::check(m, &game, &cold, &binding);
                    }
                    if let Some(control) = &case.control {
                        control.submit(m, &game, &mut timing, &mut views, choices.as_slice())?;
                    }
                } else if let Some(offers) = views[by as usize]["actions"].take().as_array_mut() {
                    timing.expose_menu(&game, by, &mut views[by as usize], offers);
                }
                offsets = views;
                let mut frames = offsets.clone();
                for frame in &mut frames {
                    super::super::wire::live(frame).unwrap();
                }
                serde_json::to_writer(&mut *out, &frames)?;
                writeln!(out)?;
                let next = if let Some(browser) = &case.browser {
                    browser.moves.get(step as usize).map(|_| step as usize)
                } else if walk {
                    out.flush()?;
                    read()?
                } else {
                    choices.next()
                };
                let Some(i) = next else {
                    if let Some(Control::Respond { side }) = case.control
                        && !timing.requested()
                    {
                        if !offsets[side as usize]["responses"].is_array() {
                            return Err("Missing response offer".into());
                        }
                        // A response is its own command. Start a fresh journal,
                        // retaining the prior positions and receipt offsets.
                        game.begin_recording();
                        previous = Some(PendingLog {
                            prior: super::Slots::capture(&game),
                            decision: super::Command::Respond(None).describe(
                                side,
                                &game,
                                Some(&offsets),
                            ),
                            disclosure: game.trusted_game().disclosure(),
                        });
                        timing.update(by, "stop/response/always")?;
                        timing.configure(&mut game);
                        timing.respond(&mut game, side, None)?;
                        if !timing.requested() {
                            return Err("Response was not held".into());
                        }
                        game.disclose();
                        step += 1;
                        continue;
                    }
                    return Ok(());
                };
                if restore {
                    let binding = Binding {
                        key: &[77; 32],
                        id: "reference",
                        seed: &case.seed,
                        formats: [&case.format; 2],
                        step,
                    };
                    let (bytes, _) = binding.save_step(
                        &game,
                        &(current.activity(), &anchors),
                        parent.as_ref(),
                    )?;
                    let frame = binding.open_step(&bytes, parent.as_ref())?;
                    let (restored, (activity, links)) =
                        binding.resume_step::<(trace7_live::manual::Activity, _)>(&frame)?;
                    if restored.menu(by) != menu || activity.events != current.activity().events {
                        return Err(
                            format!("{} step {step} changed after restore", case.seed).into()
                        );
                    }
                    game = restored;
                    anchors = links;
                    parent = Some(frame);
                }
                step += 1;
                if let Some(browser) = &case.browser {
                    let table = table
                        .as_ref()
                        .ok_or("Browser requires an interactive table")?;
                    game.begin_revision(step);
                    let choice = if browser.moves[i]["key"] == "cancel-order" {
                        None
                    } else {
                        Some(
                            super::super::plan::Request::parse(by, &browser.moves[i])?
                                .resolve(table, &game, by)?,
                        )
                    };
                    let command = match &choice {
                        Some(c) => super::Command::select(c)?,
                        None => super::Command::CancelOrder,
                    };
                    previous = Some(PendingLog {
                        prior: super::Slots::capture(&game),
                        decision: command.describe(by, &game, Some(&offsets)),
                        disclosure: game.trusted_game().disclosure(),
                    });
                    if let Some(choice) = choice {
                        choice.apply_scripted(&mut game, by, &mut timing)?;
                    } else {
                        game.cancel_order(by)?;
                    }
                    continue;
                }
                let i = timing
                    .player_indices(&game, by)
                    .nth(i)
                    .ok_or("Unknown player offer")?;
                let logged = super::super::plan::Choice::single(&game, by, i)?;
                previous = Some(PendingLog::begin(&mut game, by, &logged)?);
                if matches!(case.control, Some(Control::Retain)) && choices.as_slice().is_empty() {
                    game.apply_kept_pass(by, game.revision(), i)?;
                } else {
                    game.apply(by, game.revision(), i)?;
                }
                if matches!(case.control, Some(Control::Review)) {
                    timing.settle_move(&mut game, Some(by))?;
                }
            }
        }
    }
    Err("Unterminated automatic decision sequence".into())
}

// Test-only, lockstep client. The first pass chooses from the actual public
// offers. A second, noninteractive pass reopens a checkpoint at each choice.
fn read<T: serde::de::DeserializeOwned>() -> Result<T, Box<dyn std::error::Error>> {
    let mut row = String::new();
    io::stdin().read_line(&mut row)?;
    Ok(serde_json::from_str(&row)?)
}

#[test]
#[ignore = "run with rust/rules/driver.mjs and synthetic decisions"]
fn independent_traces() -> TestResult {
    let Ok(mode) = std::env::var("TRACE7_REFERENCE_CASES") else {
        // Also exercise a restored puzzle when running all database tests.
        let list: Value =
            serde_json::from_str(include_str!("../../../../../../puzzles/catalog.json"))?;
        let puzzle = &list[0];
        let case = Case {
            browser: None,
            seed: format!(
                "puzzle/{}",
                puzzle["id"].as_str().ok_or("missing puzzle id")?
            ),
            format: "puzzle".into(),
            manual: false,
            interactive: false,
            control: None,
            puzzle: Some(serde_json::from_value(puzzle.clone())?),
            decks: None,
            raid: None,
            mission: None,
            choices: vec![0],
        };
        return compare(case, &mut io::sink(), true, false);
    };
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "\nBEGIN TRACE")?;
    if mode == "--prints" {
        let prints: Vec<_> = trace7_catalog::prints()
            .filter(|id| trace7_rules::definition(*id).is_some())
            .collect();
        serde_json::to_writer(&mut out, &prints)?;
        writeln!(out, "\nEND TRACE")?;
        return Ok(());
    }
    out.flush()?;
    loop {
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            break;
        }
        match mode.as_str() {
            "--puzzle-demonstrations" => {
                let def = serde_json::from_str(&line)?;
                let moves = super::super::puzzles::demonstrations(&def)?;
                serde_json::to_writer(&mut out, &moves)?;
                writeln!(out)?;
            }
            "--puzzle-line" => {
                let (def, branch): (Value, usize) = serde_json::from_str(&line)?;
                let frames = super::super::puzzles::diagnostic_line(&def, branch)
                    .map_err(|e| format!("{} line {branch}: {e}", def["id"]))?;
                serde_json::to_writer(&mut out, &frames)?;
                writeln!(out)?;
            }
            "--puzzle" => {
                // Resolve private choice modes in the offline editor. Never
                // add recording metadata to a solver's live socket menu.
                let def: Value = serde_json::from_str(&line)?;
                let position: trace7_rules::puzzle::Position = serde_json::from_value(def.clone())?;
                let decks = position.decks()?.map(|d| d.copies);
                let (result, options) = super::super::diagnostic_options(&def, 0)?;
                assert_eq!(
                    result["validCount"].as_u64(),
                    Some(def["moves"].as_array().unwrap().len() as u64)
                );
                serde_json::to_writer(&mut out, &(&result["view"], options, decks))?;
                writeln!(out)?;
            }
            "--timing" | "--walk-timing" => {
                timing::compare(&line, &mut out, mode == "--walk-timing")?
            }
            "script" | "--direct" | "--walk" | "--sweep" => compare(
                serde_json::from_str(&line)?,
                &mut out,
                matches!(mode.as_str(), "script" | "--sweep"),
                matches!(mode.as_str(), "--walk" | "--sweep"),
            )?,
            _ => return Err("Unknown trace mode".into()),
        }
    }
    writeln!(out, "END TRACE")?;
    Ok(())
}
