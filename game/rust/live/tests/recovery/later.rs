//! Real match forks where the selected instruction interrupts another
//! paid or triggered effect. Restore the suspended parent before answering.
use super::{Action, Aliases, Game, ManualMatch, Phase, Value, instructions, json};
use trace7_archive::Position;
use trace7_live::Checkpoint;
use trace7_rules::{
    Effect,
    Side::{Corp, Runner},
    Uid,
    cards::behavior::Damage,
    effects::Task,
    run::Window,
    runner::Pending,
};

#[path = "later/encounter.rs"]
mod encounter;
#[path = "later/payment.rs"]
mod payment;

pub(super) use payment::{reserved, retired, settle};

/// Restore the suspended caller below its reaction and above the card's
/// play cleanup. The recorded payment or tag has already happened.
pub(super) fn run_parent(g: &mut Game, source: Uid, parent: &Value) -> Option<Task> {
    match parent["kind"].as_str()? {
        "replace" => {
            let run = g.run.as_mut().unwrap();
            assert_eq!(run.phase, Window::Success);
            assert_eq!(run.source, Some(source));
            run.breach.replaced = true;
            Some(Task::finish_breach(g).unwrap())
        }
        "finish" => {
            let run = g.run.as_mut().unwrap();
            assert_eq!(run.phase, Window::EncounterIce);
            assert_eq!(run.subs.iter().filter(|row| row.fired).count(), 1);
            let ice = run.ice.unwrap();
            // The first row caused this reaction. Let the firing window
            // evaluate the remaining rows after the pending answer.
            run.phase = Window::Fire;
            Some(Task::subroutine_resolved(g, ice).unwrap())
        }
        _ => None,
    }
}

