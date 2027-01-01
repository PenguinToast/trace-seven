//! Restore the already-paid inner instruction. Replaying the entire
//! source ability here would repeat a draw, payment or earlier selection.
use super::{Aliases, Game, ManualMatch, Value, continuations::physical_copy};
use serde_json::json;
use trace7_archive::Position;
use trace7_live::Checkpoint;
use trace7_rules::effects::Task;
use trace7_rules::{
    Action, Effect, Phase,
    Side::{Corp, Runner},
    cards::Orders,
    cards::{CorpEffect, Selection, selection::RunnerPile},
    run,
    runner::{self, Pending},
};

#[path = "second/migrations.rs"]
mod migrations;
#[path = "second/reboot.rs"]
mod reboot;
#[path = "second/windows.rs"]
mod windows;
pub(super) use migrations::migrate;

fn runner_prompt(g: &mut Game, pending: Pending) {
    let mut saved = json!(g.runner_state);
    assert!(saved["return_to"].is_null());
    saved["return_to"] = json!([g.phase, g.side]);
    g.runner_state = serde_json::from_value(saved).unwrap();
    assert!(g.runner_pending.replace(pending).is_none());
    g.side = Runner;
    g.phase = Phase::Runner;
}

pub(super) fn resume(
    mut g: Game,
    seed: &str,
    pos: &Position,
    record: &Value,
    _aliases: &Aliases,
) -> ManualMatch {
    let cp = Checkpoint::load(pos).unwrap();
    let selection = &cp.runtime.resolution.selection;
    let uid = |object| physical_copy(&cp, object);
    let source = selection.get("p").map(uid).unwrap_or_else(|| {
        cp.runtime
            .pieces
            .iter()
            .position(|p| p.uid == record["source"].as_str().unwrap())
            .unwrap() as u32
    });
    let tag = record["second"].as_str().unwrap();
    if matches!(
        tag,
        "opening"
            | "marked"
            | "prior-run"
            | "off-run"
            | "revealed"
            | "additional"
            | "pass-toll"
            | "grip-steal"
    ) {
        return reboot::restore(g, seed, pos, record, &cp, source);
    }
    if matches!(
        tag,
        "trash-program" | "choose-first" | "choose-target" | "pay-or-access" | "split"
    ) {
        return windows::row(g, pos, tag, &cp);
    }
    if tag == "prepared" {
        g.generation = 0;
        return ManualMatch::opened(g);
    }
    let id = trace7_rules::id(cp.runtime.pieces.iter().nth(source as usize).unwrap().id).unwrap();
    let lookup =
        |id: &str| cp.runtime.pieces.iter().position(|p| p.uid == id).unwrap() as trace7_rules::Uid;
    if matches!(tag, "follow-up" | "archives-access") {
        return windows::breach(g, seed, pos, record, source, &cp);
    }
    if let Some(route) = record.get("route") {
        windows::restore(&mut g, seed, &cp, source, id, route);
    }
    if tag == "intercept" {
        g.effects(Corp, source, &[Effect::ContinueApproach])
            .unwrap();
        windows::trigger(&mut g, source, trace7_rules::Event::ServerReached);
        g.generation = 0;
        return ManualMatch::opened(g);
    }
    if matches!(tag, "hurt" | "extra-rows") {
        g.phase = Phase::Response;
        g.passed = true;
        g.trigger(
            source,
            if tag == "hurt" {
                trace7_rules::Event::Installed
            } else {
                trace7_rules::Event::Subroutine
            },
        )
        .unwrap();
        g.apply(Action::Continue).unwrap();
        g.generation = 0;
        return ManualMatch::opened(g);
    }
    if tag == "adjacent" {
        let ice = g.run.as_ref().unwrap().ice.unwrap();
        g.phase = Phase::Run;
        g.side = Runner;
        runner_prompt(&mut g, Pending::SwapAdjacent { source, ice });
        return ManualMatch::opened(g);
    }
    if tag == "heap" {
        let mut state = json!(g.runner_state);
        let cards = selection
            .get("targets")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(uid)
            .collect::<Vec<_>>();
        assert!(
            cards
                .iter()
                .all(|u| g.runner.discard.iter().any(|p| p.uid == *u))
        );
        // The archived target was a grip loss whose trash already happened.
        state["heap_targets"] = cards
            .iter()
            .map(|uid| json!({"uid": uid, "from": "Hand"}))
            .collect();
        g.runner_state = serde_json::from_value(state).unwrap();
        g.phase = Phase::Action;
        g.side = g.active;
        g.ask(
            Corp,
            Corp,
            source,
            Effect::Corp(CorpEffect::ReplaceHeapTrash),
        )
        .unwrap();
        return ManualMatch::opened(g);
    }
    if matches!(tag, "new-ice" | "used-program") {
        return windows::at_end(g, seed, source, record, lookup);
    }
    if tag == "stored" {
        g.hosted
            .extend(g.runner.resolving.extract_if(.., |c| c.host.is_some()));
    }
    if tag == "guard" {
        let card = uid(selection.get("protectedCard").unwrap());
        let p = json!({"Protection":{"source":source,"cost":"Grip","step":{"TrashFromGrip":card},"resume":[Phase::Action,Runner],
           "batch":{"actor":Corp,"targets":[card,source],"skipped":[]}}});
        g.phase = Phase::Runner;
        g.side = Runner;
        g.runner_pending = Some(serde_json::from_value(p).unwrap());
        return ManualMatch::opened(g);
    }
    // The very same physical payment can buy a boost or a break.
    if tag == "virus" {
        g.phase = Phase::Run;
        g.side = Runner;
        let breaking = selection.get("breaking").unwrap().as_bool().unwrap();
        let ability = Action::Ability {
            uid: source,
            index: if breaking { 0 } else { 1 },
        };
        assert!(g.actions().contains(&ability), "{:?}", g.actions());
        g.apply(ability).unwrap();
        g.generation = 0;
        return ManualMatch::opened(g);
    }
    if tag == "spend" {
        let card = uid(selection.get("t").unwrap());
        let count = selection.get("n").unwrap().as_i64().unwrap();
        let p = json!({"SpendVirus":{"source":source,"count":count,"pool":"Installed","then":{"TrashAccess":card}}});
        g.phase = Phase::Action;
        g.side = g.active;
        runner_prompt(&mut g, serde_json::from_value(p).unwrap());
        return ManualMatch::opened(g);
    }
    if matches!(tag, "site" | "waive") {
        let target = uid(selection.get("t").unwrap());
        let instruction = if tag == "site" {
            Orders::DestinationFor {
                source,
                except_root: None,
            }
        } else {
            Orders::OfferRez
        };
        g.phase = Phase::Action;
        g.side = g.active;
        g.ask(
            Corp,
            Corp,
            target,
            Effect::Corp(CorpEffect::Orders(instruction)),
        )
        .unwrap();
        return ManualMatch::opened(g);
    }
    if matches!(tag, "pile" | "boost" | "extra" | "host") {
        let pending = match tag {
            "host" => Pending::MoveHost {
                source,
                program: source,
                optional: false,
                price: Some(2),
            },
            "pile" => Pending::Temporary {
                source,
                prompt: runner::ProgramPrompt::ChoosePile,
            },
            "boost" => Pending::BoostBreaker {
                source,
                unpaid_power: 2,
                amount: 3,
                allow_ai: false,
            },
            "extra" => Pending::CentralAccess {
                source,
                amount: 1,
                unpaid_power: 2,
            },
            _ => unreachable!(),
        };
        g.phase = Phase::Action;
        g.side = g.active;
        runner_prompt(&mut g, pending);
        return ManualMatch::opened(g);
    }
    if tag == "route" {
        if let Some(target) = record["boost"].as_str() {
            let mut saved = json!(g.runner_state);
            saved["next_boost"] = json!([source, lookup(target), 2]);
            g.runner_state = serde_json::from_value(saved).unwrap();
        }
        g.phase = Phase::Action;
        g.side = g.active;
        runner::choose_run(&mut g, source, trace7_rules::cards::Run::ANY).unwrap();
        return ManualMatch::opened(g);
    }

    if tag == "pump" || tag == "break" {
        g.phase = Phase::Run;
        g.side = Runner;
        let pump = tag == "pump";
        let terms = g.manual_interface(source, pump).unwrap();
        let action = Action::Encounter(if pump {
            run::Choice::Pump {
                uid: source,
                cost: g.interface_fee(terms, true),
                amount: terms.amount.into(),
            }
        } else {
            run::Choice::Interface(source)
        });
        assert!(
            g.actions().contains(&action),
            "{action:?} {:?}",
            g.actions()
        );
        g.apply(action).unwrap();
        g.generation = 0;
        return ManualMatch::opened(g);
    }
    if tag == "jack" || tag == "stack" {
        let mut r = json!(g.run.as_ref().unwrap());
        r["stack_exit"] = json!([source]);
        g.run = Some(serde_json::from_value(r).unwrap());
    }
    if tag == "ordered-rd" {
        let remaining = selection.get("remaining").unwrap().as_array().unwrap();
        assert!(
            remaining
                .iter()
                .zip(&g.corp.deck)
                .all(|(n, p)| uid(n) == p.uid)
        );
        g.generation = 0;
        return ManualMatch::opened(g);
    }
    if tag == "trash-rd" {
        let mut prefix = Vec::new();
        for n in selection.get("remaining").unwrap().as_array().unwrap() {
            prefix.push(uid(n))
        }
        let trash = selection
            .get("trash")
            .map(|r| r.as_array().unwrap())
            .unwrap_or_default();
        let count = prefix.len() + trash.len();
        let mut whole = prefix.clone();
        whole.extend(trash.iter().map(uid));
        assert_eq!(count, 6);
        assert!(
            whole
                .iter()
                .all(|u| g.corp.deck[..count].iter().any(|p| p.uid == *u))
        );
        g.side = g.active;
        g.phase = Phase::Action;
        g.ask(
            Corp,
            Corp,
            source,
            Effect::Corp(CorpEffect::Batch(
                trace7_rules::cards::orders::Batch::PartitionRd(count as u8),
            )),
        )
        .unwrap();
        if !trash.is_empty() {
            for p in trash {
                g.apply(Action::Select(uid(p))).unwrap();
            }
            g.apply(Action::Answer(false)).unwrap();
            assert!(g.corp.deck.iter().zip(prefix).all(|(p, u)| p.uid == u));
        }
        g.generation = 0;
        return ManualMatch::opened(g);
    }

    let owner = id.card().side;
    if let Some(name) = record["owner"]
        .as_str()
        .unwrap()
        .split('/')
        .next()
        .filter(|n| !n.is_empty())
    {
        assert_eq!(id.name(), name);
    }
    if matches!(tag, "host-agenda" | "prize" | "protect" | "hq") {
        let target = record["target"].as_str().map(lookup);
        let r = g.run.as_mut().unwrap();
        r.phase = if tag == "hq" {
            run::Window::SelectAccess
        } else {
            run::Window::Access
        };
        r.breach.total = record["total"].as_u64().unwrap_or(1) as usize;
        r.breach.index = usize::from(target.is_some());
        r.breach.access = target;
        let mut image = json!(r);
        super::instructions::open_breach(&mut image);
        image["remaining"] = json!(r.breach.total - r.breach.index);
        if tag == "hq" {
            image["hq_selector"] = json!(source)
        }
        if r.server == "hq"
            && let Some(u) = target
        {
            image["active_breach"]["seen_hq"] = json!([u]);
        }
        *r = serde_json::from_value(image).unwrap();
    }
    if tag == "prize" {
        windows::trigger(&mut g, source, trace7_rules::Event::PredictionMatched);
        g.generation = 0;
        return ManualMatch::opened(g);
    }
    if tag == "host-agenda" {
        let args = &record["gain"];
        let trigger: trace7_rules::Event = serde_json::from_value(args["trigger"].clone()).unwrap();
        let from = lookup(args["source"].as_str().unwrap());
        let to = args["subject"].as_str().map(lookup);
        let effect = super::instructions::Body::Trigger(trigger).effects(&g, from, to);
        assert_eq!(effect.len(), 1);
        g = super::instructions::pending(
            g,
            seed,
            vec![Task::Apply {
                owner: Runner,
                source: from,
                subject: to,
                event: Some(trigger),
                sibling: None,
                effect: effect[0],
            }],
        );
    }
    if tag == "protect" || tag == "shuffle-root" {
        assert_eq!(g.run.as_ref().unwrap().source, Some(source));
        g = super::instructions::pending(
            g,
            seed,
            vec![
                Task::FinishPlay {
                    owner,
                    source,
                    remove_after: None,
                },
                Task::AwaitRun(source),
            ],
        );
    }
    if matches!(tag, "advances" | "passed" | "amount" | "derez") {
        let task = Task::FinishPlay {
            owner,
            source,
            remove_after: None,
        };
        g = super::instructions::pending(g, seed, vec![task]);
    }
    let choice = |q| Effect::Corp(CorpEffect::SelectCards(q));
    let pile = Effect::RunnerPile;
    let copies = |name| selection.get(name).unwrap().as_array().unwrap();
    // The redirect happened during the end-of-encounter trigger. Do not
    // generate the same trigger again when this jack-out ends the run.
    if tag == "derez-exit" {
        let mut r = json!(g.run.as_ref().unwrap());
        r["phase"] = json!(run::Window::LeaveEncounter);
        r["redirecting"] = json!("Approach");
        g.run = Some(serde_json::from_value(r).unwrap());
        assert!(g.piece(source).unwrap().rezzed, "source {source} {id:?}");
        g = super::instructions::pending(
            g,
            seed,
            vec![Task::Apply {
                owner: Corp,
                source,
                subject: None,
                event: None,
                sibling: None,
                effect: Effect::DerezSelf,
            }],
        );
    }
    let order = |o| Effect::Corp(CorpEffect::Orders(o));
    let (side, effect) = match tag {
        "protect" => {
            let target = uid(selection.get("t").unwrap());
            let cost = g.piece(target).unwrap().id.card().cost.unwrap();
            (
                Corp,
                Effect::RunInstruction(trace7_rules::cards::selection::RunInstruction::Protect {
                    target,
                    cost,
                }),
            )
        }
        "host-agenda" => (
            Runner,
            Effect::OfferAgendaHost {
                target: uid(selection.get("t").unwrap()),
            },
        ),
        "hq" => (Corp, Effect::Corp(CorpEffect::ChooseHqAccess)),
        "approach-ice" => (
            Runner,
            Effect::OnPass {
                ice: g.run.as_ref().unwrap().ice.unwrap(),
                offer: trace7_rules::cards::selection::Passing::TrashToReapproach,
            },
        ),
        "bottom-hq" => (Corp, choice(Selection::BottomHq)),
        "shuffle-root" => (
            Runner,
            Effect::ReplaceBreach(trace7_rules::cards::selection::Instead::ShuffleRoot),
        ),
        "exit" | "derez-exit" => (Runner, Effect::OfferJackOut { named: false }),
        "shuffle" => (Runner, order(Orders::ShuffleGripOrEnd)),
        "stack-archives" => (
            Corp,
            Effect::Corp(CorpEffect::BottomFromArchives {
                count: 1,
                optional: false,
            }),
        ),
        "place" => (
            Corp,
            order(Orders::PlaceOn {
                count: 3,
                target: trace7_rules::cards::orders::Placement::Installed,
            }),
        ),
        "damage-end" => (Runner, order(Orders::DamageOrEnd(2))),
        "amount" => (
            Corp,
            Effect::Corp(CorpEffect::Orders(
                trace7_rules::cards::Orders::ChooseAmount,
            )),
        ),
        "derez" => (
            Runner,
            Effect::RunInstruction(trace7_rules::cards::selection::RunInstruction::DerezUpTo(
                record["amount"].as_i64().unwrap().try_into().unwrap(),
            )),
        ),
        "passed" => (Runner, pile(RunnerPile::TrashPassedIce)),
        "subtype" => (
            Runner,
            Effect::OfferRunSubtype(uid(selection.get("t").unwrap())),
        ),
        "jack" => (Runner, Effect::OfferJackOut { named: false }),
        "stack" => (
            Runner,
            Effect::Corp(CorpEffect::Orders(
                trace7_rules::cards::Orders::ReturnForExit,
            )),
        ),
        "instead" => (
            Runner,
            Effect::OfferReplacement(
                trace7_rules::definition(id)
                    .unwrap()
                    .alternative_breach
                    .unwrap(),
            ),
        ),
        "advances" => {
            let x = record["amount"].as_i64().unwrap().try_into().unwrap();
            (
                Corp,
                Effect::Corp(CorpEffect::AdvanceTimes {
                    target: None,
                    count: x,
                }),
            )
        }
        "arrange" => {
            let saved = selection
                .get("cards")
                .or_else(|| selection.get("remaining"))
                .unwrap()
                .as_array()
                .unwrap();
            assert!(
                saved
                    .iter()
                    .zip(&g.runner.deck)
                    .all(|(n, p)| uid(n) == p.uid)
            );
            (Runner, Effect::OrderStack(saved.len().try_into().unwrap()))
        }
        "cancel" => (
            Corp,
            Effect::Forfeit(trace7_rules::cards::Forfeit::Optional(Corp)),
        ),
        "pair" => {
            let [first, second] = copies("cards") else {
                panic!("expected Heap pair")
            };
            (
                Corp,
                pile(RunnerPile::RemoveFromPair([uid(first), uid(second)])),
            )
        }
        "stored" => (Runner, pile(RunnerPile::TakeHeld)),
        "bottom" => {
            assert_eq!(
                Some(uid(selection.get("t").unwrap())),
                g.runner.deck.first().map(|p| p.uid)
            );
            (Runner, Effect::OfferBottomStack)
        }
        "discount" => (
            Corp,
            choice(Selection::ChooseRez(
                selection
                    .get("n")
                    .unwrap()
                    .as_i64()
                    .unwrap()
                    .try_into()
                    .unwrap(),
            )),
        ),
        "transfer" => {
            let advanced = record["secondMigrate"]["advancements"]
                .as_i64()
                .unwrap()
                .try_into()
                .unwrap();
            (
                Corp,
                choice(Selection::PreserveAdvancement {
                    counters: advanced,
                    target: selection.get("t").map(uid),
                }),
            )
        }
        tag => panic!("unsupported continuation {tag}"),
    };
    if g.run.is_some()
        && matches!(
            tag,
            "instead" | "pair" | "damage-end" | "host-agenda" | "hq" | "protect"
        )
    {
        g.phase = Phase::Run;
        g.side = Runner;
    } else {
        g.phase = Phase::Action;
        g.side = g.active;
    }
    g.ask(side, owner, source, effect).unwrap();
    g.generation = 0;
    ManualMatch::opened(g)
}

