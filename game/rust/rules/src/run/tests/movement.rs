use super::roots::remote;
use super::*;
use crate::{runner::Choice as RunnerChoice, view::view};
use serde_json::json;

fn doctor(g: &mut Game, site: &str) -> (Uid, Uid) {
    let uid = if site == "hq" {
        install(g, "spin_doctor")
    } else {
        remote(g, site, &[("spin_doctor", true)])[0]
    };
    let card = g.corp.hand.pop().unwrap();
    let target = card.uid;
    g.corp.discard.push(card);
    set_smart(g, true, [true; 2]);
    (uid, target)
}

fn ability(uid: Uid) -> Action {
    Action::Ability { uid, index: 0 }
}

#[test]
fn only_real_priority_stops_point_to_the_selected_ability() {
    use crate::priority::{Mode, Opening, Pause, pause};
    let mut g = table();
    g.manual_windows = [false; 2];
    let (uid, _) = doctor(&mut g, "hq");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    assert!(view(&g, Runner, &g.actions()).get("pause").is_none());
    pass(&mut g, Window::ApproachServer);
    if g.side == Runner {
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.side, Corp);
    let menu = g.actions();
    let index = menu.iter().position(|a| *a == ability(uid)).unwrap();
    assert_eq!(
        pause(&g, &menu, Opening::Policy(Mode::Able)),
        Some(Pause::Able)
    );
    let board = view(&g, Corp, &menu);
    assert_eq!(board["pause"]["reason"], "ability");
    assert!(board["pause"]["key"].is_string());
    assert_eq!(board["pause"]["key"], board["actions"][index]["key"]);
    assert!(view(&g, Runner, &menu).get("pause").is_none());
}

fn batty_during_movement(g: &mut Game, print: &str, choice: Action) -> Uid {
    set_smart(g, true, [true; 2]);
    let inner = install(g, print);
    install(g, "tithe");
    let batty = install(g, "marcus_batty");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(g, Window::Movement);
    g.apply(choice).unwrap();
    g.apply(ability(batty)).unwrap();
    g.apply(Action::Bid(1)).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Select(inner)).unwrap();
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Subroutine(0),
    ))
    .unwrap();
    inner
}

#[test]
fn batty_firing_an_inner_row_preserves_the_interrupted_movement_choice() {
    for (choice, name) in [
        (Continue, "continue"),
        (Encounter(Choice::JackOut), "jack-out"),
    ] {
        let mut g = table();
        let lunch = install(&mut g, "no_free_lunch");
        let inner = batty_during_movement(&mut g, "bandwidth", choice);
        for mut branch in [restore(&g), g] {
            branch.apply(Continue).unwrap();
            assert_eq!(branch.runner.tags, 1);
            assert_eq!(branch.side, Runner);
            assert_eq!(active(&branch).unwrap().phase, Window::Movement);
            let interrupted = json!({"state":"interrupted","choice":name,"id":"marcus_batty"});
            assert_eq!(view(&branch, Runner, &[])["movementChoice"], interrupted);
            assert!(view(&branch, Corp, &[]).get("movementChoice").is_none());
            assert!(branch.actions().contains(&Action::Ability {
                uid: lunch,
                index: 1
            }));
            assert!(branch.actions().contains(&Encounter(Choice::JackOut)));
            // The Runner still owns the decision and can reverse either answer.
            if name == "continue" {
                branch.apply(Encounter(Choice::JackOut)).unwrap();
                assert!(branch.run.is_none());
            } else {
                branch.apply(Continue).unwrap();
                let run = active(&branch).unwrap();
                assert_eq!(
                    (run.phase, run.position, run.passed),
                    (Window::Inward, 1, 1)
                );
                branch.apply(Continue).unwrap();
                branch.apply(Continue).unwrap();
                let run = active(&branch).unwrap();
                assert_eq!(
                    (run.phase, run.ice, run.passed),
                    (Window::ApproachIce, Some(inner), 1)
                );
            }
            assert!(branch.movement_choice(Runner).is_none());
        }
    }
}