pub(super) fn resume(
    mut g: Game,
    seed: &str,
    pos: &Position,
    record: &Value,
    _aliases: &Aliases,
) -> ManualMatch {
    let archive = Checkpoint::load(pos).unwrap();
    let lookup = |name: &str| {
        archive
            .runtime
            .pieces
            .iter()
            .position(|p| p.uid == name)
            .unwrap() as Uid
    };
    let parent = &record["later"];
    let kind = parent["kind"].as_str().unwrap();
    let source = || lookup(parent["source"].as_str().unwrap());
    if let Some(copies) = parent["recent"].as_array() {
        let batch = copies
            .iter()
            .map(|x| lookup(x.as_str().unwrap()))
            .collect::<Vec<_>>();
        let mut state = json!(g.runner_state);
        state["first_trash"] = json!([g.serial, batch]);
        g.runner_state = serde_json::from_value(state).unwrap();
    }
    if let Some(named) = parent.get("named") {
        let uid = lookup(named[0].as_str().unwrap());
        let id = trace7_rules::id(named[1].as_str().unwrap()).unwrap();
        g.named_cards.push((uid, id));
    }
    if let Some(format) = parent["format"].as_str() {
        let original = archive.root.get("publicFormat").unwrap().as_str().unwrap();
        assert_eq!(original.strip_prefix("mixed:"), Some(format));
        g.formats[1] = format.into();
        let registered = g.formats.clone();
        g.bind(seed, registered.each_ref().map(String::as_str))
            .unwrap();
    }
    if record.get("stage").is_some() {
        g = instructions::resume(g, seed, pos, record)
            .trusted_game()
            .clone();
    } else if let Some(route) = record.get("route") {
        encounter::restore(&mut g, seed, route, &archive, lookup);
    }
    if let Some(uid) = parent["finish"].as_str().map(lookup) {
        let finish = Task::FinishPlay {
            owner: Runner,
            source: uid,
            remove_after: None,
        };
        g = instructions::pending(g, seed, vec![finish]);
    }
    match kind {
        "ice" => encounter::resolve_row(&mut g, parent, lookup),
        "after-hit" => {
            let r = g.run.as_mut().unwrap();
            assert!(r.subs.iter().any(|s| s.fired));
            r.phase = Window::LeaveIce;
            r.focus = r.ice;
        }
        "reached" => {
            let r = g.run.as_mut().unwrap();
            if let Some(approached) = parent.get("approached") {
                let mut state = json!(r);
                state["approached_ice"] = approached.clone();
                *r = serde_json::from_value(state).unwrap();
            }
            r.approached_servers.push(r.server.clone());
            g.effects(
                Corp,
                lookup(record["stage"]["source"].as_str().unwrap()),
                &[Effect::ContinueApproach],
            )
            .unwrap();
        }
        "stealth" => {
            let uid = lookup(parent["source"].as_str().unwrap());
            let mut run = json!(g.run.as_ref().unwrap());
            run["phase"] = json!("AccessCost");
            run["focus"] = json!(uid);
            run["stealth"] = parent["cost"].clone();
            g.run = Some(serde_json::from_value(run).unwrap());
        }
        "audit" => {
            g.phase = Phase::Response;
            g.side = Runner;
            g.passed = true;
            g = instructions::pending(g, seed, vec![Task::EndTurn]);
            g.apply(Action::Continue).unwrap();
        }
        "quota" | "access" | "consumed" => {
            let mut saved = json!(g.run.as_ref().unwrap());
            instructions::open_breach(&mut saved);
            saved["remaining"] = parent["quota"].clone();
            if let Some(uid) = parent["access"].as_str().map(lookup) {
                saved["visited"] = instructions::single_visit(&archive, uid);
                saved["index"] = json!(1);
                saved["actual_accesses"] = json!(1);
                if kind == "access" {
                    saved["access"] = json!(uid);
                    saved["phase"] = json!("Access");
                }
            }
            g.run = Some(serde_json::from_value(saved).unwrap());
        }
        "resource" => {
            g.phase = Phase::Response;
            g.side = Corp;
            g.effects(Corp, source(), &[Effect::TrashSelf]).unwrap();
            g.ask(
                Corp,
                Corp,
                source(),
                Effect::Corp(trace7_rules::cards::CorpEffect::TrashFromHand),
            )
            .unwrap();
        }
        "deal" => {
            g.phase = Phase::Response;
            g.side = Corp;
            let id = source();
            let target = lookup(parent["target"].as_str().unwrap());
            let card = trace7_rules::definition(g.piece(id).unwrap().id).unwrap();
            g = instructions::pending(
                g,
                seed,
                vec![Task::FinishPlay {
                    owner: Corp,
                    source: id,
                    remove_after: None,
                }],
            );
            g.effects(Corp, id, card.play).unwrap();
            g.passed = true;
            g.apply(Action::Continue).unwrap();
            if g.actions().contains(&Action::Select(target)) {
                g.apply(Action::Select(target)).unwrap();
            }
            let menu = g.actions();
            let site = parent["site"].as_str().unwrap();
            let choice=menu.into_iter().find(|a|{
            matches!(a,Action::Install { uid, server:Some(s), .. } if *uid==target && s==site)
            }).unwrap();
            g.apply(choice).unwrap();
            g.manual_funding[0] = true;
            if g.actions().contains(&Action::Answer(false)) {
                g.apply(Action::Answer(false)).unwrap();
            }
        }
        "virus" => {
            let id = source();
            g.phase = Phase::Response;
            g.side = Runner;
            assert!(g.runner.hand.iter().any(|p| p.uid == id));
            let mut state = json!(g.runner_state);
            state["virus_offer_resolved"] = json!(id);
            g.runner_state = serde_json::from_value(state).unwrap();
            let offer = json!({"incoming":{"Grip":id},"amount":2,"source":id,"optional":true,"destination":"Virus","resume":[Phase::Response,Runner]});
            g.runner_pending = Some(Pending::DiscountCost(
                serde_json::from_value(offer).unwrap(),
            ));
            g.phase = Phase::Runner;
        }
        "recycle" => {
            g.runner_pending = Some(Pending::Resource(Box::new(
                trace7_rules::runner::resource::Pending {
                    source: source(),
                    question: trace7_rules::runner::resource::Question::Recover { top: false },
                },
            )));
            let mut state = json!(g.runner_state);
            state["return_to"] = json!([Phase::Run, Runner]);
            g.runner_state = serde_json::from_value(state).unwrap();
            g.phase = Phase::Runner;
            g.run.as_mut().unwrap().phase = Window::Fire;
            let grant = parent["grant"].as_str().map(lookup).unwrap();
            g.effects(Runner, grant, &[Effect::Draw(1)]).unwrap();
        }
        "siege" => {
            // Backup interrupts a steal after the agenda leaves the server.
            // The access has been consumed, but its reactions and the parent
            // breach still have to finish before the run can end.
            let r = g.run.as_mut().unwrap();
            assert_eq!(r.phase, Window::Breach);
            r.fixture_effects().stolen = true;
            let mut state = json!(r);
            instructions::open_breach(&mut state);
            state["index"] = json!(1);
            state["actual_accesses"] = json!(1);
            let card = lookup(parent["access"].as_str().unwrap());
            state["remaining"] = json!(0);
            state["visited"] = instructions::single_visit(&archive, card);
            *r = serde_json::from_value(state).unwrap();
            g.phase = Phase::Run;
            g.side = Runner;
            g.passed = false;
            let end_access = Task::EndAccess {
                uid: card,
                shared: true,
                direct_server: None,
            };
            g = instructions::pending(g, seed, vec![end_access]);
            g.damage(1, Damage::Net).unwrap();
        }
        "break" => encounter::pay_break(&mut g, parent),
        "other-root" => {
            let r = g.run.as_mut().unwrap();
            r.phase = Window::OtherRoot;
            r.focus = r.source;
        }
        "reachedAbility" => {
            g.phase = Phase::Run;
            g.side = Corp;
            let uid = source();
            let action = g
                .actions()
                .into_iter()
                .find(|a| matches!(a,Action::Ability{uid:s,..} if *s==uid))
                .unwrap_or_else(|| panic!("access {:?}", g.actions()));
            g.apply(action).unwrap();
        }
        "search" => {
            let found = lookup(parent["target"].as_str().unwrap());
            let index = g
                .runner
                .resolving
                .iter()
                .position(|p| p.uid == found)
                .unwrap();
            let found = g.runner.resolving.remove(index);
            g.runner_pending = Some(trace7_rules::runner::Pending::Searched {
                source: source(),
                found,
                reveal: None,
            });
            g.side = Runner;
            g.phase = Phase::Runner;
        }
        "advance" => {
            let target = lookup(parent["target"].as_str().unwrap());
            let uid = source();
            let pending = Task::FinishPlay {
                owner: Corp,
                source: uid,
                remove_after: trace7_rules::definition(g.piece(uid).unwrap().id)
                    .unwrap()
                    .remove_after_play,
            };
            g = instructions::pending(g, seed, vec![pending]);
            g.phase = Phase::Response;
            g.side = Corp;
            g.ask(
                Corp,
                Corp,
                uid,
                Effect::Corp(trace7_rules::cards::CorpEffect::Orders(
                    trace7_rules::cards::Orders::OfferScore(target),
                )),
            )
            .unwrap();
        }
        "toll" => {
            g.phase = Phase::Response;
            g.side = Runner;
            let site = parent["site"].as_str().unwrap();
            let from = parent["source"].as_str().map(lookup);
            let mut spec = trace7_rules::cards::Run::ANY;
            if let Some(uid) = from {
                let card = trace7_rules::definition(g.piece(uid).unwrap().id).unwrap();
                let [Effect::StartRun(rule)] = card.abilities[0].effects() else {
                    unreachable!()
                };
                spec = *rule;
            }
            trace7_rules::run::start(&mut g, site, from, spec).unwrap();
        }
        "publicity" => {
            g.phase = Phase::Response;
            g.side = g.active.other();
            g.passed = true;
            g.effects(Corp, source(), &[Effect::BadPublicity(1)])
                .unwrap();
            g.apply(Action::Continue).unwrap();
        }
        "declared" => {
            let uid = lookup(parent["source"].as_str().unwrap());
            g.phase = Phase::Run;
            g.side = Runner;
            let mut r = json!(g.run.as_ref().unwrap());
            r["redirecting"] = json!("Approach");
            g.run = Some(serde_json::from_value(r).unwrap());
            g.ask(Runner, Corp, uid, Effect::OfferJackOut { named: true })
                .unwrap();
        }
        "paired" => {
            let uid = source();
            let card = lookup(parent["access"].as_str().unwrap());
            let mut state = json!(g.runner_state);
            state["tag_attempts"] = json!(1);
            g.runner_state = serde_json::from_value(state).unwrap();
            g.runner_state
                .tag_windows
                .push(trace7_rules::runner::TagWindow {
                    offered: 1,
                    remaining: 1,
                    first_in_run: true,
                    paired_net: Some(3),
                });
            let r = g.run.as_mut().unwrap();
            r.phase = Window::Access;
            r.breach.access = Some(card);
            r.breach.index = 1;
            let mut run = json!(r);
            instructions::open_breach(&mut run);
            run["remaining"] = json!(0);
            run["visited"] = instructions::single_visit(&archive, card);
            *r = serde_json::from_value(run).unwrap();
            let played = r.source.unwrap();
            g = instructions::pending(
                g,
                seed,
                vec![
                    Task::FinishPlay {
                        source: played,
                        owner: Runner,
                        remove_after: None,
                    },
                    Task::FinishTags { notify: Some(card) },
                ],
            );
            g.ask(
                Runner,
                Runner,
                uid,
                Effect::Interrupt(trace7_rules::cards::selection::Interrupt::ChooseThreat),
            )
            .unwrap();
        }
        "after-discount" => {
            let src = source();
            let uid = lookup(parent["target"].as_str().unwrap());
            assert!(g.runner.hand.iter().any(|p| p.uid == uid));
            let offer = json!({"incoming":{"Grip":uid},"amount":2,"source":src,"optional":false,"destination":{"Event":{"basic":true,"from":"Hand"}},"resume":[Phase::Response,Runner]});
            let after =
                trace7_rules::runner::After::DiscountCost(serde_json::from_value(offer).unwrap());
            g = instructions::pending(g, seed, vec![Task::RunnerAfter(after)]);
        }
        "after-trash" => {
            let uid = source();
            let card = trace7_rules::definition(g.piece(uid).unwrap().id).unwrap();
            g.effects(Runner, uid, card.abilities[0].effects()).unwrap();
        }
        "replace" => assert!(g.run.as_ref().unwrap().breach.replaced),
        "finish" => assert_eq!(g.run.as_ref().unwrap().phase, Window::Fire),
        "opening" => {
            g = instructions::pending(g, seed, vec![Task::OpeningHand(Runner)]);
            if let Some(p) = g.prompt.as_mut() {
                p.resume = Phase::Mulligan;
            }
            if g.runner_pending.is_some() {
                let mut state = json!(g.runner_state);
                state["return_to"] = json!([Phase::Mulligan, Corp]);
                g.runner_state = serde_json::from_value(state).unwrap();
            }
        }
        "instruction" => (),
        _ => panic!("unsupported parent {kind}"),
    }
    if let Some(task) = parent.get("pending") {
        let id = lookup(task["source"].as_str().unwrap());
        let p = g.piece(id).unwrap();
        let side = p.id.card().side;
        match task["action"].as_str().unwrap() {
            "tag" => g.effects(Corp, id, &[Effect::Tag(1)]).unwrap(),
            "draw" => g.effects(side, id, &[Effect::Draw(1)]).unwrap(),
            "return" => g
                .effects(
                    side,
                    id,
                    &[Effect::Gain(
                        task["amount"].as_i64().unwrap().try_into().unwrap(),
                    )],
                )
                .unwrap(),
            "net" => g
                .effects(
                    side,
                    id,
                    &[Effect::Damage(
                        Damage::Net,
                        task["amount"].as_u64().unwrap().try_into().unwrap(),
                    )],
                )
                .unwrap(),
            "steal" => g = instructions::pending(g, seed, vec![Task::CompleteSteal(id)]),
            "power" => g
                .effects(
                    side,
                    id,
                    &[Effect::Runner(trace7_rules::cards::RunnerEffect::Power(1))],
                )
                .unwrap(),
            _ => unreachable!(),
        }
    }
    g.generation = 0;
    let mut game = ManualMatch::opened(g);
    game.set_priority([false; 2], false, false);
    if kind == "deal" {
        game.set_manual_funding([true, false]);
    }
    if kind == "stealth" {
        game.set_manual_funding([false, true]);
    }
    game.set_smart(record["movement"] == true, [true; 2]);
    game
}

