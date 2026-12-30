//! Resource-board scenarios whose assertions concern the seat transcript.
//! Drive the same opening, actions and continuations on live and restored games.
use super::*;
use trace7_rules::{
    Deck, Game, Phase, id,
    mission::Mission,
    priority::{self, Decision, Mode},
    runner::Pending,
    setup::Setup,
};

mod equipment_audit;
mod identity_outcomes;
mod obligations;
mod runner_cards;
mod runner_order;
mod runner_outcomes;
mod turn_limits;

const VIEWERS: [&str; 4] = ["corp", "runner", "public", "omni"];

fn scope(game: &ManualMatch) -> Binding<'static> {
    Binding {
        seed: "resources",
        formats: ["starter"; 2],
        ..binding(game)
    }
}

fn deal(rig: &[&str]) -> Table {
    placed(rig, |_| {})
}

fn placed(rig: &[&str], prepare: impl FnOnce(&mut Game)) -> Table {
    let inventory = |identity: &str, base: &str| Deck {
        identity: id(identity).unwrap(),
        format: "starter".into(),
        copies: vec![id(base).unwrap(); 16],
    };
    let corp = inventory("the_syndicate_profit_over_principle", "hedge_fund");
    let mut runner = inventory("the_catalyst_convention_breaker", "sure_gamble");
    let mut setup = Setup::default();
    setup.runner.credits = Some(20);
    setup.rig = rig.iter().map(|name| id(name).unwrap()).collect();
    runner.copies.extend_from_slice(&setup.rig);
    // Scenario placement comes through the story deal API. Drop the objective
    // before either seat takes a decision, as in resourceBoard.ts.
    let scenario = (Mission::new("receipt").unwrap(), setup);
    let mut game = Game::recorded_deal("resources", [corp, runner], Some(scenario)).unwrap();
    game.mission = None;
    prepare(&mut game);
    let mut t = Table::new(ManualMatch::opened(game));
    play(&mut t, Action::Keep);
    play(&mut t, Action::Keep);
    t
}

#[track_caller]
fn play(t: &mut Table, action: Action) {
    let at = scope(&t.game);
    let actor = t.game.trusted_game().side;
    let (_, checkpoint) = at.save_step(&t.game, &(), None).unwrap();
    let (mut cold, ()) = at.resume_step::<()>(&checkpoint).unwrap();
    assert_eq!(t.game.menu(actor), cold.menu(actor));
    let index = cold
        .menu(actor)
        .iter()
        .position(|a| *a == action)
        .unwrap_or_else(|| panic!("missing {action:?} in {:?}", cold.menu(actor)));
    cold.begin_recording();
    cold.apply(actor, cold.revision(), index).unwrap();
    t.apply_in(action, at);
    assert_eq!(cold.revision(), t.game.revision());
    let at = scope(&t.game);
    let saved = |m: &ManualMatch| at.save_step(m, &(), None).unwrap().0;
    assert_eq!(saved(&cold), saved(&t.game));
}

#[track_caller]
fn until(t: &mut Table, stop: impl Fn(&Game, &[Action]) -> bool) {
    for _ in 0..60 {
        let g = t.game.trusted_game();
        let menu = t.game.menu(g.side);
        if stop(g, menu) {
            return;
        }
        // Passing both seats would close the paid window. The live Smart
        // menu combines it with the next click when the opponent permits it.
        if matches!(
            priority::policy(g, menu, Mode::Smart, true),
            Decision::Combine(Mode::Smart)
        ) {
            t.game.combine().unwrap();
            continue;
        }
        let next = if g.phase == Phase::Discard {
            menu.last()
        } else if !g.trigger_order().is_empty()
            || matches!(g.runner_pending, Some(Pending::Order { .. }))
        {
            menu.first()
        } else {
            menu.iter()
                .find(|a| {
                    matches!(
                        a,
                        Action::Continue
                            | Action::EndTurn
                            | Action::Encounter(
                                RunChoice::Leave
                                    | RunChoice::Central
                                    | RunChoice::Order(_)
                                    | RunChoice::OrderPart(..)
                            )
                    )
                })
                .or_else(|| {
                    menu.iter()
                        .find(|a| g.side == Corp && **a == Action::Credit)
                })
        }
        .unwrap_or_else(|| panic!("unhandled {:?}: {menu:?}", g.phase));
        play(t, next.clone());
    }
    panic!("unresolved resource decision")
}

fn ready(t: &mut Table, side: Side) {
    until(t, |g, _| g.side == side && g.phase == Phase::Action);
}

