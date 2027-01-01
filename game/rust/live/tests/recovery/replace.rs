//! Reopen run decisions from their original point. The player has already
//! paid for the event or ability and the run must not start a second time.
use super::{Game, Phase, instructions::pending, json};
use serde::Deserialize;
use trace7_live::Checkpoint;
use trace7_rules::{
    Action, Effect, Event,
    Side::{Corp, Runner},
    Uid,
    cards::{Redirect, selection::Instead},
    definition,
    effects::Task,
    run::{self, Window},
};

#[derive(Deserialize, Debug)]
pub(super) enum Question {
    BeforeBreach,
    Sampled,
    Redirect,
    End {
        rd: usize,
        archived: Vec<trace7_rules::PrintId>,
    },
}

impl Question {
    pub(super) fn resume(
        &self,
        game: Game,
        seed: &str,
        mut stack: Vec<Task>,
        source: Uid,
        cp: &Checkpoint<'_>,
    ) -> Game {
        let def = definition(game.piece(source).unwrap().id).unwrap();
        let run = game.run.as_ref().expect("replacement run");
        assert_eq!(run.source, Some(source));
        match self {
            Self::BeforeBreach if !cp.runtime.resolution.active.is_empty() => {
                assert_eq!(run.phase, Window::Success);
                assert!(run.successful);
                assert!(def.run_notes.instead.is_some());
                stack.push(Task::begin_breach(&game).unwrap());
                let mut g = pending(game, seed, stack);
                g.phase = Phase::Response;
                g.passed = true;
                g.apply(Action::Continue).unwrap();
                g
            }
            Self::BeforeBreach => {
                // An isolated replacement probe has no outer breach. Leave
                // its synthetic encounter at precisely the recorded position.
                let rule = def.run_notes.instead.unwrap();
                let actor = match rule {
                    Instead::RestoreAndTrash(_) => Corp,
                    Instead::RevealAndTrash { .. } | Instead::Transfer { .. } => Runner,
                    _ => panic!("unexpected isolated instruction"),
                };
                let mut g = pending(game, seed, stack);
                g.phase = Phase::Response;
                g.ask(actor, Runner, source, Effect::ReplaceBreach(rule))
                    .unwrap();
                g
            }
            Self::Sampled => {
                let Some(Instead::PlaceHqSample(n)) = def.run_notes.instead else {
                    panic!("missing HQ sample")
                };
                let cards = cp
                    .runtime
                    .resolution
                    .selection
                    .get("list")
                    .unwrap()
                    .as_array()
                    .unwrap();
                assert_eq!(cards.len(), usize::from(n).min(game.corp.hand.len()));
                stack.push(Task::finish_breach(&game).unwrap());
                let mut g = pending(game, seed, stack);
                g.run.as_mut().unwrap().breach.replaced = true;
                for node in cards {
                    let uid = super::continuations::physical_copy(cp, node);
                    assert!(g.corp.hand.iter().any(|p| p.uid == uid));
                    assert!(!g.selected.contains(&uid));
                    g.selected.push(uid);
                }
                g.phase = Phase::Run;
                g.side = Runner;
                g.ask(
                    Runner,
                    Runner,
                    source,
                    Effect::ReplaceBreach(Instead::PlaceHq {
                        previous: None,
                        card: None,
                    }),
                )
                .unwrap();
                g
            }
            Self::Redirect => {
                assert_eq!(run.phase, Window::ApproachServer);
                let Some(Redirect::Optional {
                    choices, stealth, ..
                }) = run.redirect_rule(&game)
                else {
                    panic!("no redirect")
                };
                let mut image = json!(run);
                image["phase"] = json!(Window::Redirect);
                image["choices"] = json!(
                    choices
                        .iter()
                        .map(|opt| run::Choice::Redirect(opt.destination.target()))
                        .collect::<Vec<_>>()
                );
                image["focus"] = json!(source);
                image["stealth"] = json!(stealth);
                let mut g = pending(game, seed, stack);
                g.run = Some(serde_json::from_value(image).unwrap());
                g.phase = Phase::Run;
                g.side = Runner;
                g
            }
            Self::End { rd, archived } => {
                assert_eq!(run.phase, Window::RunEnd);
                assert!(run.successful);
                let [Effect::StartRun(spec)] = def.play else {
                    panic!("missing run event")
                };
                let mut image = json!(run);
                image["spec"] = json!(spec);
                image["rd_accessed"] = json!(rd);
                if !archived.is_empty() {
                    image["archived_copies"] = json!(archived);
                }
                let event = if spec.follow_up.is_some() {
                    json!("FollowUp")
                } else {
                    assert!(
                        def.triggers
                            .iter()
                            .any(|trigger| trigger.on == Event::OwnRunEnded)
                    );
                    json!({"Emit":Event::OwnRunEnded})
                };
                image["pending"] =
                    json!([{"binding":{"id":0,"split":false},"uid":source,"event":event}]);
                let mut g = pending(game, seed, stack);
                g.run = Some(serde_json::from_value(image).unwrap());
                g.phase = Phase::Run;
                g.side = Runner;
                run::resume(&mut g).unwrap();
                if g.phase == Phase::Run {
                    g.phase = Phase::Response;
                    g.passed = true;
                    g.apply(Action::Continue).unwrap();
                }
                g
            }
        }
    }
}
