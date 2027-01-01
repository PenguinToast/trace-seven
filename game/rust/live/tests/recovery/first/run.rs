//! Native encounter and breach state for interrupted run choices.
use super::*;

pub(super) fn restore(
    g: &mut Game,
    seed: &str,
    archive: &Checkpoint<'_>,
    spec: &Value,
    route: &Value,
) {
    let lookup = |name: &str| uid(archive, name);
    let instruction = spec["instruction"].as_str().unwrap();
    let mut route = route.clone();
    if let Some(name) = spec["grant"].as_str() {
        let donor = lookup(name);
        let print = g.piece(donor).unwrap().id;
        route["grants"] = json!([{"Other":[donor,print]}]);
    }
    let printed = archive
        .root
        .get("run")
        .unwrap()
        .get("subs")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, sub)| {
            let row = sub.get("instruction").unwrap().as_array().unwrap();
            if let Some(name) = spec["grant"]
                .as_str()
                .filter(|_| row[1].as_str() == Some("end-run"))
            {
                instructions::Address::Granted(g.piece(lookup(name)).unwrap().id)
            } else if let Some(n) = row[1].as_i64() {
                instructions::Address::Printed(row[0].as_str().unwrap(), n)
            } else {
                assert_eq!(row[1].as_str(), Some("printed"));
                assert_eq!(row[0].as_str(), Some("hive"));
                instructions::Address::Printed("hive", i as i64 + 1)
            }
        })
        .collect::<Vec<_>>();
    let printed = if instruction == "pass-host" {
        &[][..]
    } else {
        printed.as_slice()
    };
    instructions::restore_run(g, seed, &route, printed, lookup);
}

