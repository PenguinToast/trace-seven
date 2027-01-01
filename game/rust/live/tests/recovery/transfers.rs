//! Frozen decisions that move a hidden collection across zones or split it into piles.
use super::{Aliases, Game, ManualMatch, Phase, Value, continuations::physical_copy, instructions};
use trace7_archive::Position;
use trace7_live::Checkpoint;
use trace7_rules::{
    Effect,
    Side::{Corp, Runner},
    Uid,
    cards::{
        CorpEffect,
        selection::{RunInstruction, RunnerPile},
    },
    effects::Task,
};

#[path = "transfers/interrupted.rs"]
mod interrupted;

pub(super) fn resume(
    mut g: Game,
    seed: &str,
    pos: &Position,
    record: &Value,
    _aliases: &Aliases,
) -> ManualMatch {
    if record["transfers"] == "interrupted" {
        return interrupted::resume(g, seed, pos, record);
    }
    let archive = Checkpoint::load(pos).unwrap();
    let selection = &archive.runtime.resolution.selection;
    let source = physical_copy(&archive, selection.get("p").unwrap());
    let picked = selection.get("picked").unwrap().as_array().unwrap();
    g.selected = picked.iter().map(|p| physical_copy(&archive, p)).collect();
    if let Some(route) = record.get("route") {
        let uid = |key: &str| {
            archive
                .runtime
                .pieces
                .iter()
                .position(|p| p.uid == key)
                .unwrap() as Uid
        };
        instructions::restore_run(&mut g, seed, route, &[], uid);
        g.phase = Phase::Run;
        g.side = Runner;
        let run = g.run.as_mut().unwrap();
        assert_eq!(run.source, Some(source));
        run.successful = true;
    }
    match record["index"].as_u64().unwrap() {
        1117 => {
            g.phase = Phase::Mulligan;
            g.side = Corp;
            g.hosted.extend(
                g.runner
                    .resolving
                    .extract_if(.., |p| p.host == Some(source)),
            );
            assert_eq!(g.selected.len(), 1);
            assert_eq!(g.hosted.len(), 6);
            g = instructions::pending(g, seed, vec![Task::OpeningHand(Runner)]);
            g.ask(
                Runner,
                Runner,
                source,
                Effect::RunnerPile(RunnerPile::ShuffleHeld(2)),
            )
            .unwrap();
        }
        1138 => {
            // The breach replacement has been accepted. Complete that
            // breach once, after the chosen direct accesses settle.
            g.run.as_mut().unwrap().breach.replaced = true;
            let finish_breach = Task::finish_breach(&g).unwrap();
            g = instructions::pending(
                g,
                seed,
                vec![
                    Task::FinishPlay {
                        owner: Runner,
                        source,
                        remove_after: None,
                    },
                    finish_breach,
                ],
            );
            g.ask(
                Corp,
                Runner,
                source,
                Effect::RunInstruction(RunInstruction::DivideHand),
            )
            .unwrap();
        }
        1439 => {
            let count = selection.get("n").unwrap().as_i64().unwrap();
            g.ask(
                Runner,
                Runner,
                source,
                Effect::RunInstruction(RunInstruction::PickFromHeap(count as usize)),
            )
            .unwrap();
        }
        1498 => {
            g = instructions::pending(g, seed, vec![Task::CompleteSteal(source)]);
            g.ask(
                Runner,
                Corp,
                source,
                Effect::Corp(CorpEffect::ShuffleInstalledForSteal(2)),
            )
            .unwrap();
        }
        i => panic!("unknown transfer decision {i}"),
    }
    ManualMatch::opened(g)
}
#[test]
fn recover_partial_opening_piles_heap_replacements_and_shuffle_costs() {
    super::verify_group(include_str!("archives-effects.json"), 4);
}

