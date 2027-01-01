//! Restore the corresponding printed instruction and only the caller tasks
//! that had not completed at the time of the frozen prompt.
use super::super::instructions;
use super::{
    Action, Checkpoint, Corp, CorpEffect, Effect, Game, ManualMatch, Orders, Phase, Position,
    Runner, Task, Value, json, physical_copy, runner_prompt,
};
use trace7_rules::{Event, Uid, cards::Selection, run::Window};

pub(super) fn restore(
    mut g: Game,
    seed: &str,
    pos: &Position,
    record: &Value,
    cp: &Checkpoint<'_>,
    source: Uid,
) -> ManualMatch {
    let tag = record["second"].as_str().unwrap();
    match tag {
        "opening" => {
            g = instructions::pending(
                g,
                seed,
                vec![Task::OpeningDeck(Runner), Task::OpeningHand(Corp)],
            );
            g.phase = Phase::Mulligan;
            g.side = Corp;
            assert!(g.corp.deck.iter().any(|p| p.uid == source));
            g.ask(
                Corp,
                Corp,
                source,
                Effect::Corp(CorpEffect::Orders(Orders::ChooseReverse)),
            )
            .unwrap();
        }
        "marked" => {
            let site = record["route"]["run"][0].as_str().unwrap();
            g.chosen_servers.push((source, site.to_owned()));
            return instructions::resume(g, seed, pos, record);
        }
        "prior-run" => {
            assert_eq!(
                cp.root
                    .get("flags")
                    .unwrap()
                    .get("lastRuns")
                    .unwrap()
                    .as_i64(),
                Some(1)
            );
            g.last_runner.attempted = true;
            return instructions::resume(g, seed, pos, record);
        }
        "off-run" => {
            let mut copy = record.clone();
            copy.as_object_mut().unwrap().remove("route");
            return instructions::resume(g, seed, pos, &copy);
        }
        "revealed" => {
            let cards = cp
                .runtime
                .resolution
                .selection
                .get("remaining")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|n| physical_copy(cp, n))
                .collect::<Vec<_>>();
            assert!(
                cards
                    .iter()
                    .copied()
                    .eq(g.runner.deck.iter().take(cards.len()).map(|p| p.uid))
            );
            g = instructions::pending(
                g,
                seed,
                vec![Task::FinishPlay {
                    owner: Runner,
                    source,
                    remove_after: None,
                }],
            );
            g.phase = Phase::Action;
            g.side = g.active;
            let offer = json!({"RevealedStack":{"remaining":cards,"source":source,"fee":1}});
            runner_prompt(&mut g, serde_json::from_value(offer).unwrap());
        }
        "additional" => {
            let active = instructions::resume(g, seed, pos, record);
            g = active.trusted_game().clone();
            let r = g.run.as_mut().unwrap();
            r.breach.total = 1;
            let mut state = json!(r);
            state["remaining"] = json!(1);
            instructions::open_breach(&mut state);
            *r = serde_json::from_value(state).unwrap();
        }
        "pass-toll" => {
            let id = g.piece(source).unwrap().id;
            super::windows::restore(&mut g, seed, cp, source, id, &record["route"]);
            g.phase = Phase::Run;
            g.trigger(source, Event::PassedIceHere).unwrap();
            // Yield priority inside the encounter to resolve the printed
            // instruction. Ending a turn response would open the same
            // toll in the action phase, with no run decision to return to.
            g.side = Corp;
            g.passed = false;
            g.apply(Action::Continue).unwrap();
            assert_eq!((g.phase, g.side), (Phase::Run, Runner));
            g.passed = false;
        }
        "grip-steal" => {
            let id = g.piece(source).unwrap().id;
            super::windows::restore(&mut g, seed, cp, source, id, &record["route"]);
            let r = g.run.as_mut().unwrap();
            r.phase = Window::Access;
            r.breach.access = Some(source);
            g = instructions::pending(g, seed, vec![Task::CompleteSteal(source)]);
            g.phase = Phase::Action;
            g.side = g.active;
            g.ask(
                Runner,
                Corp,
                source,
                Effect::Corp(CorpEffect::SelectCards(Selection::PayTrash)),
            )
            .unwrap();
        }
        _ => unreachable!(),
    }
    g.generation = 0;
    ManualMatch::opened(g)
}