impl Question<'_> {
    pub(super) fn run(&self, g: &mut Game) {
        let Self {
            source,
            spec,
            instruction,
            archive,
            ..
        } = *self;
        let selection = &archive.runtime.resolution.selection;
        let print = g.piece(source).unwrap().id;
        match instruction {
            "subtype" => {
                g.piece_mut(source).unwrap().used = Some(g.serial);
                runner(
                    g,
                    Pending::ChooseSubtype {
                        source,
                        ice: self.pick("target"),
                    },
                )
            }
            "breaker" => {
                let mut state = json!(g.run);
                state["used_breakers"] = json!(
                    spec["breakers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|key| self.lookup(key.as_str().unwrap()))
                        .collect::<Vec<_>>()
                );
                g.run = serde_json::from_value(state).unwrap();
                self.select(g, Selection::BottomUsedBreaker);
            }
            "spend" | "pay" | "tag" => {
                let phase = if instruction == "tag" {
                    Window::Enter
                } else {
                    Window::EncounterToll
                };
                let choices = match instruction {
                    "spend" => [Choice::Spend(1), Choice::Resolve(Penalty::EndRun)],
                    "pay" => [
                        Choice::Pay(
                            selection
                                .get("n")
                                .unwrap()
                                .as_i64()
                                .unwrap()
                                .try_into()
                                .unwrap(),
                        ),
                        Choice::Resolve(if spec["trash"] == true {
                            Penalty::TrashProgram
                        } else {
                            Penalty::Tag
                        }),
                    ],
                    _ => [Choice::EndRun, Choice::AcceptTag(1)],
                };
                let mut state = json!(g.run);
                state["phase"] = json!(phase);
                state["focus"] = json!(source);
                state["choices"] = json!(choices);
                g.run = serde_json::from_value(state).unwrap();
                g.side = Runner;
                g.phase = Phase::Run;
                g.passed = false;
            }
            "combined" => {
                g.phase = Phase::Run;
                g.side = Runner;
                g.passed = false;
                runner(
                    g,
                    Pending::CombinedPump {
                        source,
                        from: source,
                        fee: 0,
                    },
                )
            }
            "variable" => {
                g.phase = Phase::Run;
                g.side = Runner;
                g.passed = false;
                assert!(trace7_rules::pay::stealth(g, source) > 0, "stealth absent");
                runner(
                    g,
                    Pending::VariablePump {
                        source,
                        from: source,
                    },
                )
            }
            "jack" => self.ask(g, Effect::OfferJackOut { named: false }),
            "copied" => self.select(g, Selection::FireIce),
            "replace" => {
                use trace7_rules::cards::selection::Instead;
                let replacement = {
                    let Some(Instead::RemoveAdvancement { limit, .. }) =
                        definition(print).unwrap().run_notes.instead
                    else {
                        panic!("missing advancement removal")
                    };
                    Instead::RemoveAdvancement {
                        limit,
                        target: Some(self.pick("t")),
                    }
                };
                g.run.as_mut().unwrap().breach.replaced = true;
                self.ask(g, Effect::ReplaceBreach(replacement));
            }
            "swap-approached" => self.select(g, Selection::SwapApproached),
            "swap" => {
                let first = g.run.as_ref().unwrap().ice.unwrap();
                runner(g, Pending::SwapPassed { source, first })
            }
            "repeat" => self.ask(
                g,
                Effect::Corp(CorpEffect::PayOrTrashForEncounter {
                    ice: self.pick("t"),
                    price: 1,
                }),
            ),
            "repeat-cost" => self.ask(
                g,
                Effect::Corp(CorpEffect::TrashForEncounter(self.pick("t"))),
            ),
            "breach" => {
                g.apply(trace7_rules::Action::Continue).unwrap();
                if spec["ordered"] == true {
                    g.apply(trace7_rules::Action::Runner(
                        trace7_rules::runner::Choice::Order(source),
                    ))
                    .unwrap()
                }
                if let Some(prompt) = &mut g.prompt {
                    prompt.resume = Phase::Run;
                    let mut state = json!(prompt);
                    state["priority"] = json!(Runner);
                    *prompt = serde_json::from_value(state).unwrap();
                } else if g.runner_pending.is_some() {
                    let mut state = json!(g.runner_state);
                    state["return_to"] = json!([Phase::Run, Runner]);
                    g.runner_state = serde_json::from_value(state).unwrap();
                }
                g.passed = false;
            }
            "copy" => self.ask(
                g,
                Effect::OnPass {
                    ice: self.pick("t"),
                    offer: trace7_rules::cards::selection::Passing::FollowCopy,
                },
            ),
            "false-echo" => self.ask(
                g,
                Effect::OnPass {
                    ice: self.pick("t"),
                    offer: trace7_rules::cards::selection::Passing::RezOrReturn,
                },
            ),
            "pass" => {
                g.trigger(self.pick("t"), trace7_rules::Event::PassedWithoutDecoder)
                    .unwrap();
                g.trigger(source, trace7_rules::Event::FirstBrokenOuterPassed)
                    .unwrap();
                g.apply(trace7_rules::Action::Continue).unwrap();
                let mut state = json!(g.runner_state);
                state["return_to"] = json!([Phase::Run, Runner]);
                g.runner_state = serde_json::from_value(state).unwrap();
                g.passed = false;
            }
            "archive" => {
                let r = g.run.as_mut().unwrap();
                r.phase = Window::Breach;
                r.breach.total = g.corp.discard.len();
                let target = self.pick("t");
                let effect = trace7_rules::cards::effects_on(
                    print,
                    trace7_rules::Event::BeforeArchivesAccess,
                    Some(target),
                    Some(g.piece(target).unwrap().id),
                )
                .next()
                .unwrap();
                self.ask(g, effect);
            }
            "fee" => {
                instructions::direct_access(g, source, "installed");
                let run = g.run.as_mut().unwrap();
                run.breach.access = None;
                run.phase = Window::RootFee {
                    uid: source,
                    price: selection
                        .get("fee")
                        .unwrap()
                        .as_i64()
                        .unwrap()
                        .try_into()
                        .unwrap(),
                };
                g.phase = Phase::Run;
                g.side = Runner;
                g.passed = false;
            }
            "bypass" => {
                let mut r = json!(g.run);
                r["phase"] = json!(Window::Bypass);
                if let Some(other) = spec["pending"].as_str() {
                    r["pending"] = json!([{
                        "uid":self.lookup(other),
                        "binding":{"id":0,"split":false},
                        "event":{"Emit":"EncounteredIce"}
                    }]);
                }
                if let Some(ice) = spec["mark"].as_str() {
                    g.runner_state
                        .marked_ice
                        .push((source, Some(self.lookup(ice))))
                }
                r["focus"] = json!(source);
                g.run = serde_json::from_value(r).unwrap();
                g.phase = Phase::Run;
                g.side = Runner;
                g.passed = false;
            }
            "replace-hq" => self.select(g, Selection::AccessReplacement(self.pick("t"))),
            "recover" => self.ask(
                g,
                Effect::Corp(CorpEffect::ToHq(
                    trace7_rules::cards::orders::Search::Recover,
                )),
            ),
            "grip-trash" => {
                let mut r = json!(g.run);
                let card = self.pick("t");
                let remaining = spec["remaining"].as_u64().unwrap();
                r["phase"] = json!(Window::GripCost);
                r["focus"] = json!(source);
                r["grip"] = json!({"count":1,"selected":[]});
                r["access"] = json!(card);
                r["remaining"] = json!(remaining);
                r["total"] = json!(remaining + 1);
                r["index"] = json!(1);
                r["visited"] = instructions::single_visit(archive, card);
                g.run = serde_json::from_value(r).unwrap();
                g.phase = Phase::Run;
                g.side = Runner;
                g.passed = false
            }
            "trash-or-end" => {
                use trace7_rules::cards::ice::{OnDecline, Trash, TrashChoice, TrashPrompt};
                let row = trace7_rules::run::live_subroutines(g, g.piece(source).unwrap())
                    .next()
                    .unwrap();
                let trace7_rules::cards::ice::Subroutine::Trash(trash) = row.instruction else {
                    panic!("expected a program trash")
                };
                assert_eq!(
                    trash,
                    Trash {
                        alternative: TrashChoice::WithTargets {
                            otherwise: OnDecline::EndRun,
                            as_cost: false,
                            allow_empty: true,
                            prompt: TrashPrompt::NameTarget,
                        },
                        ..Trash::PROGRAM
                    }
                );
                // The fixture fired a single printed row during approach.
                // Firing the ice normally would start the same row again.
                self.select(g, Selection::FireIce);
                g.apply(trace7_rules::Action::CorpChoice(
                    trace7_rules::corp_extra::orders::Choice::Subroutine(0),
                ))
                .unwrap();
            }
            "protect-break" => self.select(g, Selection::InterruptRez),
            "reveal" => {
                use trace7_rules::runner::resource::{Pending as Resource, Question};
                let n = spec["count"].as_u64().unwrap() as usize;
                runner(
                    g,
                    Pending::Resource(Box::new(Resource {
                        source,
                        question: Question::Reveal(n),
                    })),
                )
            }
            "pass-host" => {
                let sibling = self.lookup(spec["sibling"].as_str().unwrap());
                g.trigger(sibling, trace7_rules::Event::HostPassed).unwrap();
                g.trigger(source, trace7_rules::Event::HostPassed).unwrap();
                g.apply(trace7_rules::Action::Continue).unwrap()
            }
            "optional-hq" => self.ask(g, Effect::OptionalRandomHqAccess),
            "more" => {
                let mut r = json!(g.run);
                let extra = spec["extra"].as_u64().unwrap();
                r["remaining"] = json!(extra + 1);
                r["total"] = json!(extra + 1 + g.server("rd").unwrap().root.len() as u64);
                r["phase"] = json!(Window::Breach);
                g.run = serde_json::from_value(r).unwrap();
                runner(g, Pending::AccessPower { source, cost: 0 });
            }
            other => panic!("unsupported checkpoint {other}"),
        }
    }
}