#[test]
fn a_saved_separate_firing_keeps_the_original_movement_private_until_it_returns() {
    let mut g = table();
    g.begin_recording();
    let inner = batty_during_movement(&mut g, "hunter", Encounter(Choice::JackOut));
    assert_eq!(g.prompt.unwrap().source, inner);
    for seat in [Corp, Runner] {
        assert!(view(&g, seat, &[]).get("movementChoice").is_none());
    }
    // Old saves used these flat caller fields and omitted the lost intent.
    let mut legacy = g.clone();
    current(&mut legacy).unwrap().moving = None;
    let frame = serde_json::to_value(active(&legacy).unwrap()).unwrap();
    let row = &frame["external"][0];
    assert_eq!(row["phase"], json!(Window::Movement));
    assert!(row.get("priority").is_none());
    for (mut branch, interrupted) in [(restore(&g), true), (restore(&legacy), false)] {
        branch.apply(Action::Bid(0)).unwrap();
        branch.apply(Action::Bid(0)).unwrap();
        assert_eq!(branch.runner.tags, 1);
        assert_eq!(branch.side, Corp);
        assert_eq!(active(&branch).unwrap().phase, Window::Movement);
        assert_eq!(
            matches!(
                branch.movement_choice(Runner),
                Some(MovementChoice::Interrupted { .. })
            ),
            interrupted
        );
        assert!(branch.movement_choice(Corp).is_none());
        branch.apply(Continue).unwrap();
        assert_eq!(branch.side, Runner);
        assert!(branch.actions().contains(&Encounter(Choice::JackOut)));
    }
}

#[test]
fn a_redirect_during_a_separate_firing_cancels_movement_even_on_the_same_server() {
    let mut g = table();
    let inner = batty_during_movement(&mut g, "cell_portal", Encounter(Choice::JackOut));
    assert_eq!(g.prompt.unwrap().source, inner);
    for mut branch in [restore(&g), g] {
        branch.apply(Action::Answer(false)).unwrap();
        assert!(!branch.piece(inner).unwrap().rezzed);
        assert!(active(&branch).unwrap().moving.is_none());
        pass(&mut branch, Window::ApproachIce);
        let run = active(&branch).unwrap();
        assert_eq!(run.ice, Some(branch.server("hq").unwrap().ice[1].uid));
        assert_eq!(run.passed, 1);
    }
}

#[test]
fn moving_the_passed_ice_cancels_the_old_movement_but_moving_an_inner_ice_does_not() {
    use crate::corp_extra::orders::Choice::{MoveTo, Subroutine};
    let mut g = table();
    set_smart(&mut g, true, [true; 2]);
    let inner = install(&mut g, "bullfrog");
    let outer = install(&mut g, "bullfrog");
    let batty = install(&mut g, "marcus_batty");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    g.apply(ability(batty)).unwrap();
    g.apply(Action::Bid(1)).unwrap();
    g.apply(Action::Bid(0)).unwrap();
    for moved in [inner, outer] {
        let mut branch = restore(&g);
        branch.apply(Action::Select(moved)).unwrap();
        branch.apply(Action::CorpChoice(Subroutine(0))).unwrap();
        branch.apply(Action::Bid(1)).unwrap();
        branch.apply(Action::Bid(0)).unwrap();
        let mut branch = restore(&branch);
        branch
            .apply(Action::CorpChoice(MoveTo("rd".into())))
            .unwrap();
        let run = active(&branch).unwrap();
        assert_eq!(run.server, if moved == outer { "rd" } else { "hq" });
        assert_eq!(run.ice, Some(outer));
        assert_eq!(
            (run.phase, run.passed, run.ice_ahead(&branch)),
            (Window::Movement, 1, 0)
        );
        assert_eq!(
            matches!(run.moving, Some(MovementChoice::Interrupted { .. })),
            moved == inner
        );
        assert!(branch.movement_choice(Corp).is_none());
    }
}