/// Both audit payouts win the game. Verify the persistent campaign
/// reward as well as the common outcome and public game state.
pub(super) fn verify(g: &Game, names: &[String], fork: &Value) -> bool {
    let Some(expected) = fork.get("later") else {
        return false;
    };
    if let Some(selected) = expected["selected"].as_str() {
        let [target] = g.selected[..] else {
            panic!("expected a single reserved HQ card")
        };
        assert_eq!(names[target as usize], selected);
        let mut old = g.clone();
        let at = old.corp.hand.iter().position(|p| p.uid == target).unwrap();
        let moved = old.corp.hand.remove(at);
        old.corp.deck.insert(0, moved);
        super::same(
            &expected["sequential"],
            &super::material(&old),
            "release 183 recycle step",
        );
        return false;
    }
    if let Some(reward) = expected.get("payload") {
        assert_eq!(g.winner, Some(Runner));
        assert_eq!(json!(g.heist.as_ref().unwrap().attempt().payload), *reward);
        return true;
    }
    false
}

#[test]
fn settle_access_limits_tag_hits_and_steal_or_trash_payments() {
    super::verify_group(include_str!("later-breaches.json"), 8);
}

#[test]
fn settle_ice_rewards_and_campaign_choices_inside_the_original_turn() {
    super::verify_group(include_str!("later-reactions.json"), 10);
}

#[test]
fn resolve_granted_rows_bids_targeted_effects_and_delayed_trash() {
    super::verify_group(include_str!("later-targets.json"), 7);
}

#[test]
fn preserve_paid_tolls_prior_targets_and_commit_the_original_choices_once() {
    super::verify_group(include_str!("later-commitments.json"), 14);
}

#[test]
fn complete_a_prior_payment_even_if_a_reaction_interrupts_it() {
    super::verify_group(include_str!("later-payments.json"), 8);
}

#[test]
fn preserve_opening_candidates_paid_amounts_and_the_remaining_encounter() {
    super::verify_group(include_str!("later-windows.json"), 8);
}

#[test]
fn close_the_trashed_access_and_return_an_unpaid_event_to_its_original_grip_position() {
    super::verify_group(include_str!("later-interruptions.json"), 2);
}
