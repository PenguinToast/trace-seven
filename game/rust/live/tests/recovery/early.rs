//! Restore cold-match callers at the point where they yielded a decision.
#[path = "early/installation.rs"]
mod installation;
#[path = "early/response.rs"]
mod response;
#[path = "early/routes.rs"]
mod routes;
use super::{
    Action, Aliases, Game, ManualMatch, Phase, Value, continuations::physical_copy, instructions,
    json,
};
use trace7_archive::Position;
use trace7_live::Checkpoint;
use trace7_rules::{
    Effect,
    Side::{Corp, Runner},
    cards::{CorpEffect, Event, Orders},
    definition,
    effects::Task,
    runner::Pending,
};

fn interrupt(g: &mut Game, question: Pending) {
    let mut state = json!(g.runner_state);
    assert!(state["return_to"].is_null());
    state["return_to"] = json!([g.phase, g.side]);
    g.runner_state = serde_json::from_value(state).unwrap();
    assert!(g.runner_pending.replace(question).is_none());
    g.side = Runner;
    g.phase = Phase::Runner;
}

// Preserve effects already committed before the suspended choice, including
// the identities in the first discard batch. A later trigger may inspect it.
fn restore_turn(g: &mut Game, cp: &Checkpoint<'_>) {
    let flags = cp.root.get("flags").unwrap();
    let one = |name| flags.get(name).and_then(|v| v.as_i64()).unwrap_or(0) > 0;
    g.this_turn.agenda_op_credit = one("agendaOpCredit");
    g.this_turn.operation_played = one("played:operation");
    g.runner_state.this_turn.event_played = one("played:event");
    if one("draw:runner") {
        g.runner_state.this_turn.draw_turn = Some(g.serial);
    }
    if let Some(batch) = flags.get("firstStackOrGripTrash").and_then(|v| v.as_i64()) {
        let relevant = cp
            .runtime
            .pieces
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let marks = cp.runtime.pieces.marks(p)?;
                (marks.get("trashedFromHandOrDeck")?.as_i64() == Some(1)
                    && marks.get("trashBatch")?.as_i64() == Some(batch))
                .then_some(i as u32)
            })
            .collect();
        g.runner_state.this_turn.first_trash = Some((g.serial, relevant));
    }
    if one("noScore") {
        g.score_locks.push(trace7_rules::ScoreLock {
            target: None,
            scope: trace7_rules::ScoreScope::Score,
            declaration: None,
        });
    }
}