#[test]
fn a_forced_encounter_returns_to_movement_only_if_the_run_survives() {
    let mut g = table();
    set_smart(&mut g, true, [true; 2]);
    let wall = install(&mut g, "ice_wall");
    let raven = install(&mut g, "data_raven");
    g.piece_mut(raven).unwrap().power = 1;
    let outer = install(&mut g, "tithe");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    g.apply(ability(raven)).unwrap();
    // Isolate the nested window after the Corp has interrupted movement.
    encounter_ice(&mut g, wall).unwrap();
    g.settle().unwrap();
    for seat in [Corp, Runner] {
        assert!(g.movement_choice(seat).is_none());
    }
    let mut ended = restore(&g);
    ended.apply(Continue).unwrap();
    ended.apply(Continue).unwrap();
    assert!(ended.run.is_none());
    assert!(ended.movement_choice(Runner).is_none());

    g.derez(wall).unwrap();
    g.settle().unwrap();
    let mut stayed = restore(&g);
    pass(&mut stayed, Window::Movement);
    let run = active(&stayed).unwrap();
    assert_eq!(
        (run.ice, run.passed, run.ice_ahead(&stayed)),
        (Some(outer), 1, 2)
    );
    assert!(matches!(
        stayed.movement_choice(Runner),
        Some(MovementChoice::Interrupted { .. })
    ));
    assert!(stayed.movement_choice(Corp).is_none());
}

#[test]
fn a_fresh_paid_stop_and_an_interrupted_movement_keep_distinct_consent() {
    use crate::priority::{Mode, Opening, Pause, pause};
    let mut g = table();
    configure(&mut g, [false; 2]);
    let lunch = install(&mut g, "no_free_lunch");
    let remove = Action::Ability {
        uid: lunch,
        index: 1,
    };
    let smc = install(&mut g, "self_modifying_code");
    let raven = install(&mut g, "data_raven");
    g.piece_mut(raven).unwrap().power = 1;
    g.runner.deck[0].id = id("leech").unwrap();
    let leech = g.runner.deck[0].uid;
    // A held Runner passes separately. The same tag then gives the Runner
    // ordinary paid priority before either movement answer is committed.
    let mut ordinary = g.clone();
    set_smart(&mut ordinary, false, [true; 2]);
    for state in [&mut g, &mut ordinary] {
        state.apply(Action::Run("rd".into())).unwrap();
        pass(state, Window::Movement);
    }
    assert_eq!(ordinary.legal_actions(), g.legal_actions());
    assert!(!combined_movement(&ordinary));
    assert_eq!(
        pause(&ordinary, &ordinary.actions(), Opening::Held),
        Some(Pause::Held)
    );
    set_smart(&mut ordinary, true, [true; 2]);
    assert!(!combined_movement(&ordinary));
    ordinary.apply(Continue).unwrap();
    ordinary.apply(ability(raven)).unwrap();
    ordinary.apply(Continue).unwrap();
    let mut ordinary = restore(&ordinary);
    let menu = ordinary.actions();
    assert_eq!(menu, ordinary.legal_actions());
    let at = menu.iter().position(|a| a == &remove).unwrap();
    assert_eq!(
        pause(&ordinary, &menu, Opening::Policy(Mode::Smart)),
        Some(Pause::Ability(at))
    );
    assert!(ordinary.movement_choice(Runner).is_none());
    assert!(ordinary.apply(Encounter(Choice::JackOut)).is_err());
    // The same useful paid option must not split an existing combined
    // movement. A suspended Runner ability returns to that offer too.
    g.apply(Encounter(Choice::JackOut)).unwrap();
    g.apply(ability(raven)).unwrap();
    for held in [false, true] {
        let mut g = restore(&g);
        set_smart(&mut g, !held, [true; 2]);
        g.apply(Continue).unwrap();
        let mut g = restore(&g);
        assert_eq!(ordinary.legal_actions(), g.legal_actions());
        assert!(matches!(
            g.movement_choice(Runner),
            Some(MovementChoice::Interrupted { .. })
        ));
        assert_eq!(combined_movement(&g), !held);
        assert!(g.actions().contains(&remove));
        set_smart(&mut g, true, [true; 2]);
        g.apply(ability(smc)).unwrap();
        let mut g = restore(&g);
        assert!(g.movement_choice(Runner).is_none());
        g.apply(Action::Runner(RunnerChoice::Pick(leech))).unwrap();
        let g = restore(&g);
        assert!(matches!(
            g.movement_choice(Runner),
            Some(MovementChoice::Open)
        ));
        assert!(g.movement_choice(Corp).is_none());
        assert!(g.actions().contains(&remove));
        assert!(g.actions().contains(&Encounter(Choice::JackOut)));
        assert!(!g.legal_actions().contains(&Encounter(Choice::JackOut)));
    }
    ordinary.apply(Continue).unwrap();
    assert_eq!(ordinary.actions(), [Continue, Encounter(Choice::JackOut)]);
}

