//! Preserve the reason for an access and the paid window that resumes after it.
use super::*;
use serde_json::json;
use trace7_rules::run::{Choice, Window};
use trace7_rules::runner::Pending;
pub(super) fn resume(mut g: Game, seed: &str, pos: &Position, record: &Value) -> ManualMatch {
    let cp = Checkpoint::load(pos).unwrap();
    let selection = &cp.runtime.resolution.selection;
    let pick = |field: &str| physical_copy(&cp, selection.get(field).unwrap());
    let uid = |key: &str| cp.runtime.pieces.iter().position(|p| p.uid == key).unwrap() as Uid;
    let route = &record["route"];
    if !route.is_null() {
        let rows = if let Some(key) = route["ice"].as_str() {
            let id = g.piece(uid(key)).unwrap().id;
            vec![instructions::Address::Printed(id.name(), 1)]
        } else {
            vec![]
        };
        instructions::restore_run(&mut g, seed, route, &rows, uid);
        g.phase = Phase::Run;
        g.side = Runner;
    }
    match record["index"].as_u64().unwrap() {
        335 => {
            let source = pick("p");
            // Only the card just discarded is eligible, even in a larger heap.
            let candidates = record["actions"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|a| a["card"].as_str().map(&uid))
                .collect::<Vec<_>>();
            assert_eq!(candidates.len(), 1);
            assert!(g.runner.discard.iter().any(|p| p.uid == candidates[0]));
            g.side = Runner;
            g.phase = Phase::Runner;
            g.runner_pending = Some(Pending::HeapBatch {
                source,
                candidates,
                discarded: true,
                kind: None,
            });
            let mut state = json!(g.runner_state);
            state["return_to"] = json!([Phase::End, Runner]);
            g.passed = false;
            g.runner_state = serde_json::from_value(state).unwrap();
        }
        1140 => {
            // The initial payment has already been taken and two direct
            // accesses are owed. Do not charge the runner again on restore.
            let count = u16::try_from(selection.get("n").unwrap().as_i64().unwrap()).unwrap();
            let r = g.run.as_mut().unwrap();
            assert_eq!(r.server, "rd");
            assert_eq!(r.source, Some(pick("p")));
            assert!(r.successful);
            r.phase = Window::SelectAccess;
            r.focus = r.source;
            r.breach.replaced = true;
            r.breach.direct_accesses = Some(count);
            r.breach.total = usize::from(count);
            let mut image = json!(r);
            image["remaining"] = json!(count);
            image["choices"] = json!([Choice::Central]);
            *r = serde_json::from_value(image).unwrap();
        }
        1147 => {
            let source = pick("p");
            let ice = pick("t");
            assert_eq!(g.run.as_ref().unwrap().ice, Some(ice));
            g = instructions::pending(
                g,
                seed,
                vec![Task::FinishPlay {
                    owner: Runner,
                    source,
                    remove_after: None,
                }],
            );
            g.ask(
                Runner,
                Runner,
                source,
                Effect::RunInstruction(RunInstruction::OfferPassedIce(ice)),
            )
            .unwrap();
        }
        1148 => {
            // HQ is the first nested breach. Return to Archives after R&D,
            // then finish the original run and discard its event.
            let source = g.run.as_ref().unwrap().source.unwrap();
            let hq = pick("p");
            let parent = g.run.take().unwrap();
            assert_eq!(parent.server, "archives");
            instructions::direct_access(&mut g, hq, "hand");
            let mut image = json!(g.run.as_ref().unwrap());
            image["suspended"] = json!(parent);
            image["interrupted"]["phase"] = json!(Phase::Run);
            image["interrupted"]["side"] = json!(Runner);
            image["interrupted"]["during_run"] = json!(true);
            image["interrupted"]["pending"] = json!(3);
            g.run = Some(serde_json::from_value(image).unwrap());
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
                    Task::Apply {
                        owner: Runner,
                        source,
                        subject: None,
                        event: Some(trace7_rules::Event::AfterAttackedBreach),
                        sibling: None,
                        effect: Effect::AdditionalBreach(trace7_rules::cards::Central::Rd),
                    },
                ],
            );
        }
        _ => panic!("unrecognized transfer frame"),
    }
    g.manual_windows = [true; 2];
    ManualMatch::opened(g)
}