pub(super) fn resume(
    mut g: Game,
    seed: &str,
    position: &Position,
    record: &Value,
    _aliases: &Aliases,
) -> ManualMatch {
    let cp = Checkpoint::load(position).unwrap();
    restore_turn(&mut g, &cp);
    if let Some(objective) = cp.root.get("objective") {
        let state = objective.to_json();
        assert_eq!(state["side"], json!(g.active));
        let mut target = state["target"].clone();
        if let Some(name) = target["card"].as_str() {
            target["card"] = json!(trace7_rules::id(name).unwrap());
        }
        g.objective=Some(serde_json::from_value(json!({"solver":g.active, "progress":state["count"],"last_turn":g.turn, "target":target})).unwrap());
    }
    let sel = &cp.runtime.resolution.selection;
    let source = || physical_copy(&cp, sel.get("p").unwrap());
    let lookup = |uid: &str| cp.runtime.pieces.iter().position(|p| p.uid == uid).unwrap() as u32;
    match record["early"].as_str().unwrap() {
        "pump" => {
            g = routes::pump(g, seed, &cp, record);
        }
        "prior-ice" => {
            instructions::restore_run(&mut g, seed, &record["route"], &[], lookup);
            g.phase = Phase::Run;
            g.side = Runner;
            g.passed = false;
            g.apply(Action::Continue).unwrap();
            g.apply(Action::Continue).unwrap();
            g.generation = 0;
        }
        "success" => {
            g = instructions::resume(g, seed, position, record)
                .trusted_game()
                .clone();
            let begin = Task::begin_breach(&g).unwrap();
            g = instructions::pending(g, seed, vec![begin]);
        }
        "install" | "include" => {
            instructions::restore_run(&mut g, seed, &record["route"], &[], lookup);
            g = routes::theft(g, seed, &cp, record);
        }
        "search" => {
            use trace7_rules::cards::{Origin, orders::Search};
            let source = lookup(record["stage"]["source"].as_str().unwrap());
            let tail = Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Hand)));
            let mut stack = vec![Task::FinishPlay {
                owner: Corp,
                source,
                remove_after: None,
            }];
            for effect in [tail, Effect::Corp(CorpEffect::ToHq(Search::RevealAgenda))] {
                stack.push(Task::Apply {
                    owner: Corp,
                    source,
                    subject: None,
                    event: Some(Event::Played),
                    sibling: None,
                    effect,
                });
            }
            g = instructions::pending(g, seed, stack);
            g.phase = Phase::Response;
            g.passed = false;
            g.apply(Action::Continue).unwrap();
            g.generation = 0;
        }
        "start" => {
            assert_eq!(g.active, Runner);
            g.phase = Phase::Start;
            g.passed = true;
            g.apply(Action::Continue).unwrap();
            if sel.get("q").is_some() {
                let action =
                    Action::Runner(trace7_rules::runner::Choice::Order(g.runner.identity.uid));
                g.apply(action).unwrap();
            }
            g.generation = 0;
        }
        "shuffle" => {
            use trace7_rules::cards::orders::modes::{ModeId, Progress};
            let source = lookup(record["stage"]["source"].as_str().unwrap());
            let progress = cp
                .runtime
                .resolution
                .active
                .last()
                .unwrap()
                .progress
                .get("taken")
                .unwrap();
            assert_eq!(progress.to_json(), json!(["draw-and-shuffle"]));
            let next = Effect::Corp(CorpEffect::Orders(Orders::Modes(Progress::AfterFirst(
                ModeId::DrawAndShuffle,
            ))));
            let stack = vec![
                Task::FinishPlay {
                    owner: Corp,
                    source,
                    remove_after: None,
                },
                Task::Apply {
                    owner: Corp,
                    source,
                    subject: None,
                    event: None,
                    sibling: None,
                    effect: next,
                },
            ];
            g = instructions::pending(g, seed, stack);
            g.phase = Phase::Response;
            g.ask(
                Corp,
                Corp,
                source,
                Effect::Corp(CorpEffect::Orders(Orders::ShuffleOneFromHq)),
            )
            .unwrap();
        }
        "type" => {
            use trace7_rules::{Effect, cards::selection::Inspection};
            let source = lookup(record["stage"]["source"].as_str().unwrap());
            let [Effect::Inspect(Inspection::AdvanceThenName { next, .. })] =
                definition(g.piece(source).unwrap().id).unwrap().play
            else {
                panic!()
            };
            let task = trace7_rules::effects::Task::FinishPlay {
                owner: Corp,
                source,
                remove_after: None,
            };
            g = instructions::pending(g, seed, vec![task]);
            g.ask(Corp, Corp, source, Effect::Inspect(Inspection::Name(*next)))
                .unwrap();
        }
        "end-window" => {
            g.phase = Phase::End;
        }
        "host" | "memory" => {
            let i = g
                .runner
                .resolving
                .iter()
                .position(|p| p.uid == source())
                .unwrap();
            let incoming = g.runner.resolving.remove(i);
            let question = if record["early"] == "host" {
                Pending::Host { incoming }
            } else {
                Pending::Memory {
                    incoming,
                    replacing: vec![],
                    requested: false,
                }
            };
            interrupt(&mut g, question);
        }
        "trade" | "grip" => {
            let source = source();
            let def = definition(g.rig.iter().find(|p| p.uid == source).unwrap().id).unwrap();
            let question = if record["early"] == "trade" {
                let index = def
                    .abilities
                    .iter()
                    .position(|a| {
                        a.requirement
                            == Some(trace7_rules::cards::ability::Requirement::ProgramTrade)
                    })
                    .unwrap();
                Pending::TradeProgram { source, index }
            } else {
                let index = def
                    .abilities
                    .iter()
                    .position(|a| a.cost == trace7_rules::cards::ability::Cost::TrashGrip)
                    .unwrap();
                Pending::TrashGrip { source, index }
            };
            interrupt(&mut g, question);
        }
        "score" | "ability" | "variable" => {
            let source = source();
            let action = match record["early"].as_str().unwrap() {
                "score" => {
                    g.phase = Phase::Response;
                    Action::Score(source)
                }
                "ability" => {
                    g.runner.clicks += 1;
                    Action::Ability {
                        uid: source,
                        index: 0,
                    }
                }
                "variable" => {
                    g.corp.clicks += 1;
                    g.actions()
                        .into_iter()
                        .find(|a| matches!(a,Action::Play{uid,..}if *uid==source))
                        .unwrap()
                }
                _ => unreachable!(),
            };
            assert!(g.actions().contains(&action), "{:?}", g.actions());
            g.apply(action).unwrap();
            g.generation = 0;
        }
        "rez" | "through" | "toll-row" | "credit-row" | "interrupt" | "break" | "steal"
        | "pay-grip" | "draw-sub" => {
            g = routes::interrupt_route(g, &cp, record);
        }
        "mark" => {
            g.runner_state.this_turn.mark = Some(
                sel.get("markedServer")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned(),
            );
            return instructions::resume(g, seed, position, record);
        }
        "pass" => {
            let pass = cp.root.get("responsePass").unwrap();
            assert!(pass.get("declined").is_some(), "{:?}", pass.to_json());
            g.phase = Phase::Response;
            g.side = Runner;
            g.passed = true;
            let copy = lookup(record["declined"]["copy"].as_str().unwrap());
            assert_eq!(
                g.piece(copy).unwrap().id.name(),
                record["declined"]["print"]
            );
            let abilities = g
                .legal_actions()
                .into_iter()
                .filter_map(|a| match a {
                    Action::Ability { uid, .. } => Some(uid),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(abilities, [copy]);
            g.apply(Action::Continue).unwrap();
            g.generation = 0;
            let game = instructions::resume(g, seed, position, record);
            let mut staged = game.trusted_game().clone();
            staged.passed = false;
            let prompt = staged.prompt.as_mut().unwrap();
            prompt.resume = Phase::Response;
            g = staged;
        }
        "play" => {
            let p = cp
                .runtime
                .resolution
                .active
                .first()
                .unwrap()
                .progress
                .get("p")
                .unwrap();
            let uid = physical_copy(&cp, p);
            let pos = g
                .player(g.active)
                .resolving
                .iter()
                .position(|p| p.uid == uid)
                .unwrap();
            let side = g.active;
            return super::replay_play(g, side, pos);
        }
        kind @ ("live" | "action-end" | "mandate" | "damage" | "place" | "gain") => {
            let staged = instructions::resume(g, seed, position, record);
            g = response::resume(staged.trusted_game().clone(), &cp, seed, kind);
        }
        "aside" | "over" | "toll" => {
            g = installation::event(g, &cp, seed, record["early"].as_str().unwrap())
        }
        "reserve" => {
            installation::reserve(&mut g, &cp);
            return instructions::resume(g, seed, position, record);
        }
        "heap" => {
            let staged = instructions::resume(g, seed, position, record);
            g = installation::heap(staged.trusted_game().clone(), &cp, seed);
        }
        "run-over" => {
            instructions::restore_run(&mut g, seed, &record["route"], &[], lookup);
            g = installation::replacement(g, &cp, seed);
        }
        "stage" => return instructions::resume(g, seed, position, record),
        other => panic!("unknown early recovery step {other}"),
    };
    let mut game = ManualMatch::opened(g);
    game.set_window_policy(trace7_live::manual::WindowPolicy {
        manual: [false; 2],
        start_smart: None,
        encounter_smart: serde_json::from_value(record["encounterSmart"].clone()).unwrap(),
        review_programs: false,
        always_review_programs: false,
    });
    let manual = cp.root.get("manualFunding").unwrap();
    game.set_manual_funding(["corp", "runner"].map(|s| manual.get(s).unwrap().as_bool().unwrap()));
    game.set_smart(true, [true; 2]);
    game
}