#[test]
fn movement_promotes_a_boost_only_in_the_combined_display() {
    let mut paid = table();
    let uid = install(&mut paid, "unity");
    let mut combined = paid.clone();
    configure(&mut paid, [true; 2]);
    configure(&mut combined, [false; 2]);
    for g in [&mut paid, &mut combined] {
        g.apply(Action::Run("hq".into())).unwrap();
        pass(g, Window::Movement);
    }
    let quote = |g: &Game, combined: bool| {
        let legal = g.legal_actions();
        let at = legal
            .iter()
            .position(
                |a| matches!(a, Encounter(Choice::Pump { uid: source, .. }) if *source == uid),
            )
            .unwrap();
        let action = &legal[at];
        assert_eq!(combined_movement(g), combined);
        assert!(g.action_terms(action).secondary);
        assert!(g.observe(Runner, &legal).unwrap().offers[at].secondary);
        assert_eq!(
            crate::view::action(g, action)["secondary"] == true,
            !combined
        );
        serde_json::to_vec(&g.offer_terms(action)).unwrap()
    };
    assert_eq!(quote(&paid, false), quote(&restore(&combined), true));
}

#[test]
fn a_combined_movement_answer_has_the_same_cost_and_effects_as_explicit_passes() {
    for answer in [Continue, Encounter(Choice::JackOut)] {
        let mut explicit = table();
        configure(&mut explicit, [true; 2]);
        explicit.begin_recording();
        let mut smart = explicit.clone();
        configure(&mut smart, [false; 2]);
        for g in [&mut explicit, &mut smart] {
            g.apply(Action::Run("hq".into())).unwrap();
            pass(g, Window::Movement);
        }
        assert_eq!(smart.legal_actions(), explicit.legal_actions());
        assert!(!smart.legal_actions().contains(&Encounter(Choice::JackOut)));
        assert!(smart.actions().contains(&Encounter(Choice::JackOut)));
        assert!(!explicit.actions().contains(&Encounter(Choice::JackOut)));
        assert!(explicit.apply(Encounter(Choice::JackOut)).is_err());
        smart.apply(answer.clone()).unwrap();
        explicit.apply(Continue).unwrap();
        assert_eq!(smart.side, Corp);
        assert_eq!(smart.legal_actions(), explicit.legal_actions());
        smart.apply(Continue).unwrap();
        explicit.apply(Continue).unwrap();
        assert_eq!(active(&explicit).unwrap().phase, Window::JackOut);
        explicit.apply(answer).unwrap();
        assert_eq!(smart.runner.credits, explicit.runner.credits);
        assert_eq!(smart.corp.credits, explicit.corp.credits);
        assert_eq!(
            smart.run.as_ref().map(|r| r.phase),
            explicit.run.as_ref().map(|r| r.phase)
        );
        let facts = |game: &Game| {
            game.activity()
                .events
                .iter()
                .map(|entry| entry.fact.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(facts(&smart), facts(&explicit));
    }
}

#[test]
fn combined_choice_is_private_and_interruption_is_known_before_targets() {
    for (choice, name) in [
        (Continue, "continue"),
        (Encounter(Choice::JackOut), "jack-out"),
    ] {
        let mut g = table();
        let (source, target) = doctor(&mut g, "hq");
        g.apply(Action::Run("rd".into())).unwrap();
        pass(&mut g, Window::Movement);
        assert_eq!(
            view(&g, Runner, &[])["movementChoice"],
            json!({"state":"open"})
        );
        g.apply(choice).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.side, Corp);
        assert_eq!(
            view(&g, Runner, &[])["movementChoice"],
            json!({"state":"queued","choice":name})
        );
        assert!(view(&g, Corp, &[]).get("movementChoice").is_none());

        let mut commit = g.clone();
        let barrier = commit.disclosure();
        commit.apply(Continue).unwrap();
        assert!(!commit.reversible_since(barrier));
        assert!(commit.movement_choice(Runner).is_none());
        assert_eq!(commit.run.is_none(), name == "jack-out");

        g.apply(ability(source)).unwrap();
        let mut g = restore(&g);
        let interrupted = json!({"state":"interrupted","choice":name,"id":"spin_doctor"});
        assert_eq!(view(&g, Runner, &[])["movementChoice"], interrupted);
        assert!(view(&g, Corp, &[]).get("movementChoice").is_none());
        g.apply(Action::Select(target)).unwrap();
        assert_eq!(g.side, Corp);
        g.apply(Continue).unwrap();
        assert_eq!(view(&g, Runner, &[])["movementChoice"], interrupted);
        g.apply(Continue).unwrap();
        assert_eq!(active(&g).unwrap().phase, Window::ApproachServer);
        assert!(g.movement_choice(Runner).is_none());
    }
}

#[test]
fn scoring_the_last_ice_preserves_the_first_smart_movement_offer() {
    use crate::priority::{Decision, Mode, policy};

    let mut g = table();
    let ice = remote(&mut g, "remote1", &[("meridian", true)])[0];
    set_smart(&mut g, true, [true; 2]);
    g.apply(Action::Run("remote1".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.scored[0].uid, ice);
    assert!(g.server("remote1").is_none());
    assert!(active(&g).unwrap().passed_ice.is_empty());
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
    let menu = g.actions();
    assert_eq!(menu, [Continue, Encounter(Choice::JackOut)]);
    assert_eq!(policy(&g, &menu, Mode::Smart, true), Decision::Stop);
    let board = view(&g, Runner, &menu);
    assert_eq!(
        board["actions"][0]["labelMessage"],
        json!({"key":"Approach {0}","args":{"0":{"key":"Server {n}","args":{"n":"1"}}}})
    );
    assert!(board.get("movementChoice").is_none());
    for choice in menu {
        let mut next = restore(&g);
        next.apply(choice).unwrap();
        assert_eq!(next.side, Corp);
        assert_eq!(next.window(), Some("movement"));
        assert!(next.movement_choice(Runner).is_none());
        next.apply(Continue).unwrap();
        assert!(next.run.is_none());
        assert!(next.successful.is_empty());
    }
}

#[test]
fn losing_the_last_root_cancels_either_choice_but_not_the_paid_window() {
    for choice in [Continue, Encounter(Choice::JackOut)] {
        let mut g = table();
        let (source, target) = doctor(&mut g, "remote1");
        let smc = install(&mut g, "self_modifying_code");
        g.runner.deck[0].id = id("leech").unwrap();
        let leech = g.runner.deck[0].uid;
        let final_window = |mut game: Game| {
            assert!(game.server("remote1").is_none());
            assert!(view(&game, Runner, &[]).get("movementChoice").is_none());
            game.apply(Action::Select(target)).unwrap();
            game.apply(Continue).unwrap();
            assert_eq!(game.side, Runner);
            let v = view(&game, Runner, &game.actions());
            assert_eq!(v["window"], "movement");
            assert!(v.get("movementChoice").is_none());
            let options = v["actions"].as_array().unwrap();
            assert!(options.iter().any(|a| a["card"] == game.uid(smc)));
            assert!(!options.iter().any(|a| a["kind"] == "jack-out"));
            assert!(game.preview_approach(&Continue).is_none());
            assert!(active(&game).unwrap().approached_servers.is_empty());
            game
        };
        let interrupt = |mut g: Game, bad_pub| {
            g.runner.credits = 0;
            g.bad_pub = bad_pub;
            g.apply(Action::Run("remote1".into())).unwrap();
            pass(&mut g, Window::Movement);
            g.apply(choice.clone()).unwrap();
            g.apply(ability(source)).unwrap();
            g
        };
        let interrupted = interrupt(g.clone(), 2);
        for current in [restore(&interrupted), interrupted] {
            let mut game = final_window(current);
            game.begin_recording();
            game.apply(Continue).unwrap();
            assert!(game.run.is_none());
            assert!(game.successful.is_empty());
            assert!(game.activity().events.iter().any(|e| matches!(
                &e.fact, crate::Occurrence::RunEnded {successful: false,
                stopped: Some((server, RunStop::Rule)), ..} if server=="remote1"
            )));
        }

        // Taking a paid action cancels the previous pass. Both the search
        // and the installation can still use credits from this run.
        let mut spend = restore(&final_window(interrupt(g, 3)));
        spend.apply(ability(smc)).unwrap();
        let mut spend = restore(&spend);
        spend
            .apply(Action::Runner(RunnerChoice::Pick(leech)))
            .unwrap();
        assert!(spend.rig.iter().any(|p| p.uid == leech));
        assert_eq!(active(&spend).unwrap().credits, 0);
        assert_eq!(spend.window(), Some("movement"));
        assert!(!spend.actions().contains(&Encounter(Choice::JackOut)));
        spend.apply(Continue).unwrap();
        assert_eq!(spend.side, Corp);
        assert_eq!(spend.window(), Some("movement"));
        spend.apply(Continue).unwrap();
        assert!(spend.run.is_none());
        assert!(spend.successful.is_empty());
    }
}

#[test]
fn vanished_remote_allows_spending_run_credits_and_is_not_an_unsuccessful_run() {
    ruling!(
        [872, 1096],
        "Spin Doctor leaves time for SMC and a vanished server costs Hannah no tag"
    );
    for event in [true, false] {
        let mut g = table();
        let (source, target) = doctor(&mut g, "remote1");
        let smc = install(&mut g, "self_modifying_code");
        g.begin_recording();
        g.runner.deck[0].id = id("leech").unwrap();
        let leech = g.runner.deck[0].uid;
        if event {
            g.runner.credits = 1;
            g.runner.hand[0].id = id("overclock").unwrap();
            let uid = g.runner.hand[0].uid;
            g.apply(Action::Play { uid, cost: 1 }).unwrap();
        } else {
            let uid = install(&mut g, "hannah_wheels_pilintra");
            g.apply(ability(uid)).unwrap();
        }
        if g.run.is_none() {
            g.apply(Action::Runner(RunnerChoice::Run("remote1".into())))
                .unwrap();
        }
        assert_eq!(g.window(), Some("initiation"));
        g.apply(Continue).unwrap();
        g.apply(ability(source)).unwrap();
        g.apply(Action::Select(target)).unwrap();
        g.apply(Continue).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.window(), Some("initiation"));
        if event {
            assert_eq!(crate::pay::ability(&g, smc), 5);
            assert!(crate::priority::smart_stop(
                &g,
                Runner,
                "initiation",
                &g.actions()
            ));
            g.apply(ability(smc)).unwrap();
            let mut next = restore(&g);
            next.apply(Action::Runner(RunnerChoice::Pick(leech)))
                .unwrap();
            assert!(next.rig.iter().any(|p| p.uid == leech));
            assert_eq!(next.runner.credits, 0);
            g = next;
        }
        let started = g.run.as_ref().unwrap().started.unwrap();
        g.begin_recording();
        for _ in 0..2 {
            if g.run.is_none() {
                break;
            }
            g.apply(Continue).unwrap();
        }
        assert!(g.run.is_none());
        assert!(g.corp.removed.iter().any(|p| p.uid == source));
        let ended = g
            .activity()
            .events
            .iter()
            .find(|event| event.fact.outcome_of_run())
            .unwrap();
        assert_eq!(ended.parent, Some(started.id));
        assert_eq!(ended.origin, started.origin);
        assert_eq!(g.runner.tags, 0);
        assert!(g.successful.is_empty());
    }
}