// Resolve each event's audience-local caption. Its ordinal is only a log
// offset. Use the typed event and localized card arguments for the assertion.
fn disclosures(frames: &[Frame], viewer: &str, kind: &str, print: &str) -> Vec<Value> {
    let mut events = Vec::new();
    let card = printed_title(id(print).unwrap());
    for frame in frames {
        let board = frame.view(viewer);
        let rows = board["logMessages"].as_array().unwrap();
        let start = board["logCount"].as_u64().unwrap() as usize - rows.len();
        for event in board["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == kind)
        {
            assert!(event["eventId"].is_string());
            assert_eq!(event["ids"], json!([print]));
            let index = event["at"].as_u64().unwrap() as usize - start - 1;
            let message = &rows[index]["message"];
            assert!(has_argument(message, &card), "{viewer} {event} {message}");
            events.push(event.clone());
        }
    }
    events
}

fn has_argument(message: &Value, expected: &Value) -> bool {
    message == expected
        || message["args"]
            .as_object()
            .is_some_and(|args| args.values().any(|arg| has_argument(arg, expected)))
}

#[test]
fn optional_looks_name_the_correct_pile_only_to_the_accepting_runner() {
    for resource in [
        "motivation",
        "globalsec_security_clearance",
        "find_the_truth",
    ] {
        let (deck, top) = if resource == "motivation" {
            (Runner, "sure_gamble")
        } else {
            (Corp, "hedge_fund")
        };
        for yes in [true, false] {
            let mut t = deal(&[resource, "access_to_globalsec", "access_to_globalsec"]);
            if resource == "find_the_truth" {
                ready(&mut t, Runner);
                play(&mut t, Action::Run("archives".into()));
            }
            until(&mut t, |_, menu| menu.contains(&Action::Answer(yes)));
            let before = t.frames.len();
            play(&mut t, Action::Answer(yes));
            ready(&mut t, Runner);
            for viewer in VIEWERS {
                let disclosed = yes && matches!(viewer, "runner" | "omni");
                let looks = disclosures(&t.frames, viewer, "look", top);
                assert_eq!(
                    looks.len(),
                    usize::from(disclosed),
                    "{resource} {viewer} {yes}"
                );
                for look in looks {
                    assert_eq!(look["side"], "runner");
                    assert_eq!(look["deck"], deck.name());
                }
                let card = printed_title(id(top).unwrap());
                // Find the Truth can also access an identically named card in
                // Archives. Count only the deck caption, not that later access.
                let named = t.frames[before..].iter().any(|frame| {
                    frame.view(viewer)["logMessages"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|row| &row["message"])
                        .any(|m| m["key"] == "@join" && m["args"]["1"] == card)
                });
                assert_eq!(named, disclosed, "{resource} {viewer} {yes}");
            }
        }
    }
}

#[test]
fn the_first_hq_success_reveals_mills_and_rewards_exactly_once() {
    let mut t = deal(&[
        "bhagat",
        "dreamnet",
        "enhanced_vision",
        "access_to_globalsec",
        "access_to_globalsec",
    ]);
    ready(&mut t, Runner);
    let top = t.game.trusted_game().corp.deck[0].uid;
    play(&mut t, Action::Run("hq".into()));
    ready(&mut t, Runner);
    assert!(
        t.game
            .trusted_game()
            .corp
            .discard
            .iter()
            .any(|c| c.uid == top)
    );
    let next = t.game.trusted_game().corp.deck[0].uid;
    let first = t.frames.len();
    play(&mut t, Action::Run("hq".into()));
    ready(&mut t, Runner);
    let g = t.game.trusted_game();
    assert_eq!(g.corp.deck[0].uid, next);
    assert_eq!((g.runner.hand.len(), g.runner.credits), (6, 21));
    for viewer in VIEWERS {
        assert_eq!(
            disclosures(&t.frames[..first], viewer, "reveal", "hedge_fund").len(),
            1
        );
        assert!(disclosures(&t.frames[first..], viewer, "reveal", "hedge_fund").is_empty());
    }
}

#[test]
fn defector_and_find_the_truth_reveal_basic_and_stoneship_draws_to_the_other_seat() {
    let mut t = deal(&[
        "corporate_defector",
        "find_the_truth",
        "stoneship_chart_room",
    ]);
    ready(&mut t, Corp);
    let basic = t.frames.len();
    play(&mut t, Action::Draw);
    ready(&mut t, Runner);
    let g = t.game.trusted_game();
    let ship = g
        .rig
        .iter()
        .find(|p| p.id.name() == "stoneship_chart_room")
        .unwrap();
    let draw = definition(g.ability_print(ship))
        .unwrap()
        .abilities
        .iter()
        .find(|a| a.mode.and_then(|m| m.id) == Some("draw"))
        .unwrap();
    let action = Action::Ability {
        uid: ship.uid,
        index: draw.id,
    };
    let ability = t.frames.len();
    play(&mut t, action);
    ready(&mut t, Runner);
    assert_eq!(t.game.trusted_game().runner.hand.len(), 7);
    for viewer in VIEWERS {
        let corp = disclosures(&t.frames[basic..basic + 1], viewer, "reveal", "hedge_fund");
        assert_eq!(corp.len(), 1);
        assert_eq!(corp[0]["side"], "corp");
        let runner = disclosures(&t.frames[ability..], viewer, "reveal", "sure_gamble");
        assert_eq!(runner.len(), 2);
        assert_ne!(runner[0]["eventId"], runner[1]["eventId"]);
        assert!(runner.iter().all(|e| e["side"] == "runner"));
    }
}

// Each print under test occurs in exactly one hidden zone. An ordinary
// public count or a different card can still be named in the same step.
fn reveals(t: &Table, seat: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|frame| {
            let board = frame.view(seat);
            board["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["kind"] == "reveal")
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect()
}

fn named(t: &Table, seat: &str, print: &str) -> bool {
    let title = printed_title(id(print).unwrap());
    t.frames.iter().any(|frame| {
        frame.view(seat)["logMessages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| has_argument(&row["message"], &title))
    })
}

fn decide(t: &mut Table, yes: bool) {
    let answer = Action::Answer(yes);
    until(t, |_, menu| menu.contains(&answer));
    play(t, answer);
}

// auditRigAlternatives:23
#[test]
fn aeneas_can_leave_the_accessed_rd_card_secret_in_the_corp_transcript() {
    let mut t = placed(&["aeneas_informant"], |g| {
        g.runner.credits = 30;
        g.corp.deck[1].id = id("pad_campaign").unwrap();
    });
    ready(&mut t, Runner);
    let top = t.game.trusted_game().corp.deck[0].uid;
    play(&mut t, Action::Run("rd".into()));
    decide(&mut t, false);
    ready(&mut t, Runner);
    assert_eq!(t.game.trusted_game().runner.credits, 30);
    assert_eq!(t.game.trusted_game().corp.deck[0].uid, top);
    for seat in VIEWERS {
        assert_eq!(
            named(&t, seat, "pad_campaign"),
            matches!(seat, "runner" | "omni"),
            "{seat}"
        );
    }
}

// auditRigAlternatives:71
#[test]
fn angel_arena_spends_its_last_counter_and_publicly_reveals_the_unchanged_top() {
    let mut t = placed(&[], |g| {
        g.runner.hand[0].id = id("angel_arena").unwrap();
        g.runner.deck[0].id = id("corroder").unwrap();
    });
    ready(&mut t, Runner);
    let game = t.game.trusted_game();
    let arena = game.runner.hand[0].uid;
    let top = game.runner.deck[0].uid;
    let install = t
        .game
        .menu(Runner)
        .iter()
        .find(|a| matches!(a,Action::Install{uid,..} if *uid==arena))
        .unwrap()
        .clone();
    play(&mut t, install);
    play(
        &mut t,
        Action::Runner(trace7_rules::runner::Choice::Amount(1)),
    );
    ready(&mut t, Runner);
    let ability = t
        .game
        .menu(Runner)
        .iter()
        .find(|a| matches!(a,Action::Ability{uid,..} if *uid==arena))
        .unwrap()
        .clone();
    play(&mut t, ability);
    decide(&mut t, false);
    ready(&mut t, Runner);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.deck[0].uid, top);
    assert!(g.runner.discard.iter().any(|p| p.uid == arena));
    for seat in VIEWERS {
        assert!(named(&t, seat, "corroder"), "{seat}");
    }
}

// auditRigChoices:215
#[test]
fn paragon_looks_privately_without_moving_the_top_stack_card() {
    let mut t = placed(&["paragon"], |g| {
        g.runner.credits = 30;
        g.runner.deck[0].id = id("sure_gamble").unwrap();
    });
    ready(&mut t, Runner);
    let top = t.game.trusted_game().runner.deck[0].uid;
    play(&mut t, Action::Run("rd".into()));
    decide(&mut t, true);
    decide(&mut t, false);
    ready(&mut t, Runner);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, 31);
    assert_eq!(g.runner.deck[0].uid, top);
    for seat in VIEWERS {
        let sees = matches!(seat, "runner" | "omni");
        assert_eq!(
            disclosures(&t.frames, seat, "look", "sure_gamble").len(),
            usize::from(sees)
        );
        assert_eq!(named(&t, seat, "sure_gamble"), sees);
    }
}

// auditRigServers:87
#[test]
fn declining_motivation_and_accepting_find_the_truth_only_names_rd_to_runner() {
    let mut t = placed(&["find_the_truth", "motivation"], |g| {
        g.runner.deck[0].id = id("corroder").unwrap();
        g.corp.deck[1].id = id("biotic_labor").unwrap();
    });
    let before = t.game.trusted_game();
    let stack = before.runner.deck[0].uid;
    decide(&mut t, false);
    ready(&mut t, Runner);
    let rd = t.game.trusted_game().corp.deck[0].uid;
    play(&mut t, Action::Run("hq".into()));
    decide(&mut t, true);
    ready(&mut t, Runner);
    for seat in VIEWERS {
        let sees = matches!(seat, "runner" | "omni");
        assert_eq!(
            disclosures(&t.frames, seat, "look", "biotic_labor").len(),
            usize::from(sees)
        );
        assert_eq!(named(&t, seat, "biotic_labor"), sees);
        assert!(!named(&t, seat, "corroder"));
    }
    assert_eq!(t.game.trusted_game().runner.deck[0].uid, stack);
    assert_eq!(t.game.trusted_game().corp.deck[0].uid, rd);
}

// auditRigChoices:160, negative log assertion for Find the Truth.
#[test]
fn declining_find_the_truth_leaves_no_look_in_any_transcript() {
    let mut t = placed(&["find_the_truth"], |g| {
        g.corp.deck[1].id = id("project_atlas").unwrap();
    });
    ready(&mut t, Runner);
    let rd = t.game.trusted_game().corp.deck[0].uid;
    play(&mut t, Action::Run("hq".into()));
    decide(&mut t, false);
    ready(&mut t, Runner);
    for seat in VIEWERS {
        assert!(disclosures(&t.frames, seat, "look", "project_atlas").is_empty());
        assert!(!named(&t, seat, "project_atlas"));
    }
    assert_eq!(t.game.trusted_game().corp.deck[0].uid, rd);
}

// outcomesRunnerResources:191
#[test]
fn the_back_recovers_two_trash_abilities_in_a_single_public_shuffle() {
    let mut t = placed(&["the_back"], |g| {
        g.rig[0].power = 1;
        for print in ["the_back", "fermenter", "simulchip", "boomerang"] {
            let mut card = g.runner.hand.pop().unwrap();
            card.id = id(print).unwrap();
            card.faceup = true;
            g.runner.discard.push(card);
        }
    });
    ready(&mut t, Runner);
    let g = t.game.trusted_game();
    let back = g.rig[0].uid;
    let cards = g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>();
    let [other, first, second, last] = cards[..] else {
        unreachable!()
    };
    let opened = t.frames.len();
    play(
        &mut t,
        Action::Ability {
            uid: back,
            index: 0,
        },
    );
    for chosen in [first, second] {
        let menu = t.game.menu(Runner);
        assert!(!menu.contains(&Action::Select(other)));
        assert!(menu.contains(&Action::Select(last)));
        play(&mut t, Action::Select(chosen));
    }
    ready(&mut t, Runner);
    let g = t.game.trusted_game();
    assert!(g.runner.removed.iter().any(|p| p.uid == back));
    assert!(g.runner.discard.iter().any(|p| p.uid == other));
    assert_eq!(
        g.runner
            .deck
            .iter()
            .filter(|p| cards[1..].contains(&p.uid))
            .count(),
        2
    );
    for seat in VIEWERS {
        let events = t.frames[opened..]
            .iter()
            .flat_map(|frame| frame.view(seat)["events"].as_array().unwrap().clone())
            .filter(|e| matches!(e["kind"].as_str(), Some("shuffle" | "transfer")))
            .collect::<Vec<_>>();
        let [shuffle] = events.as_slice() else {
            panic!("{seat}: {events:?}")
        };
        assert_eq!(shuffle["kind"], "shuffle");
        assert_eq!(shuffle["from"], "discard");
        assert_eq!(shuffle["count"], 2);
    }
}
mod action_rulings;