#[test]
fn turns_resume_explicit_passes_action_end_reactions_and_puzzle_expiry() {
    super::verify_group(include_str!("early-windows.json"), 8);
}

#[test]
fn costs_and_host_choices_keep_the_original_copy_and_do_not_charge_twice() {
    super::verify_group(include_str!("early-payments.json"), 8);
}

#[test]
fn resumed_plays_keep_committed_draws_types_and_discard_order() {
    super::verify_group(include_str!("early-operations.json"), 10);
}

#[test]
fn interrupted_trash_preserves_the_caller_through_search_and_damage() {
    super::verify_group(include_str!("early-reactions.json"), 11);
}

#[test]
fn rez_steal_and_trash_costs_finish_the_correct_run() {
    super::verify_group(include_str!("early-routes.json"), 4);
}

#[test]
fn suspended_search_and_install_costs_commit_once_for_each_branch() {
    super::verify_group(include_str!("early-commitments.json"), 7);
}

#[test]
fn encounter_interruptions_keep_the_paid_action_and_remaining_targets() {
    super::verify_group(include_str!("early-encounters.json"), 9);
}

#[test]
fn resumed_runs_finish_approaches_and_access_the_selected_copy() {
    super::verify_group(include_str!("early-breaches.json"), 5);
}

pub(super) fn settle(child: &mut ManualMatch, fork: &Value, choice: Action) {
    if let Some(rows) = fork["earlySettle"].get("broken") {
        routes::verify_pick(child, rows, &fork["earlySettle"]);
        return;
    }

    // The selected copy gets its recurring balance at installation, before
    // the sponsor's damage. Neither effect requires an ordering decision.
    assert_eq!(fork["earlySettle"], "installed");
    let game = child.trusted_game();
    let Action::Runner(trace7_rules::runner::Choice::Pick(uid)) = choice else {
        panic!("expected the selected grip copy")
    };
    use trace7_rules::{CounterKind, DamageType, Occurrence};
    assert!(game.runner_pending.is_none());
    assert!(child.menu(Corp).is_empty());
    let events = &game.activity().events;
    let installed = events
        .iter()
        .find(|entry| matches!(entry.fact, Occurrence::Installed { card, .. } if card.uid == uid))
        .expect("selected copy was installed");
    let mut effects = events.iter().filter(|entry| {
        matches!(entry.fact, Occurrence::Counter { card, kind: CounterKind::Credits, .. } if card.uid == uid)
            || matches!(entry.fact, Occurrence::Damage { .. })
    });
    let loaded = effects.next().expect("recurring credit");
    assert!(loaded.initializes_balance_on(installed));
    assert!(matches!(
        loaded.fact,
        Occurrence::Counter {
            delta: 1,
            remaining: 1,
            ..
        }
    ));
    let sponsor = effects.next().expect("sponsored install damage");
    assert_eq!(
        sponsor.origin.cause.source().unwrap().uid,
        game.runner.identity.uid
    );
    assert!(matches!(
        sponsor.fact,
        Occurrence::Damage {
            kind: DamageType::Meat,
            amount: 1,
            ..
        }
    ));
    assert!(effects.next().is_none());
}