// Check the saved continuation in addition to the common pile, balance,
// knowledge, and action validations. An isolated case can end at a run
// boundary, before the broader encounter traversal resumes.
pub(super) fn verify(g: &Game, names: &[String], fork: &Value) -> bool {
    match fork["second"].as_str().unwrap() {
        "reverse" => {
            let id = |field: &str| trace7_rules::id(fork[field].as_str().unwrap()).unwrap();
            let (front, back) = (id("front"), id("back"));
            assert!(g.corp.hand.iter().any(|p| p.id == front));
            assert_eq!(g.named_cards, [(g.corp.identity.uid, back)]);
            assert_eq!(
                trace7_rules::corp_extra::orders::reverse::chosen(g, front),
                Some(back)
            );
            let hidden = super::view::recorded(g, Runner);
            assert!(!hidden.to_string().contains(back.name()));
            false
        }
        "run-subtype" => {
            let source = g
                .rig
                .iter()
                .find(|p| names[p.uid as usize] == fork["source"])
                .unwrap();
            assert_eq!(source.used == Some(g.serial), fork["used"]);
            let run = g.run.as_ref().expect("encounter in progress");
            assert_eq!(run.phase, run::Window::EncounterIce);
            let ice = g.piece(run.ice.unwrap()).unwrap();
            assert_eq!(names[ice.uid as usize], fork["ice"]);
            let granted = g
                .secondary_subtypes()
                .into_iter()
                .filter(|name| !ice.id.card().has_subtype(name) && g.ice_has_type(ice, name))
                .collect::<Vec<_>>();
            assert_eq!(json!(granted), fork["granted"]);
            false
        }
        "direct" => {
            assert!(g.run.as_ref().unwrap().is_interruption());
            false
        }
        "nested" => {
            let r = g.run.as_ref().unwrap();
            assert!(r.is_interruption());
            let v = json!(r);
            let outer = &v["suspended"];
            assert_eq!(outer["server"], fork["parent"][0]);
            assert_eq!(outer["position"], fork["parent"][1]);
            assert_eq!(outer["credits"], fork["parent"][2]);
            false
        }
        "jackpot" => {
            let p = g.prompt.as_ref().expect("score reaction");
            assert_eq!(g.piece(p.source).unwrap().id.name(), "jackpot");
            use trace7_rules::runner::Choice::Amount;
            assert_eq!(
                g.actions(),
                vec![
                    Action::Runner(Amount(0)),
                    Action::Runner(Amount(1)),
                    Action::Answer(false)
                ]
            );
            true
        }
        "interface" => {
            let r = g.run.as_ref().unwrap();
            assert_eq!(g.phase, Phase::Run);
            assert_eq!(r.phase, run::Window::EncounterIce);
            assert!(r.subs.iter().all(|s| !s.fired));
            assert_eq!(
                fork["broken"],
                json!(r.subs.iter().map(|s| s.broken).collect::<Vec<_>>())
            );
            if let Some(expected) = fork.get("strength") {
                let uid = names
                    .iter()
                    .position(|name| name == &expected["source"])
                    .unwrap() as u32;
                assert_eq!(run::strength(g, uid).unwrap(), expected["value"]);
            }
            true
        }
        "end-window" => {
            assert_eq!(
                g.run.as_ref().unwrap().phase == run::Window::RunEnd,
                fork["ended"]
            );
            fork.get("next").is_none()
        }
        "directives" => {
            assert_eq!(g.phase, Phase::Action);
            let mut probe = super::instructions::pending(
                g.clone(),
                fork["seed"].as_str().unwrap(),
                vec![Task::OpenFirstTurn],
            );
            probe.phase = Phase::Response;
            probe.passed = true;
            probe.apply(Action::Continue).unwrap();
            assert_eq!(super::material(&probe)["rig"], fork["staged"]);
            true
        }
        "displaced" => {
            let r = g.run.as_ref().unwrap();
            assert_eq!(g.phase, Phase::Run);
            assert_eq!(r.phase, trace7_rules::run::Window::Displaced);
            true
        }
        tag => panic!("unsupported saved outcome {tag}"),
    }
}

#[test]
fn breakers_and_counter_spending_retain_their_physical_targets() {
    super::verify_group(include_str!("second-interfaces.json"), 15);
}

#[test]
fn printed_borrowed_and_granted_rows_resume_without_repeating_costs() {
    super::verify_group(include_str!("second-rows.json"), 18);
}

#[test]
fn breach_replacements_and_access_observers_keep_targets_and_followups() {
    super::verify_group(include_str!("second-access.json"), 13);
}

#[test]
fn run_choices_retain_their_source_server_and_end_window() {
    super::verify_group(include_str!("second-routes.json"), 13);
}

#[test]
fn hosted_installs_and_trashed_card_choices_resume_from_committed_costs() {
    super::verify_group(include_str!("second-rig.json"), 14);
}

#[test]
fn arranging_revealing_and_recycling_keep_the_actual_pile_order() {
    super::verify_group(include_str!("second-piles.json"), 12);
}

#[test]
fn scores_forfeits_advancement_and_additional_costs_survive_restart() {
    super::verify_group(include_str!("second-corp.json"), 14);
}

#[test]
fn reboot_decisions_preserve_physical_order_and_nested_effects() {
    super::verify_group(include_str!("second-reboot.json"), 12);
}