// Prior to ordered piles it was legal to leave either pile empty. Keep
// every original branch receipt. Future moves offer only nonempty piles.
pub(super) fn retired(g: Game, seed: &str, pos: &Position, record: &Value, aliases: &Aliases) {
    use super::{branch, material, orders, reload, verify_answer};
    let i = record["index"].as_u64().unwrap() as usize;
    let sample = &super::FIXTURES[i];
    let answers = &super::CASES[i]["expected"]["answers"];
    assert_eq!(record["paths"].as_array().unwrap().len(), 2);
    for (n, path) in record["paths"].as_array().unwrap().iter().enumerate() {
        let steps = path.as_array().unwrap();
        assert_eq!(steps.len(), answers[n].as_array().unwrap().len());
        for (j, step) in steps.iter().enumerate() {
            assert_eq!(step["token"], sample["paths"][n][j]);
            assert_eq!(step["receipt"], answers[n][j]);
        }
    }
    let saved = Checkpoint::load(pos).unwrap();
    let names = saved
        .runtime
        .pieces
        .iter()
        .map(|p| p.uid.to_owned())
        .collect::<Vec<_>>();
    let table = resume(g, seed, pos, record, aliases);
    let key = format!("play-{i}");
    let (cold, parent) = reload(&table, seed, &key, 0, None);
    let old = record["actions"].as_array().unwrap();
    assert_eq!(old.len(), 8);
    assert_eq!(old[7]["mode"], "decline");
    assert_eq!(cold.menu(Corp).len(), 7);
    assert!(
        cold.menu(Corp)
            .iter()
            .all(|a| matches!(a, trace7_rules::Action::Select(_)))
    );
    let mut invalid = cold.clone();
    assert!(invalid.apply(Corp, invalid.revision(), 7).is_err());
    let paths = record["ordered"].as_array().unwrap();
    assert_eq!(paths.len(), 3);
    for path in paths {
        let mut game = cold.clone();
        let mut parent = parent.clone();
        assert_eq!(path["actions"].as_array().unwrap().as_slice(), &old[..7]);
        let mut options = orders(&game, aliases, &path["actions"]);
        for (j, step) in path["steps"].as_array().unwrap().iter().enumerate() {
            let before = material(game.trusted_game());
            let child = branch(game, &options, step);
            let (restored, frame) = reload(&child, seed, &key, j as u32 + 1, Some(&parent));
            options = verify_answer(
                &restored,
                child.trusted_game(),
                &before,
                step,
                &names,
                false,
            );
            if j == 5 {
                assert!(restored.menu(Corp).is_empty());
                assert_eq!(restored.trusted_game().side, Runner);
            }
            parent = frame;
            game = restored;
        }
        assert_eq!(game.trusted_game().phase, Phase::Action);
    }
}

#[test]
fn keep_each_access_replacement_run_source_and_discard_prompt_across_reloads() {
    super::verify_group(include_str!("transfer-runs.json"), 4);
}

pub(super) fn settle(child: &mut ManualMatch, fork: &Value) {
    use trace7_rules::{
        Action,
        priority::{self, Decision, Mode},
        runner::Choice,
    };
    match fork["transferSettle"].as_str().unwrap() {
        "install" => {
            // Complete the archived install before the independent draw prompt.
            let [
                Action::Runner(Choice::Order(a)),
                Action::Runner(Choice::Order(b)),
            ] = child.menu(Runner)
            else {
                panic!("expected simultaneous installation effects")
            };
            let g = child.trusted_game();
            let ids = [*a, *b].map(|uid| g.piece(uid).unwrap().id.name());
            let index = ids.iter().position(|id| *id == "coalescence").unwrap();
            assert_eq!(ids[1 - index], "lilypad");
            child.apply(Runner, child.revision(), index).unwrap();
        }
        "end" => {
            assert_eq!(child.trusted_game().phase, Phase::End);
        }
        "combined" => {
            assert_eq!(child.trusted_game().phase, Phase::Choice);
            child.set_priority([false; 2], false, false);
        }
        "paid" => {
            for _ in 0..4 {
                let g = child.trusted_game();
                let side = g.side;
                if side == Runner {
                    return;
                }
                match priority::policy(g, child.menu(side), Mode::Smart, false) {
                    Decision::Pass(i) => child.apply_automatic(side, child.revision(), i).unwrap(),
                    _ => panic!("unexpected Corp offer"),
                }
            }
            panic!("runner window never opened");
        }
        _ => panic!("unknown held window"),
    }
}
